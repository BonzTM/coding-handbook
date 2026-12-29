package main

import (
	"context"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"strconv"
	"testing"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"
	healthpb "google.golang.org/grpc/health/grpc_health_v1"
)

// keySet is the public key of RFC 7517, appendix A.1.
const keySet = `{"keys":[{"kty":"EC","crv":"P-256","use":"sig","alg":"ES256","kid":"1",
	"x":"MKBCTNIcKUSDii11ySs3526iDZ8AiTo7Tu6KPAqv7D4","y":"4Etl6SRW2YiLUrN5vfvVHuhp7x8PxltmWWlbbM4IFyM"}]}`

type process struct {
	calls, probes string
	keys          chan struct{} // close it, and the identity provider answers
	signal        context.CancelFunc
	exit          chan int
}

func freeAddress(t *testing.T) (address, port string) {
	t.Helper()
	listener, err := (&net.ListenConfig{}).Listen(t.Context(), "tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address = listener.Addr().String()
	if _, port, err = net.SplitHostPort(address); err != nil {
		t.Fatal(err)
	}
	if err := listener.Close(); err != nil {
		t.Fatal(err)
	}
	return address, port
}

func startProcess(t *testing.T, connections int) *process {
	t.Helper()
	p := &process{keys: make(chan struct{}), exit: make(chan int, 1)}
	provider := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case <-p.keys:
			if _, err := io.WriteString(w, keySet); err != nil {
				t.Error(err)
			}
		case <-r.Context().Done():
		}
	}))
	t.Cleanup(provider.Close)
	var callPort, probePort string
	p.calls, callPort = freeAddress(t)
	p.probes, probePort = freeAddress(t)
	for key, value := range map[string]string{
		"APP_ENV": "test", "GRPC_PORT": callPort, "HTTP_PORT": probePort, "GRPC_MAX_CONNECTIONS": strconv.Itoa(connections),
		"AUTH_ISSUER": provider.URL, "AUTH_JWKS_URL": provider.URL, "AUTH_AUDIENCE": "widgets", "SHUTDOWN_DRAIN_DELAY": "1s",
	} {
		t.Setenv(key, value)
	}
	ctx, cancel := context.WithCancel(t.Context())
	p.signal = cancel
	go func() { p.exit <- run(ctx, nil, io.Discard) }()
	t.Cleanup(func() {
		cancel()
		if code := <-p.exit; code != 0 {
			t.Errorf("exit code %d", code)
		}
	})
	return p
}

func (p *process) health(t *testing.T) healthpb.HealthClient {
	t.Helper()
	conn, err := grpc.NewClient(p.calls, grpc.WithTransportCredentials(insecure.NewCredentials()), grpc.WithDefaultCallOptions(grpc.WaitForReady(true)))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = conn.Close() })
	return healthpb.NewHealthClient(conn)
}

func (p *process) readyz(t *testing.T) int {
	t.Helper()
	req, err := http.NewRequestWithContext(t.Context(), http.MethodGet, "http://"+p.probes+"/readyz", http.NoBody)
	if err != nil {
		t.Fatal(err)
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	return resp.StatusCode
}

func TestHealthFromTheStartToTheDrain(t *testing.T) {
	p := startProcess(t, 10)
	ctx, cancel := context.WithTimeout(t.Context(), 20*time.Second)
	defer cancel()
	watch, err := p.health(t).Watch(ctx, &healthpb.HealthCheckRequest{})
	if err != nil {
		t.Fatal(err)
	}
	expect := func(when string, state healthpb.HealthCheckResponse_ServingStatus, code int) {
		t.Helper()
		if got, err := watch.Recv(); err != nil || got.GetStatus() != state {
			t.Fatalf("%s: Watch() = %v, %v, want %v", when, got.GetStatus(), err, state)
		}
		if got := p.readyz(t); got != code {
			t.Errorf("%s: /readyz = %d, want %d", when, got, code)
		}
	}
	expect("without keys", healthpb.HealthCheckResponse_NOT_SERVING, http.StatusServiceUnavailable)
	close(p.keys)
	expect("with keys", healthpb.HealthCheckResponse_SERVING, http.StatusOK)
	p.signal()
	expect("in the drain", healthpb.HealthCheckResponse_NOT_SERVING, http.StatusServiceUnavailable)

	drained := time.Now()
	if _, err := watch.Recv(); err == nil || ctx.Err() != nil {
		t.Errorf("Watch() after the drain: %v", err)
	}
	if waited := time.Since(drained); waited > 10*time.Second { // the grace period is 15 seconds
		t.Errorf("the open watch held the shutdown for %s", waited)
	}
}

func TestConnectionsHaveALimit(t *testing.T) {
	p := startProcess(t, 1)
	check := func(client healthpb.HealthClient, limit time.Duration) error {
		ctx, cancel := context.WithTimeout(t.Context(), limit)
		defer cancel()
		_, err := client.Check(ctx, &healthpb.HealthCheckRequest{})
		return err
	}
	if err := check(p.health(t), 10*time.Second); err != nil {
		t.Fatalf("the first connection: %v", err)
	}
	if err := check(p.health(t), 500*time.Millisecond); err == nil {
		t.Error("the server serves a connection above the limit")
	}
}
