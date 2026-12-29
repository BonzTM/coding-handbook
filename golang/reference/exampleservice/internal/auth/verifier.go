package auth

import (
	"context"
	"encoding/json/v2"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"strings"
	"sync/atomic"
	"time"

	"github.com/MicahParks/jwkset"
	"github.com/MicahParks/keyfunc/v3"
	"golang.org/x/time/rate"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

const (
	fetchTimeout    = 3 * time.Second
	firstFetchRetry = 5 * time.Second
	refreshRetry    = time.Minute
	// refreshInterval limits how long a withdrawn key still works.
	refreshInterval = time.Hour
	// maxKeyAge limits how long an outage of the provider can hide a withdrawal.
	maxKeyAge = 24 * time.Hour
	// unknownKeyInterval limits the refresh that an unknown "kid" causes, so a
	// flood of forged tokens cannot flood the identity provider.
	unknownKeyInterval = time.Minute
	maxKeySetBytes     = 1 << 20
)

// Verifier validates tokens with the published keys of the identity provider.
// It fetches them in the background. A request with a known key never waits for
// the provider.
type Verifier struct {
	validator

	issuer      string
	jwksURL     string // empty selects the discovery
	client      *http.Client
	logger      *slog.Logger
	unknownKeys *rate.Limiter
	keys        atomic.Pointer[keySet]
}

type keySet struct {
	keyfunc   keyfunc.Keyfunc
	fetchedAt time.Time
}

// NewVerifier returns a Verifier without keys. Run fetches them.
func NewVerifier(cfg config.AuthConfig, client *http.Client, now func() time.Time, logger *slog.Logger) *Verifier {
	bounded := *client
	bounded.Transport = boundedTransport{client.Transport}
	return &Verifier{
		validator:   newValidator(cfg.Issuer, cfg.Audience, now),
		issuer:      cfg.Issuer,
		jwksURL:     cfg.JWKSURL,
		client:      &bounded,
		logger:      logger,
		unknownKeys: rate.NewLimiter(rate.Every(unknownKeyInterval), 1),
	}
}

// boundedTransport limits the response. The library decodes it without a limit.
type boundedTransport struct{ next http.RoundTripper }

func (t boundedTransport) RoundTrip(r *http.Request) (*http.Response, error) {
	next := t.next
	if next == nil {
		next = http.DefaultTransport
	}
	resp, err := next.RoundTrip(r)
	if err != nil {
		return nil, fmt.Errorf("call the identity provider: %w", err)
	}
	resp.Body = http.MaxBytesReader(nil, resp.Body, maxKeySetBytes)
	return resp, nil
}

// Run fetches the keys every hour until ctx ends. After a failure it keeps the
// old keys and tries again sooner.
func (v *Verifier) Run(ctx context.Context) error {
	for {
		wait := refreshInterval
		if keys, err := v.fetch(ctx); err == nil {
			v.keys.Store(&keySet{keyfunc: keys, fetchedAt: time.Now()})
		} else {
			v.logFetchError(ctx, err)
			wait = refreshRetry
			if v.keys.Load() == nil {
				wait = firstFetchRetry
			}
		}
		select {
		case <-ctx.Done():
			return nil
		case <-time.After(wait):
		}
	}
}

// keysURL returns the configured address, or the one that the provider
// publishes in its discovery document.
func (v *Verifier) keysURL(ctx context.Context) (string, error) {
	if v.jwksURL != "" {
		return v.jwksURL, nil
	}
	ctx, cancel := context.WithTimeout(ctx, fetchTimeout)
	defer cancel()
	address := strings.TrimSuffix(v.issuer, "/") + "/.well-known/openid-configuration"
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, address, http.NoBody)
	if err != nil {
		return "", fmt.Errorf("build the discovery request: %w", err)
	}
	resp, err := v.client.Do(req)
	if err != nil {
		return "", fmt.Errorf("fetch the discovery document: %w", err)
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return "", fmt.Errorf("fetch the discovery document: status %d", resp.StatusCode)
	}
	var found struct {
		Issuer  string `json:"issuer"`
		JWKSURI string `json:"jwks_uri"`
	}
	if err := json.UnmarshalRead(resp.Body, &found); err != nil {
		return "", errors.New("the discovery document is not the expected JSON")
	}
	// OpenID Connect Discovery 4.3 requires the exact issuer. Another one means
	// that the document describes another provider.
	if found.Issuer != v.issuer {
		return "", fmt.Errorf("the discovery document names the issuer %q", found.Issuer)
	}
	if strings.HasPrefix(v.issuer, "https://") && !strings.HasPrefix(found.JWKSURI, "https://") {
		return "", errors.New("the discovery document names no https key address")
	}
	return found.JWKSURI, nil
}

func (v *Verifier) fetch(ctx context.Context) (keyfunc.Keyfunc, error) {
	address, err := v.keysURL(ctx)
	if err != nil {
		return nil, err
	}
	published, err := jwkset.NewStorageFromHTTP(address, jwkset.HTTPClientStorageOptions{
		Client: v.client, Ctx: ctx, HTTPTimeout: fetchTimeout, RefreshErrorHandler: v.logFetchError,
	})
	if err != nil {
		return nil, fmt.Errorf("fetch the signing keys: %w", err)
	}
	found, err := published.KeyReadAll(ctx)
	if err != nil || len(found) == 0 {
		return nil, errors.Join(errors.New("the provider publishes no signing key"), err)
	}
	storage, err := jwkset.NewHTTPClient(jwkset.HTTPClientOptions{
		HTTPURLs:          map[string]jwkset.Storage{address: published},
		RateLimitWaitMax:  fetchTimeout,
		RefreshUnknownKID: v.unknownKeys,
	})
	if err != nil {
		return nil, fmt.Errorf("combine the signing keys: %w", err)
	}
	keys, err := keyfunc.New(keyfunc.Options{Ctx: ctx, Storage: storage})
	if err != nil {
		return nil, fmt.Errorf("use the signing keys: %w", err)
	}
	return keys, nil
}

func (v *Verifier) logFetchError(ctx context.Context, err error) {
	v.logger.LogAttrs(ctx, slog.LevelWarn, "signing key fetch failed", telemetry.ErrorAttrs(err)...)
}

// Ready returns an error until the first fetch succeeds, and when the last
// success is too old.
func (v *Verifier) Ready(context.Context) error {
	_, err := v.current()
	return err
}

func (v *Verifier) current() (*keySet, error) {
	keys := v.keys.Load()
	if keys == nil || time.Since(keys.fetchedAt) > maxKeyAge {
		return nil, fmt.Errorf("%w: no current signing keys", core.ErrUnavailable)
	}
	return keys, nil
}

// Verify returns the caller of a token. It returns core.ErrUnavailable without
// current keys, because the token can then be valid.
func (v *Verifier) Verify(ctx context.Context, raw string) (core.Principal, error) {
	keys, err := v.current()
	if err != nil {
		return core.Principal{}, err
	}
	return v.validate(raw, keys.keyfunc.KeyfuncCtx(ctx))
}
