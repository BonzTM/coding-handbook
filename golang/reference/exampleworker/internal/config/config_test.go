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
		"plaintext broker":             {"NATS_URL", "nats://nats.example.com", "must be a tls:// URL"},
		"too few connections":          {"DATABASE_MAX_OPEN_CONNS", "5", "at least WORKER_CONCURRENCY + 2"},
		"grace shorter than a message": {"SHUTDOWN_GRACE", "10s", "longer than one attempt"},
		"no workers":                   {"WORKER_CONCURRENCY", "0", "WORKER_CONCURRENCY must be positive"},
		"interval without a unit":      {"OUTBOX_RELAY_INTERVAL", "1", "OUTBOX_RELAY_INTERVAL must be a duration"},
	} {
		t.Run(name, func(t *testing.T) {
			set(t, valid())
			t.Setenv(tc.key, tc.value)
			_, err := config.Load(attemptTimeout)
			if err == nil || !strings.Contains(err.Error(), tc.want) {
				t.Fatalf("Load() error = %v, want %q", err, tc.want)
			}
		})
	}
}

func TestErrorsDoNotPrintTheValue(t *testing.T) {
	set(t, valid())
	t.Setenv("WORKER_CONCURRENCY", "hunter2")
	if _, err := config.Load(attemptTimeout); err == nil || strings.Contains(err.Error(), "hunter2") {
		t.Errorf("Load() error = %v", err)
	}
}
