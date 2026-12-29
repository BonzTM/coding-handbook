// Package config reads and validates the process configuration. The names of
// shared keys come from platform/operations.md. Load returns a valid Config or
// an error that names each bad key.
package config

import (
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/url"
	"os"
	"strconv"
	"strings"
	"time"
)

// Config is the complete configuration. Load builds it once.
type Config struct {
	// Environment is the deployment name. Only "development" and "test" relax a
	// security rule.
	Environment string
	LogLevel    slog.Level
	// ProbeAddr is the HTTP listener for /livez and /readyz.
	ProbeAddr string
	Database  DatabaseConfig
	Broker    BrokerConfig
	// Workers is the number of messages that are processed at the same time.
	Workers       int
	RelayInterval time.Duration
	Shutdown      ShutdownConfig
}

// DatabaseConfig configures the PostgreSQL pool.
type DatabaseConfig struct {
	URL             string
	MaxOpenConns    int
	MaxIdleConns    int
	ConnMaxLifetime time.Duration
	ConnMaxIdleTime time.Duration
}

// BrokerConfig configures NATS JetStream.
type BrokerConfig struct {
	URL string
	// CredentialsFile is a NATS .creds file.
	CredentialsFile string
	Stream          string
	Consumer        string
}

// ShutdownConfig holds the shutdown budgets. Their sum must stay below the
// termination grace of the platform.
type ShutdownConfig struct {
	// DrainDelay is how long /readyz returns 503 while the worker still receives.
	DrainDelay time.Duration
	// Grace is how long messages in progress may run. It must be longer than one
	// attempt, or a shutdown counts as a failed attempt.
	Grace time.Duration
	// Close is the budget to close resources and flush telemetry.
	Close time.Duration
}

const (
	envDevelopment = "development"
	envTest        = "test"
	envProduction  = "production"

	defaultPort = 8080
)

// Environment returns the deployment name. An absent or empty name means
// production, so a forgotten setting cannot relax a rule.
func Environment() string {
	if name := os.Getenv("APP_ENV"); name != "" {
		return name
	}
	return envProduction
}

// Port returns the HTTP port of the probes. The health check mode needs no
// other setting.
func Port() (int, error) {
	env := &reader{}
	port := env.number("HTTP_PORT", defaultPort)
	return port, errors.Join(env.errs...)
}

// Load reads the environment and validates the result. attemptTimeout is the
// limit of one processing attempt.
func Load(attemptTimeout time.Duration) (Config, error) {
	env := &reader{}
	cfg := Config{
		Environment:   Environment(),
		LogLevel:      env.level("LOG_LEVEL", slog.LevelInfo),
		ProbeAddr:     net.JoinHostPort(env.text("HTTP_HOST", "127.0.0.1"), strconv.Itoa(env.number("HTTP_PORT", defaultPort))),
		Workers:       env.number("WORKER_CONCURRENCY", 4),
		RelayInterval: env.duration("OUTBOX_RELAY_INTERVAL", time.Second),
		Database: DatabaseConfig{
			URL:             env.text("DATABASE_URL", ""),
			MaxOpenConns:    env.number("DATABASE_MAX_OPEN_CONNS", 10),
			MaxIdleConns:    env.number("DATABASE_MAX_IDLE_CONNS", 10),
			ConnMaxLifetime: env.duration("DATABASE_CONN_MAX_LIFETIME", 30*time.Minute),
			ConnMaxIdleTime: env.duration("DATABASE_CONN_MAX_IDLE_TIME", 5*time.Minute),
		},
		Broker: BrokerConfig{
			URL:             env.text("NATS_URL", ""),
			CredentialsFile: env.text("NATS_CREDENTIALS_FILE", ""),
			Stream:          env.text("NATS_STREAM", "EVENTS"),
			Consumer:        env.text("NATS_CONSUMER", "exampleworker"),
		},
		Shutdown: ShutdownConfig{
			DrainDelay: env.duration("SHUTDOWN_DRAIN_DELAY", 5*time.Second),
			Grace:      env.duration("SHUTDOWN_GRACE", 15*time.Second),
			Close:      env.duration("SHUTDOWN_CLOSE_TIMEOUT", 5*time.Second),
		},
	}
	if err := errors.Join(append(env.errs, cfg.validate(attemptTimeout)...)...); err != nil {
		return Config{}, fmt.Errorf("invalid configuration: %w", err)
	}
	return cfg, nil
}

func (c Config) validate(attemptTimeout time.Duration) []error {
	var errs []error
	fail := func(bad bool, format string, args ...any) {
		if bad {
			errs = append(errs, fmt.Errorf(format, args...))
		}
	}
	relaxed := c.Environment == envDevelopment || c.Environment == envTest
	fail(c.Database.URL == "", "DATABASE_URL is required")
	fail(c.Database.URL != "" && !relaxed && !verifiesServer(c.Database.URL),
		"DATABASE_URL must be a URL with sslmode=verify-full when APP_ENV is %q", c.Environment)
	errs = append(errs, c.Broker.addressErrors(relaxed)...)
	fail(c.Broker.Stream == "" || c.Broker.Consumer == "", "NATS_STREAM and NATS_CONSUMER must not be empty")
	fail(c.Workers <= 0, "WORKER_CONCURRENCY must be positive")
	// One connection for each worker, one for the relay, and one for the metrics and
	// the purge. The readiness check has its own.
	fail(c.Database.MaxOpenConns < c.Workers+2, "DATABASE_MAX_OPEN_CONNS must be at least WORKER_CONCURRENCY + 2")
	fail(c.Database.MaxIdleConns < 0 || c.Database.MaxIdleConns > c.Database.MaxOpenConns,
		"DATABASE_MAX_IDLE_CONNS must be from 0 to DATABASE_MAX_OPEN_CONNS")
	fail(c.Database.ConnMaxLifetime <= 0, "DATABASE_CONN_MAX_LIFETIME must be positive")
	fail(c.Database.ConnMaxIdleTime <= 0, "DATABASE_CONN_MAX_IDLE_TIME must be positive")
	fail(c.RelayInterval <= 0, "OUTBOX_RELAY_INTERVAL must be positive")
	fail(c.Shutdown.DrainDelay < 0, "SHUTDOWN_DRAIN_DELAY must not be negative")
	fail(c.Shutdown.Grace <= attemptTimeout, "SHUTDOWN_GRACE must be longer than one attempt (%s)", attemptTimeout)
	fail(c.Shutdown.Close <= 0, "SHUTDOWN_CLOSE_TIMEOUT must be positive")
	return errs
}

// addressErrors checks each server of the list. An address appears in logs and in
// errors of the client, so it must not hold a password or a token.
func (c BrokerConfig) addressErrors(relaxed bool) []error {
	if c.URL == "" {
		return []error{errors.New("NATS_URL is required")}
	}
	var errs []error
	for address := range strings.SplitSeq(c.URL, ",") {
		u, err := url.Parse(strings.TrimSpace(address))
		switch {
		case err != nil || u.Host == "" || (u.Scheme != "tls" && u.Scheme != "nats"):
			errs = append(errs, errors.New("NATS_URL must be a list of tls:// URLs"))
		case u.User != nil:
			errs = append(errs, errors.New("NATS_URL must not hold credentials; set NATS_CREDENTIALS_FILE"))
		case u.Scheme != "tls" && !relaxed:
			errs = append(errs, errors.New("NATS_URL must have only tls:// URLs outside development and test"))
		}
	}
	return errs
}

// verifiesServer reports whether the driver must check the certificate of the
// server. The default of pgx is "prefer", and it can fall back to plaintext.
func verifiesServer(databaseURL string) bool {
	u, err := url.Parse(databaseURL)
	return err == nil && u.Query().Get("sslmode") == "verify-full"
}

// reader collects parse errors, so one failed start reports every bad key. An
// error names the key and the expected form, but not the value, because the
// value can be a secret in the wrong place.
type reader struct{ errs []error }

func (r *reader) text(key, fallback string) string {
	if v, ok := os.LookupEnv(key); ok {
		return v
	}
	return fallback
}

func (r *reader) number(key string, fallback int) int {
	return parse(r, key, fallback, "an integer", strconv.Atoi)
}

func (r *reader) duration(key string, fallback time.Duration) time.Duration {
	return parse(r, key, fallback, "a duration with a unit, for example 15s", time.ParseDuration)
}

func (r *reader) level(key string, fallback slog.Level) slog.Level {
	return parse(r, key, fallback, "debug, info, warn or error", func(v string) (slog.Level, error) {
		var level slog.Level
		err := level.UnmarshalText([]byte(v))
		return level, err
	})
}

func parse[T any](r *reader, key string, fallback T, expected string, convert func(string) (T, error)) T {
	raw, ok := os.LookupEnv(key)
	if !ok {
		return fallback
	}
	value, err := convert(raw)
	if err != nil {
		r.errs = append(r.errs, fmt.Errorf("%s must be %s", key, expected))
		return fallback
	}
	return value
}
