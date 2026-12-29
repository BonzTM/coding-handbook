package auth

import (
	"context"
	"fmt"
	"log/slog"
	"net/http"
	"sync/atomic"
	"time"

	"github.com/MicahParks/keyfunc/v3"
	"golang.org/x/time/rate"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

const (
	fetchTimeout    = 3 * time.Second
	firstFetchRetry = 5 * time.Second
	refreshInterval = time.Hour
	// unknownKeyInterval limits the refresh that an unknown "kid" causes, so a
	// flood of forged tokens cannot flood the identity provider.
	unknownKeyInterval = time.Minute
	maxKeySetBytes     = 1 << 20
)

// Verifier validates tokens with the published keys of the identity provider.
// Fetched keys have no expiry, so an outage of the provider does not stop the
// validation.
type Verifier struct {
	validator

	jwksURL string
	client  *http.Client
	logger  *slog.Logger
	keys    atomic.Pointer[keyfunc.Keyfunc]
}

// NewVerifier returns a Verifier without keys. Run fetches them.
func NewVerifier(cfg config.AuthConfig, client *http.Client, now func() time.Time, logger *slog.Logger) *Verifier {
	bounded := *client
	bounded.Transport = boundedTransport{client.Transport}
	return &Verifier{
		validator: newValidator(cfg.Issuer, cfg.Audience, now),
		jwksURL:   cfg.JWKSURL,
		client:    &bounded,
		logger:    logger,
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

// Run fetches the keys, retries until the first fetch succeeds, and refreshes
// them until ctx ends.
func (v *Verifier) Run(ctx context.Context) error {
	retry := time.NewTicker(firstFetchRetry)
	defer retry.Stop()
	for {
		// The library starts its refresh goroutine before the first fetch. The
		// cancel stops that goroutine when the fetch fails.
		attempt, cancel := context.WithCancel(ctx)
		keys, err := v.fetch(attempt)
		if err == nil {
			v.keys.Store(&keys)
			<-ctx.Done()
			cancel()
			return nil
		}
		cancel()
		v.logFetchError(ctx, err)
		select {
		case <-ctx.Done():
			return nil
		case <-retry.C:
		}
	}
}

func (v *Verifier) fetch(ctx context.Context) (keyfunc.Keyfunc, error) {
	reportFirstError := false
	keys, err := keyfunc.NewDefaultOverrideCtx(ctx, []string{v.jwksURL}, keyfunc.Override{
		Client:                    v.client,
		HTTPTimeout:               fetchTimeout,
		NoErrorReturnFirstHTTPReq: &reportFirstError,
		// The library also applies this value to the refresh request itself.
		RateLimitWaitMax:  fetchTimeout,
		RefreshInterval:   refreshInterval,
		RefreshUnknownKID: rate.NewLimiter(rate.Every(unknownKeyInterval), 1),
		RefreshErrorHandlerFunc: func(string) func(context.Context, error) {
			return v.logFetchError
		},
	})
	if err != nil {
		return nil, fmt.Errorf("fetch the signing keys: %w", err)
	}
	return keys, nil
}

func (v *Verifier) logFetchError(ctx context.Context, err error) {
	v.logger.LogAttrs(ctx, slog.LevelWarn, "signing key fetch failed", telemetry.ErrorAttrs(err)...)
}

// Ready returns an error until the first key fetch succeeds.
func (v *Verifier) Ready(context.Context) error {
	if v.keys.Load() == nil {
		return fmt.Errorf("%w: no signing keys", core.ErrUnavailable)
	}
	return nil
}

// Verify returns the caller of a token. It returns core.ErrUnavailable while no
// keys are loaded, because the token can then be valid.
func (v *Verifier) Verify(ctx context.Context, raw string) (core.Principal, error) {
	if err := v.Ready(ctx); err != nil {
		return core.Principal{}, err
	}
	return v.validate(raw, (*v.keys.Load()).KeyfuncCtx(ctx))
}
