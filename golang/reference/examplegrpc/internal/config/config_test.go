package config_test

import (
	"strings"
	"testing"

	"github.com/example/examplegrpc/internal/config"
)

func set(t *testing.T, values map[string]string) {
	t.Helper()
	t.Setenv("APP_ENV", "") // the value of the developer must not reach a test
	for key, value := range values {
		t.Setenv(key, value)
	}
}

func TestLoadInDevelopment(t *testing.T) {
	set(t, map[string]string{"APP_ENV": "development", "AUTH_ENABLED": "false"})
	cfg, err := config.Load()
	if err != nil {
		t.Fatal(err)
	}
	if cfg.GRPC.Addr != "127.0.0.1:9090" || cfg.ProbeAddr != "127.0.0.1:8080" || !cfg.GRPC.Reflection {
		t.Errorf("config = %+v", cfg)
	}
}

func TestLoadRejects(t *testing.T) {
	for name, tc := range map[string]struct {
		env  map[string]string
		want string
	}{
		"no settings at all":           {nil, "AUTH_ISSUER is required"},
		"memory store in production":   {map[string]string{"APP_ENV": "production"}, "keeps its data in memory"},
		"no authentication in staging": {map[string]string{"APP_ENV": "staging", "AUTH_ENABLED": "false"}, `AUTH_ENABLED=false is not allowed when APP_ENV is "staging"`},
		"plaintext in production":      {map[string]string{"APP_ENV": "production"}, "GRPC_TLS_BY_PLATFORM=true"},
		"plain issuer":                 {map[string]string{"AUTH_ISSUER": "http://identity.example.com"}, "AUTH_ISSUER must be an https URL"},
		"plain JWKS URL":               {map[string]string{"AUTH_JWKS_URL": "http://identity.example.com"}, "must be an https URL"},
		"certificate without key":      {map[string]string{"GRPC_TLS_CERT_FILE": "tls.crt"}, "together"},
		"client CA without TLS":        {map[string]string{"GRPC_TLS_CLIENT_CA_FILE": "ca.crt"}, "needs GRPC_TLS_CERT_FILE"},
		"port out of range":            {map[string]string{"GRPC_PORT": "70000"}, "GRPC_PORT must be a port number"},
		"no concurrent calls":          {map[string]string{"GRPC_MAX_CONCURRENT_CALLS": "0"}, "GRPC_MAX_CONCURRENT_CALLS must be from 1"},
		"no connections":               {map[string]string{"GRPC_MAX_CONNECTIONS": "0"}, "GRPC_MAX_CONNECTIONS must be positive"},
		"duration without a unit":      {map[string]string{"GRPC_CALL_TIMEOUT": "10"}, "GRPC_CALL_TIMEOUT must be a duration"},
	} {
		t.Run(name, func(t *testing.T) {
			set(t, tc.env)
			_, err := config.Load()
			if err == nil || !strings.Contains(err.Error(), tc.want) {
				t.Fatalf("Load() error = %v, want %q", err, tc.want)
			}
		})
	}
}
