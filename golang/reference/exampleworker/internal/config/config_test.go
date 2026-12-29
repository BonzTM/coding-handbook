package config_test

import (
	"strings"
	"testing"
	"time"

	"github.com/example/exampleworker/internal/config"
)

const attemptTimeout = 10 * time.Second

func valid() map[string]string {
	return map[string]string{
		"APP_ENV": "production", "DATABASE_URL": "postgres://db.example.com/app?sslmode=verify-full", "NATS_URL": "tls://nats.example.com",
	}
}

func set(t *testing.T, values map[string]string) {
	t.Helper()
	for key, value := range values {
		t.Setenv(key, value)
	}
}

func TestLoadInProduction(t *testing.T) {
	set(t, valid())
	cfg, err := config.Load(attemptTimeout)
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Workers != 4 || cfg.ProbeAddr != "127.0.0.1:8080" || cfg.Broker.Stream != "EVENTS" {
		t.Errorf("config = %+v", cfg)
	}
}

func TestLoadRejects(t *testing.T) {
	for name, tc := range map[string]struct{ key, value, want string }{
		"no database":                  {"DATABASE_URL", "", "DATABASE_URL is required"},
		"database without TLS":         {"DATABASE_URL", "postgres://db.example.com/app?sslmode=prefer", "sslmode=verify-full"},
		"no broker":                    {"NATS_URL", "", "NATS_URL is required"},
		"plaintext broker":             {"NATS_URL", "nats://nats.example.com", "only tls:// URLs"},
		"one plaintext broker of two":  {"NATS_URL", "tls://a.example.com,nats://b.example.com", "only tls:// URLs"},
		"broker without a scheme":      {"NATS_URL", "nats.example.com:4222", "a list of tls:// URLs"},
		"broker with a password":       {"NATS_URL", "tls://user:hunter2@nats.example.com", "must not hold credentials"},
		"second broker with a token":   {"NATS_URL", "tls://a.example.com, tls://hunter2@b.example.com", "must not hold credentials"},
		"too few connections":          {"DATABASE_MAX_OPEN_CONNS", "5", "at least WORKER_CONCURRENCY + 2"},
		"grace shorter than a message": {"SHUTDOWN_GRACE", "10s", "longer than one attempt"},
		"no workers":                   {"WORKER_CONCURRENCY", "0", "WORKER_CONCURRENCY must be positive"},
		"interval without a unit":      {"OUTBOX_RELAY_INTERVAL", "1", "OUTBOX_RELAY_INTERVAL must be a duration"},
	} {
		t.Run(name, func(t *testing.T) {
			set(t, valid())
			t.Setenv(tc.key, tc.value)
			_, err := config.Load(attemptTimeout)
			if err == nil || !strings.Contains(err.Error(), tc.want) || strings.Contains(err.Error(), "hunter2") {
				t.Fatalf("Load() error = %v, want %q", err, tc.want)
			}
		})
	}
}

// A password in the address is an error in development too, so nobody ships the habit.
func TestLoadInDevelopment(t *testing.T) {
	for address, valid := range map[string]bool{
		"nats://localhost:4222": true, "nats://user:hunter2@localhost:4222": false, "user:hunter2@localhost:4222": false,
	} {
		set(t, map[string]string{"APP_ENV": "development", "DATABASE_URL": "postgres://localhost/app", "NATS_URL": address})
		if _, err := config.Load(attemptTimeout); (err == nil) != valid || (err != nil && strings.Contains(err.Error(), "hunter2")) {
			t.Errorf("%s: Load() error = %v", address, err)
		}
	}
}

func TestErrorsDoNotPrintTheValue(t *testing.T) {
	set(t, valid())
	t.Setenv("WORKER_CONCURRENCY", "hunter2")
	if _, err := config.Load(attemptTimeout); err == nil || strings.Contains(err.Error(), "hunter2") {
		t.Errorf("Load() error = %v", err)
	}
}
