package auth_test

import (
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/rsa"
	"encoding/json/v2"
	"errors"
	"io"
	"log/slog"
	"maps"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"

	"github.com/MicahParks/jwkset"
	"github.com/golang-jwt/jwt/v5"

	"github.com/example/exampleservice/internal/auth"
	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/testutil"
)

// provider is an identity provider that a test controls.
type provider struct {
	key  *rsa.PrivateKey
	jwks []byte
	// discovery is the document at the well-known path.
	discovery string
	mu        sync.Mutex
	down      atomic.Bool
	hang      atomic.Bool
	fetches   atomic.Int32
}

func newProvider(t *testing.T) *provider {
	t.Helper()
	key, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatal(err)
	}
	jwk, err := jwkset.NewJWKFromKey(key.Public(), jwkset.JWKOptions{Metadata: jwkset.JWKMetadataOptions{KID: "key-1", ALG: jwkset.AlgRS256}})
	if err != nil {
		t.Fatal(err)
	}
	raw, err := json.Marshal(map[string]any{"keys": []any{jwk.Marshal()}})
	if err != nil {
		t.Fatal(err)
	}
	return &provider{key: key, jwks: raw}
}

func (p *provider) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path == "/.well-known/openid-configuration" {
		_, _ = io.WriteString(w, p.discovery) //nolint:errcheck // as below
		return
	}
	p.fetches.Add(1)
	if p.hang.Load() {
		<-r.Context().Done()
		return
	}
	if p.down.Load() {
		w.WriteHeader(http.StatusBadGateway)
		return
	}
	p.mu.Lock()
	defer p.mu.Unlock()
	_, _ = w.Write(p.jwks) //nolint:errcheck // the test sees a failed write as a failed fetch
}

func (p *provider) setKeys(jwks []byte) {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.jwks = jwks
}

// start runs a Verifier against the provider on an in-memory network.
func (p *provider) start(t *testing.T, claims map[string]any) *auth.Verifier {
	t.Helper()
	server := httptest.NewTestServer(t, p)
	client := server.Client() // sends every request to the server
	jwksURL := "https://identity.example.com/jwks"
	if p.discovery != "" {
		jwksURL = ""
	}
	issued := time.Unix(int64(claims["iat"].(float64)), 0) //nolint:errcheck,forcetypeassert // the fixture has the claim
	v := auth.NewVerifier(config.AuthConfig{
		Issuer: "https://identity.example.com", Audience: "orders", JWKSURL: jwksURL,
	}, client, func() time.Time { return issued }, slog.New(slog.DiscardHandler))
	ctx, cancel := context.WithCancel(t.Context())
	done := make(chan error, 1)
	go func() { done <- v.Run(ctx) }()
	t.Cleanup(func() {
		cancel()
		if err := <-done; err != nil {
			t.Error(err)
		}
	})
	synctest.Wait()
	return v
}

func fixtureClaims(t *testing.T) map[string]any {
	t.Helper()
	var claims map[string]any
	if err := json.Unmarshal(testutil.Fixture(t, "access-token-claims.json"), &claims); err != nil {
		t.Fatal(err)
	}
	return claims
}

type tokenOptions struct {
	method jwt.SigningMethod
	key    any
	header map[string]any
	claims map[string]any
}

func sign(t *testing.T, o tokenOptions) string {
	t.Helper()
	token := jwt.NewWithClaims(o.method, jwt.MapClaims(o.claims))
	token.Header["typ"], token.Header["kid"] = "at+jwt", "key-1"
	maps.Copy(token.Header, o.header)
	raw, err := token.SignedString(o.key)
	if err != nil {
		t.Fatal(err)
	}
	return raw
}

func TestVerifyAcceptsThePlatformToken(t *testing.T) {
	p := newProvider(t)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		for _, typ := range []string{"at+jwt", "application/at+jwt"} {
			got, err := v.Verify(t.Context(), sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, map[string]any{"typ": typ}, claims}))
			if err != nil {
				t.Fatal(err)
			}
			if got.Subject != "user-1" || got.TenantID != "tenant-1" || len(got.Roles) != 2 || got.Roles[0] != "orders.reader" {
				t.Errorf("caller = %+v", got)
			}
		}
	})
}

func TestVerifyRejects(t *testing.T) {
	p := newProvider(t)
	stranger, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatal(err)
	}
	curve, err := ecdsa.GenerateKey(elliptic.P384(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	base := fixtureClaims(t)
	issued := base["iat"].(float64) //nolint:errcheck,forcetypeassert // the fixture has the claim
	with := func(name string, value any) map[string]any {
		c := maps.Clone(base)
		if value == nil {
			delete(c, name)
		} else {
			c[name] = value
		}
		return c
	}
	for name, o := range map[string]tokenOptions{
		"wrong signature":  {jwt.SigningMethodRS256, stranger, nil, base},
		"unknown key":      {jwt.SigningMethodRS256, stranger, map[string]any{"kid": "key-2"}, base},
		"no signature":     {jwt.SigningMethodNone, jwt.UnsafeAllowNoneSignatureType, nil, base},
		"HMAC":             {jwt.SigningMethodHS256, []byte("public key as a secret"), nil, base},
		"algorithm RS512":  {jwt.SigningMethodRS512, p.key, nil, base},
		"algorithm ES384":  {jwt.SigningMethodES384, curve, nil, base},
		"ID token":         {jwt.SigningMethodRS256, p.key, map[string]any{"typ": "JWT"}, base},
		"no type":          {jwt.SigningMethodRS256, p.key, map[string]any{"typ": nil}, base},
		"wrong issuer":     {jwt.SigningMethodRS256, p.key, nil, with("iss", "https://identity.example.com/")},
		"wrong audience":   {jwt.SigningMethodRS256, p.key, nil, with("aud", []string{"billing"})},
		"expired":          {jwt.SigningMethodRS256, p.key, nil, with("exp", issued-61)},
		"no expiry":        {jwt.SigningMethodRS256, p.key, nil, with("exp", nil)},
		"not valid yet":    {jwt.SigningMethodRS256, p.key, nil, with("nbf", issued+61)},
		"no subject":       {jwt.SigningMethodRS256, p.key, nil, with("sub", nil)},
		"no tenant":        {jwt.SigningMethodRS256, p.key, nil, with("tenant_id", nil)},
		"tenant is empty":  {jwt.SigningMethodRS256, p.key, nil, with("tenant_id", "")},
		"tenant is number": {jwt.SigningMethodRS256, p.key, nil, with("tenant_id", 7)},
	} {
		t.Run(name, func(t *testing.T) {
			raw := sign(t, o)
			synctest.Test(t, func(t *testing.T) {
				v := p.start(t, base)
				if _, err := v.Verify(t.Context(), raw); !errors.Is(err, auth.ErrInvalidToken) {
					t.Errorf("Verify() error = %v, want ErrInvalidToken", err)
				}
			})
		})
	}
}

// The caller chooses the claims and the key ID of a refused token. The log must
// not repeat them.
func TestTheErrorOfATokenDoesNotQuoteIt(t *testing.T) {
	const data = "ada@example.com"
	p := newProvider(t)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		claims["iss"], claims["exp"], claims["sub"] = data, data, data
		unknown := jwt.NewWithClaims(jwt.SigningMethodRS256, jwt.MapClaims(fixtureClaims(t)))
		unknown.Header["kid"] = data
		withKey, err := unknown.SignedString(p.key)
		if err != nil {
			t.Fatal(err)
		}
		for name, token := range map[string]string{
			"claims": sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, nil, claims}), "key ID": withKey, "no token": data,
		} {
			_, err := v.Verify(t.Context(), token)
			if err == nil || strings.Contains(err.Error(), data) {
				t.Errorf("%s: Verify() error = %v", name, err)
			}
		}
	})
}

// The service is not ready without keys, recovers when the provider does, and
// survives a later outage with the keys that it has.
func TestProviderOutage(t *testing.T) {
	p := newProvider(t)
	p.down.Store(true)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		token := sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, nil, claims})
		if _, err := v.Verify(t.Context(), token); !errors.Is(err, core.ErrUnavailable) || v.Ready(t.Context()) == nil {
			t.Fatalf("before the first fetch: Verify() error = %v", err)
		}
		p.down.Store(false)
		time.Sleep(6 * time.Second)
		if err := v.Ready(t.Context()); err != nil {
			t.Fatalf("after the provider recovered: %v", err)
		}
		p.down.Store(true)
		time.Sleep(23 * time.Hour)
		if _, err := v.Verify(t.Context(), token); err != nil {
			t.Errorf("after an outage of 23 hours: %v", err)
		}
		time.Sleep(2 * time.Hour)
		if _, err := v.Verify(t.Context(), token); !errors.Is(err, core.ErrUnavailable) || v.Ready(t.Context()) == nil {
			t.Errorf("after an outage of 25 hours: Verify() error = %v", err)
		}
		p.down.Store(false)
		time.Sleep(2 * time.Minute)
		if _, err := v.Verify(t.Context(), token); err != nil {
			t.Errorf("after the outage: %v", err)
		}
	})
}

func TestDiscovery(t *testing.T) {
	for name, tc := range map[string]struct {
		document string
		ready    bool
	}{
		"valid":            {`{"issuer":"https://identity.example.com","jwks_uri":"https://keys.example.com/k","extra":1}`, true},
		"another issuer":   {`{"issuer":"https://identity.example.com/other","jwks_uri":"https://keys.example.com/k"}`, false},
		"plain key server": {`{"issuer":"https://identity.example.com","jwks_uri":"http://keys.example.com/k"}`, false},
		"no key server":    {`{"issuer":"https://identity.example.com"}`, false},
	} {
		t.Run(name, func(t *testing.T) {
			p := newProvider(t)
			p.discovery = tc.document
			synctest.Test(t, func(t *testing.T) {
				if v := p.start(t, fixtureClaims(t)); (v.Ready(t.Context()) == nil) != tc.ready {
					t.Errorf("Ready() = %v, want ready=%v", v.Ready(t.Context()), tc.ready)
				}
			})
		})
	}
}

func TestAKeySetOverTheLimitIsRefused(t *testing.T) {
	p := newProvider(t)
	padding := bytes.Repeat([]byte(" "), 1<<20) // ends just over the limit
	p.jwks = append(padding, p.jwks...)
	synctest.Test(t, func(t *testing.T) {
		if v := p.start(t, fixtureClaims(t)); v.Ready(t.Context()) == nil {
			t.Error("the verifier read a key set over the limit")
		}
	})
}

func TestAWithdrawnKeyStopsWithinAnHour(t *testing.T) {
	p, other := newProvider(t), newProvider(t)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		token := sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, nil, claims})
		if _, err := v.Verify(t.Context(), token); err != nil {
			t.Fatal(err)
		}
		p.setKeys(other.jwks) // the same key ID with another key
		time.Sleep(61 * time.Minute)
		if _, err := v.Verify(t.Context(), token); err == nil {
			t.Error("the withdrawn key still works")
		}
	})
}

// A provider that accepts the connection and never answers must not hold a
// request with a known key.
func TestAKnownKeyNeverWaitsForTheProvider(t *testing.T) {
	p := newProvider(t)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		token := sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, nil, claims})
		p.hang.Store(true)
		time.Sleep(time.Hour) // the refresh starts now and hangs
		start := time.Now()
		if _, err := v.Verify(t.Context(), token); err != nil || time.Since(start) != 0 {
			t.Errorf("Verify() = %v after %s", err, time.Since(start))
		}
		p.hang.Store(false)
	})
}

func TestUnknownKeysDoNotFloodTheProvider(t *testing.T) {
	p := newProvider(t)
	synctest.Test(t, func(t *testing.T) {
		claims := fixtureClaims(t)
		v := p.start(t, claims)
		forged := sign(t, tokenOptions{jwt.SigningMethodRS256, p.key, map[string]any{"kid": "key-2"}, claims})
		for range 20 {
			if _, err := v.Verify(t.Context(), forged); !errors.Is(err, auth.ErrInvalidToken) {
				t.Fatal(err)
			}
		}
		if got := p.fetches.Load(); got != 2 {
			t.Errorf("the provider received %d fetches, want the first and one refresh", got)
		}
	})
}
