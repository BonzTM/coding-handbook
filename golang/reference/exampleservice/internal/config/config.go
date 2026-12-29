// Package config reads and validates the process configuration. The names of
// shared keys come from platform/operations.md. Every key is an environment
// variable, because a secret in a command-line argument is visible to other
// processes. Load returns a valid Config or an error that names each bad key.
package config

import (
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/netip"
	"net/url"
	"os"
	"slices"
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
	HTTP        HTTPConfig
	Database    DatabaseConfig
	Auth        AuthConfig
	Shutdown    ShutdownConfig
}

// HTTPConfig configures the listener and the request limits.
type HTTPConfig struct {
	Host string
	Port int
	// RequestTimeout is the server-side deadline of one request.
	RequestTimeout time.Duration
	// MaxBodyBytes limits every read of a request body.
	MaxBodyBytes int64
	// MaxConcurrentRequests limits the requests in progress. Above it, the
	// service refuses a request at once.
	MaxConcurrentRequests int
	// TrustedProxies are the networks whose X-Forwarded-For the audit trail
	// believes. Without one, the source is the address of the connection.
	TrustedProxies []netip.Prefix
}

// Addr returns the listen address.
func (c HTTPConfig) Addr() string { return net.JoinHostPort(c.Host, strconv.Itoa(c.Port)) }

// DatabaseConfig configures the PostgreSQL pool.
type DatabaseConfig struct {
	// URL is empty only in development and test. The service then keeps its data
	// in memory.
	URL             string
	MaxOpenConns    int
	MaxIdleConns    int
	ConnMaxLifetime time.Duration
	ConnMaxIdleTime time.Duration
}

// AuthConfig configures bearer token validation.
type AuthConfig struct {
	Enabled  bool
	Issuer   string
	Audience string
	// JWKSURL is optional. Without it, the issuer publishes the address.
	JWKSURL string
}

// ShutdownConfig holds the shutdown budgets. Their sum must stay below the
// termination grace of the platform.
type ShutdownConfig struct {
	// DrainDelay is how long /readyz returns 503 while the listener still accepts.
	DrainDelay time.Duration
	// Grace is how long accepted requests may run after the listener closes.
	Grace time.Duration
	// Close is the budget to close resources and flush telemetry.
	Close time.Duration
}

const (
	envDevelopment = "development"
	envTest        = "test"
	envProduction  = "production"

	defaultPort = 8080
	maxPort     = 65535
)

// Port returns the HTTP port. The health check mode needs no other setting.
func Port() (int, error) {
	env := &reader{}
	port := env.number("HTTP_PORT", defaultPort)
	return port, errors.Join(env.errs...)
}

// Environment returns the deployment name. An absent or empty name means
// production, so a forgotten setting cannot relax a rule.
func Environment() string {
	if name := os.Getenv("APP_ENV"); name != "" {
		return name
	}
	return envProduction
}

// Load reads the environment and validates everything the service needs.
func Load() (Config, error) { return load(Config.validate) }

// LoadMigration validates only what the migration mode needs, so a migration
// Job does not need the settings of the service.
func LoadMigration() (Config, error) { return load(Config.validateMigration) }

func load(validate func(Config) []error) (Config, error) {
	env := &reader{}
	cfg := Config{
		Environment: Environment(),
		LogLevel:    env.level("LOG_LEVEL", slog.LevelInfo),
		HTTP: HTTPConfig{
			Host:                  env.text("HTTP_HOST", "127.0.0.1"),
			Port:                  env.number("HTTP_PORT", defaultPort),
			RequestTimeout:        env.duration("HTTP_REQUEST_TIMEOUT", 10*time.Second),
			MaxBodyBytes:          int64(env.number("HTTP_MAX_BODY_BYTES", 1<<20)),
			MaxConcurrentRequests: env.number("HTTP_MAX_CONCURRENT_REQUESTS", 1000),
			TrustedProxies:        env.networks("HTTP_TRUSTED_PROXIES"),
		},
		Database: DatabaseConfig{
			URL:             env.text("DATABASE_URL", ""),
			MaxOpenConns:    env.number("DATABASE_MAX_OPEN_CONNS", 25),
			MaxIdleConns:    env.number("DATABASE_MAX_IDLE_CONNS", 25),
			ConnMaxLifetime: env.duration("DATABASE_CONN_MAX_LIFETIME", 30*time.Minute),
			ConnMaxIdleTime: env.duration("DATABASE_CONN_MAX_IDLE_TIME", 5*time.Minute),
		},
		Auth: AuthConfig{
			Enabled:  env.flag("AUTH_ENABLED", true),
			Issuer:   env.text("AUTH_ISSUER", ""),
			Audience: env.text("AUTH_AUDIENCE", ""),
			JWKSURL:  env.text("AUTH_JWKS_URL", ""),
		},
		Shutdown: ShutdownConfig{
			DrainDelay: env.duration("SHUTDOWN_DRAIN_DELAY", 5*time.Second),
			Grace:      env.duration("SHUTDOWN_GRACE", 15*time.Second),
			Close:      env.duration("SHUTDOWN_CLOSE_TIMEOUT", 5*time.Second),
		},
	}
	if err := errors.Join(append(env.errs, validate(cfg)...)...); err != nil {
		return Config{}, fmt.Errorf("invalid configuration: %w", err)
	}
	return cfg, nil
}

func (c Config) validateMigration() []error {
	if c.Database.URL == "" {
		return []error{errors.New("DATABASE_URL is required to migrate")}
	}
	return c.validateDatabaseTLS()
}

// validateDatabaseTLS refuses a URL with which the driver can fall back to
// plaintext or accept another server. The default of pgx is "prefer".
func (c Config) validateDatabaseTLS() []error {
	u, err := url.Parse(c.Database.URL)
	if c.relaxed() || c.Database.URL == "" || (err == nil && u.Query().Get("sslmode") == "verify-full") {
		return nil
	}
	return []error{fmt.Errorf("DATABASE_URL must be a URL with sslmode=verify-full when APP_ENV is %q", c.Environment)}
}

func (c Config) relaxed() bool {
	return c.Environment == envDevelopment || c.Environment == envTest
}

func (c Config) validate() []error {
	var errs []error
	fail := func(bad bool, format string, args ...any) {
		if bad {
			errs = append(errs, fmt.Errorf(format, args...))
		}
	}
	fail(c.HTTP.Port < 0 || c.HTTP.Port > maxPort, "HTTP_PORT must be from 0 to %d, got %d", maxPort, c.HTTP.Port)
	fail(c.HTTP.RequestTimeout <= 0, "HTTP_REQUEST_TIMEOUT must be positive")
	fail(c.HTTP.MaxConcurrentRequests <= 0, "HTTP_MAX_CONCURRENT_REQUESTS must be positive")
	fail(c.HTTP.MaxBodyBytes <= 0, "HTTP_MAX_BODY_BYTES must be positive")
	fail(c.Shutdown.DrainDelay < 0, "SHUTDOWN_DRAIN_DELAY must not be negative")
	fail(c.Shutdown.Grace <= 0, "SHUTDOWN_GRACE must be positive")
	fail(c.Shutdown.Close <= 0, "SHUTDOWN_CLOSE_TIMEOUT must be positive")

	fail(c.Database.URL == "" && !c.relaxed(), "DATABASE_URL is required when APP_ENV is %q", c.Environment)
	fail(c.Database.MaxOpenConns <= 0, "DATABASE_MAX_OPEN_CONNS must be positive")
	fail(c.Database.MaxIdleConns < 0 || c.Database.MaxIdleConns > c.Database.MaxOpenConns,
		"DATABASE_MAX_IDLE_CONNS must be from 0 to DATABASE_MAX_OPEN_CONNS")
	fail(c.Database.ConnMaxLifetime <= 0, "DATABASE_CONN_MAX_LIFETIME must be positive")
	fail(c.Database.ConnMaxIdleTime <= 0, "DATABASE_CONN_MAX_IDLE_TIME must be positive")

	return slices.Concat(errs, c.validateDatabaseTLS(), c.validateAuth())
}

func (c Config) validateAuth() []error {
	if !c.Auth.Enabled {
		if c.relaxed() {
			return nil
		}
		return []error{fmt.Errorf("AUTH_ENABLED=false is not allowed when APP_ENV is %q", c.Environment)}
	}
	var errs []error
	for _, required := range []struct{ key, value string }{
		{"AUTH_ISSUER", c.Auth.Issuer},
		{"AUTH_AUDIENCE", c.Auth.Audience},
	} {
		if required.value == "" {
			errs = append(errs, fmt.Errorf("%s is required when AUTH_ENABLED=true", required.key))
		}
	}
	for key, value := range map[string]string{"AUTH_ISSUER": c.Auth.Issuer, "AUTH_JWKS_URL": c.Auth.JWKSURL} {
		if value != "" && !c.relaxed() && !strings.HasPrefix(value, "https://") {
			errs = append(errs, fmt.Errorf("%s must be an https URL", key))
		}
	}
	return errs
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

func (r *reader) flag(key string, fallback bool) bool {
	return parse(r, key, fallback, "true or false", strconv.ParseBool)
}

func (r *reader) level(key string, fallback slog.Level) slog.Level {
	return parse(r, key, fallback, "debug, info, warn or error", func(v string) (slog.Level, error) {
		var level slog.Level
		err := level.UnmarshalText([]byte(v))
		return level, err
	})
}

func (r *reader) networks(key string) []netip.Prefix {
	return parse(r, key, nil, "a list of proxy networks, for example 10.0.0.0/8,fd00::/8", func(v string) ([]netip.Prefix, error) {
		var networks []netip.Prefix
		for part := range strings.SplitSeq(v, ",") {
			if part = strings.TrimSpace(part); part == "" {
				continue
			}
			network, err := netip.ParsePrefix(part)
			if err != nil {
				return nil, err
			}
			if network.Bits() == 0 {
				return nil, errors.New("this network holds every client") // like "*"
			}
			networks = append(networks, network)
		}
		return networks, nil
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
