// Package config reads and validates the process configuration. The names of
// shared keys come from platform/operations.md. Load returns a valid Config or
// an error that names each bad key.
package config

import (
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/netip"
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
	GRPC        GRPCConfig
	// ProbeAddr is the HTTP listener for /livez and /readyz.
	ProbeAddr string
	Auth      AuthConfig
	Shutdown  ShutdownConfig
}

// GRPCConfig configures the gRPC listener and the call limits.
type GRPCConfig struct {
	Addr string
	// CallTimeout is the deadline of a call whose client sends none or a longer one.
	CallTimeout time.Duration
	// MaxConcurrentCalls limits the calls in progress. Above it, the server refuses a
	// call at once.
	MaxConcurrentCalls int
	// MaxConnections limits the open connections. Above it, a new one waits.
	MaxConnections int
	// MaxMessageBytes limits one received message.
	MaxMessageBytes int
	// TrustedProxies are the networks whose x-forwarded-for the audit trail
	// believes. Without one, the source is the address of the connection.
	TrustedProxies []netip.Prefix
	TLS            TLSConfig
	// Reflection publishes the schema to every client. It is on only in
	// development and test.
	Reflection bool
}

// TLSConfig names the PEM files of the listener.
type TLSConfig struct {
	CertFile string
	KeyFile  string
	// ClientCAFile turns on mutual TLS.
	ClientCAFile string
	// PlatformTerminates states that a mesh or a load balancer owns TLS.
	PlatformTerminates bool
}

// Enabled reports whether this process terminates TLS.
func (c TLSConfig) Enabled() bool { return c.CertFile != "" }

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
	// Grace is how long accepted calls may run after the listener closes.
	Grace time.Duration
	// Close is the budget to close resources and flush telemetry.
	Close time.Duration
}

const (
	envDevelopment = "development"
	envTest        = "test"
	envProduction  = "production"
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
	port := env.number("HTTP_PORT", defaultHTTPPort)
	return port, errors.Join(env.errs...)
}

const (
	defaultHTTPPort = 8080
	defaultGRPCPort = 9090
	maxCalls        = 1_000_000
)

// Load reads the environment and validates the result.
func Load() (Config, error) {
	env := &reader{}
	host := env.text("HTTP_HOST", "127.0.0.1")
	cfg := Config{
		Environment: Environment(),
		LogLevel:    env.level("LOG_LEVEL", slog.LevelInfo),
		ProbeAddr:   env.address(host, "HTTP_PORT", defaultHTTPPort),
		GRPC: GRPCConfig{
			Addr:               env.address(host, "GRPC_PORT", defaultGRPCPort),
			CallTimeout:        env.duration("GRPC_CALL_TIMEOUT", 10*time.Second),
			MaxConcurrentCalls: env.number("GRPC_MAX_CONCURRENT_CALLS", 1000),
			MaxConnections:     env.number("GRPC_MAX_CONNECTIONS", 1000),
			MaxMessageBytes:    env.number("GRPC_MAX_MESSAGE_BYTES", 1<<20),
			TrustedProxies:     env.networks("HTTP_TRUSTED_PROXIES"),
			TLS: TLSConfig{
				CertFile:           env.text("GRPC_TLS_CERT_FILE", ""),
				KeyFile:            env.text("GRPC_TLS_KEY_FILE", ""),
				ClientCAFile:       env.text("GRPC_TLS_CLIENT_CA_FILE", ""),
				PlatformTerminates: env.flag("GRPC_TLS_BY_PLATFORM", false),
			},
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
	cfg.GRPC.Reflection = cfg.relaxed()
	if err := errors.Join(append(env.errs, cfg.validate()...)...); err != nil {
		return Config{}, fmt.Errorf("invalid configuration: %w", err)
	}
	return cfg, nil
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
	// Remove this rule when you add a database. The HTTP reference shows one.
	fail(!c.relaxed(), "this reference keeps its data in memory, so APP_ENV must be development or test, not %q", c.Environment)

	fail(c.GRPC.CallTimeout <= 0, "GRPC_CALL_TIMEOUT must be positive")
	fail(c.GRPC.MaxConcurrentCalls <= 0 || c.GRPC.MaxConcurrentCalls > maxCalls, "GRPC_MAX_CONCURRENT_CALLS must be from 1 to %d", maxCalls)
	fail(c.GRPC.MaxConnections <= 0, "GRPC_MAX_CONNECTIONS must be positive")
	fail(c.GRPC.MaxMessageBytes <= 0, "GRPC_MAX_MESSAGE_BYTES must be positive")
	fail(c.Shutdown.DrainDelay < 0, "SHUTDOWN_DRAIN_DELAY must not be negative")
	fail(c.Shutdown.Grace <= 0, "SHUTDOWN_GRACE must be positive")
	fail(c.Shutdown.Close <= 0, "SHUTDOWN_CLOSE_TIMEOUT must be positive")

	tls := c.GRPC.TLS
	fail((tls.CertFile == "") != (tls.KeyFile == ""), "set GRPC_TLS_CERT_FILE and GRPC_TLS_KEY_FILE together")
	fail(tls.ClientCAFile != "" && !tls.Enabled(), "GRPC_TLS_CLIENT_CA_FILE needs GRPC_TLS_CERT_FILE")
	fail(!tls.Enabled() && !tls.PlatformTerminates && !c.relaxed(),
		"set GRPC_TLS_CERT_FILE, or GRPC_TLS_BY_PLATFORM=true when a mesh terminates TLS")

	fail(!c.Auth.Enabled && !c.relaxed(), "AUTH_ENABLED=false is not allowed when APP_ENV is %q", c.Environment)
	if c.Auth.Enabled {
		fail(c.Auth.Issuer == "", "AUTH_ISSUER is required when AUTH_ENABLED=true")
		fail(c.Auth.Audience == "", "AUTH_AUDIENCE is required when AUTH_ENABLED=true")
		fail(!c.relaxed() && !strings.HasPrefix(c.Auth.Issuer, "https://"), "AUTH_ISSUER must be an https URL")
		fail(!c.relaxed() && c.Auth.JWKSURL != "" && !strings.HasPrefix(c.Auth.JWKSURL, "https://"), "AUTH_JWKS_URL must be an https URL")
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

func (r *reader) address(host, key string, fallback uint16) string {
	port := parse(r, key, fallback, "a port number", func(v string) (uint16, error) {
		n, err := strconv.ParseUint(v, 10, 16)
		return uint16(n), err
	})
	return net.JoinHostPort(host, strconv.Itoa(int(port)))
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
