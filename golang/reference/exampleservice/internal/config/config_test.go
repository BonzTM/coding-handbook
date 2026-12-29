package config_test

import (
	"strings"
	"testing"
	"time"

	"github.com/example/exampleservice/internal/config"
)

// production is the smallest valid production environment.
func production(t *testing.T) {
	t.Helper()
	for key, value := range map[string]string{
		"APP_ENV":       "production",
		"DATABASE_URL":  "postgres://db/orders?sslmode=verify-full",
		"AUTH_ISSUER":   "https://identity.example.com",
		"AUTH_AUDIENCE": "exampleservice",
	} {
		t.Setenv(key, value)
	}
}

func TestLoadDefaults(t *testing.T) {
	production(t)
	cfg, err := config.Load()
	if err != nil {
		t.Fatal(err)
	}
	if !cfg.Auth.Enabled {
		t.Error("authentication must be on by default")
	}
	if got := cfg.HTTP.Addr(); got != "127.0.0.1:8080" {
		t.Errorf("Addr() = %q", got)
	}
	budget := cfg.Shutdown.DrainDelay + cfg.Shutdown.Grace + cfg.Shutdown.Close
	if budget >= 30*time.Second {
		t.Errorf("the shutdown budgets add up to %s, not less than the 30s platform grace", budget)
	}
}

func TestLoadDevelopmentWithoutDependencies(t *testing.T) {
	t.Setenv("APP_ENV", "development")
	t.Setenv("AUTH_ENABLED", "false")
	if _, err := config.Load(); err != nil {
		t.Fatal(err)
	}
}

func TestLoadRejects(t *testing.T) {
	for name, tc := range map[string]struct{ key, value, want string }{
		"authentication off in production": {"AUTH_ENABLED", "false", `AUTH_ENABLED=false is not allowed when APP_ENV is "production"`},
		"no database in production":        {"DATABASE_URL", "", "DATABASE_URL is required"},
		"database without TLS settings":    {"DATABASE_URL", "postgres://db/orders", "sslmode=verify-full"},
		"database without verification":    {"DATABASE_URL", "postgres://db/orders?sslmode=require", "sslmode=verify-full"},
		"database settings as words":       {"DATABASE_URL", "host=db sslmode=verify-full", "must be a URL"},
		"plain issuer":                     {"AUTH_ISSUER", "http://identity.example.com", "AUTH_ISSUER must be an https URL"},
		"proxy that is not a network":      {"HTTP_TRUSTED_PROXIES", "10.0.0.1", "HTTP_TRUSTED_PROXIES must be a list of proxy networks"},
		"every client as a proxy":          {"HTTP_TRUSTED_PROXIES", "*", "HTTP_TRUSTED_PROXIES must be a list"},
		"every address as a proxy":         {"HTTP_TRUSTED_PROXIES", "10.0.0.0/8, 0.0.0.0/0", "HTTP_TRUSTED_PROXIES must be a list"},
		"no issuer":                        {"AUTH_ISSUER", "", "AUTH_ISSUER is required"},
		"no audience":                      {"AUTH_AUDIENCE", "", "AUTH_AUDIENCE is required"},
		"plain JWKS URL":                   {"AUTH_JWKS_URL", "http://identity.example.com/jwks", "must be an https URL"},
		"text for a number":                {"HTTP_PORT", "eighty", "HTTP_PORT must be an integer"},
		"port out of range":                {"HTTP_PORT", "70000", "HTTP_PORT must be from 0"},
		"duration without a unit":          {"SHUTDOWN_GRACE", "15", "SHUTDOWN_GRACE must be a duration with a unit"},
		"unknown log level":                {"LOG_LEVEL", "loud", "LOG_LEVEL must be"},
		"body limit of zero":               {"HTTP_MAX_BODY_BYTES", "0", "HTTP_MAX_BODY_BYTES must be positive"},
		"idle pool above open pool":        {"DATABASE_MAX_IDLE_CONNS", "26", "DATABASE_MAX_IDLE_CONNS must be"},
	} {
		t.Run(name, func(t *testing.T) {
			production(t)
			t.Setenv(tc.key, tc.value)
			_, err := config.Load()
			if err == nil || !strings.Contains(err.Error(), tc.want) {
				t.Fatalf("Load() error = %v, want %q", err, tc.want)
			}
		})
	}
}

// A name other than development or test has the rules of production. An absent
// name means production.
func TestLoadTreatsOtherEnvironmentsAsProduction(t *testing.T) {
	for _, name := range []string{"staging", "prod", ""} {
		t.Run("APP_ENV="+name, func(t *testing.T) {
			production(t)
			t.Setenv("APP_ENV", name)
			t.Setenv("AUTH_ENABLED", "false")
			if _, err := config.Load(); err == nil {
				t.Fatal("Load() accepted a start without authentication")
			}
		})
	}
}

func TestLoadMigrationNeedsOnlyTheDatabase(t *testing.T) {
	if _, err := config.LoadMigration(); err == nil {
		t.Fatal("LoadMigration() accepted a missing DATABASE_URL")
	}
	t.Setenv("DATABASE_URL", "postgres://db/orders?sslmode=verify-full")
	if _, err := config.LoadMigration(); err != nil {
		t.Fatal(err)
	}
}

func TestLoadReportsEveryBadKeyWithoutItsValue(t *testing.T) {
	production(t)
	t.Setenv("HTTP_PORT", "s3cret")
	t.Setenv("LOG_LEVEL", "loud")
	_, err := config.Load()
	if err == nil {
		t.Fatal("Load() accepted bad values")
	}
	for _, key := range []string{"HTTP_PORT", "LOG_LEVEL"} {
		if !strings.Contains(err.Error(), key) {
			t.Errorf("the error does not name %s: %v", key, err)
		}
	}
	if strings.Contains(err.Error(), "s3cret") {
		t.Errorf("the error shows a value: %v", err)
	}
}
