package runtime_test

import (
	"context"
	"errors"
	"log/slog"
	"net"
	"net/http"
	"slices"
	"sync"
	"testing"
	"testing/synctest"
	"time"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/runtime"
	"github.com/example/exampleservice/internal/telemetry"
)

var budget = config.ShutdownConfig{DrainDelay: 5 * time.Second, Grace: 15 * time.Second, Close: 5 * time.Second}

// pipeListener is an in-memory network, because synctest cannot control the
// time of real connections.
type pipeListener struct {
	conns  chan net.Conn
	closed chan struct{}
	once   sync.Once
}

func newPipeListener() *pipeListener {
	return &pipeListener{conns: make(chan net.Conn), closed: make(chan struct{})}
}

func (l *pipeListener) Accept() (net.Conn, error) {
	select {
	case c := <-l.conns:
		return c, nil
	case <-l.closed:
		return nil, net.ErrClosed
	}
}

func (l *pipeListener) Close() error {
	l.once.Do(func() { close(l.closed) })
	return nil
}

func (l *pipeListener) Addr() net.Addr { return &net.TCPAddr{IP: net.IPv4(127, 0, 0, 1)} }

func (l *pipeListener) dial(context.Context, string, string) (net.Conn, error) {
	client, server := net.Pipe()
	select {
	case l.conns <- server:
		return client, nil
	case <-l.closed:
		return nil, net.ErrClosed
	}
}

type fixture struct {
	process *runtime.Process
	client  *http.Client
	signal  context.CancelFunc
	done    chan error
	mu      sync.Mutex
	events  []string
}

func (f *fixture) record(event string) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.events = append(f.events, event)
}

// start runs a service whose /work handler takes the given time.
func start(t *testing.T, work time.Duration, change func(*fixture)) *fixture {
	t.Helper()
	f := &fixture{done: make(chan error, 1)}
	readiness := telemetry.NewReadiness()
	mux := http.NewServeMux()
	mux.HandleFunc("/readyz", func(w http.ResponseWriter, r *http.Request) {
		if !readiness.Ready(r.Context()) {
			w.WriteHeader(http.StatusServiceUnavailable)
		}
	})
	mux.HandleFunc("/work", func(_ http.ResponseWriter, r *http.Request) {
		select {
		case <-time.After(work):
			f.record("work done")
		case <-r.Context().Done():
			f.record("work cancelled")
		}
	})
	listener := newPipeListener()
	f.client = &http.Client{Transport: &http.Transport{DialContext: listener.dial, DisableKeepAlives: true}}
	f.process = &runtime.Process{
		Servers:   []runtime.Server{runtime.HTTP(&http.Server{Handler: mux, ReadHeaderTimeout: time.Second}, listener)},
		Readiness: readiness, Budget: budget, Logger: slog.New(slog.DiscardHandler),
		Tasks: []runtime.Task{func(ctx context.Context) error {
			<-ctx.Done()
			f.record("task stopped")
			return nil
		}},
		Closers: []runtime.Closer{
			{Name: "database", Close: func(context.Context) error { f.record("database closed"); return nil }},
			{Name: "telemetry", Close: func(context.Context) error { f.record("telemetry flushed"); return errors.New("collector down") }},
		},
	}
	if change != nil {
		change(f)
	}
	ctx, cancel := context.WithCancel(t.Context())
	f.signal = cancel
	go func() { f.done <- f.process.Run(ctx) }()
	synctest.Wait()
	return f
}

func (f *fixture) get(t *testing.T, path string) (int, error) {
	t.Helper()
	req, err := http.NewRequestWithContext(t.Context(), http.MethodGet, "http://service"+path, http.NoBody)
	if err != nil {
		t.Fatal(err)
	}
	resp, err := f.client.Do(req)
	if err != nil {
		return 0, err
	}
	return resp.StatusCode, resp.Body.Close()
}

func TestShutdownKeepsServingWhileItDrains(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		f := start(t, 8*time.Second, nil)
		if status, err := f.get(t, "/readyz"); status != http.StatusOK || err != nil {
			t.Fatalf("readyz before the signal: %d %v", status, err)
		}
		slow := make(chan int, 1)
		go func() {
			status, _ := f.get(t, "/work") //nolint:errcheck // a failure leaves the status at 0
			slow <- status
		}()
		synctest.Wait()

		signalled := time.Now()
		f.signal()
		synctest.Wait()
		if status, err := f.get(t, "/readyz"); status != http.StatusServiceUnavailable || err != nil {
			t.Errorf("readyz in the drain delay: %d %v, want 503", status, err)
		}
		if status := <-slow; status != http.StatusOK {
			t.Errorf("the accepted request ended with %d", status)
		}
		if err := <-f.done; err != nil {
			t.Errorf("Run() = %v; a failed flush must not fail the process", err)
		}
		if took := time.Since(signalled); took < budget.DrainDelay || took > 9*time.Second {
			t.Errorf("the shutdown took %s", took)
		}
		want := []string{"work done", "task stopped", "database closed", "telemetry flushed"}
		if !slices.Equal(f.events, want) {
			t.Errorf("order = %q, want %q", f.events, want)
		}
	})
}

func TestShutdownCancelsARequestAfterTheGrace(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		f := start(t, time.Hour, nil)
		go func() { _, _ = f.get(t, "/work") }() //nolint:errcheck // the server closes this connection
		synctest.Wait()
		signalled := time.Now()
		f.signal()
		if err := <-f.done; err != nil {
			t.Errorf("Run() = %v", err)
		}
		synctest.Wait()
		if took := time.Since(signalled); took != budget.DrainDelay+budget.Grace {
			t.Errorf("the shutdown took %s, want %s", took, budget.DrainDelay+budget.Grace)
		}
		if !slices.Contains(f.events, "work cancelled") {
			t.Errorf("events = %q", f.events)
		}
	})
}

func TestShutdownDoesNotWaitForAStuckPart(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		release := make(chan struct{})
		f := start(t, 0, func(f *fixture) {
			f.process.Tasks = []runtime.Task{func(context.Context) error { <-release; return nil }}
			f.process.Closers = []runtime.Closer{{Name: "slow", Close: func(ctx context.Context) error { <-ctx.Done(); return ctx.Err() }}}
		})
		signalled := time.Now()
		f.signal()
		if err := <-f.done; err != nil {
			t.Errorf("Run() = %v", err)
		}
		if took := time.Since(signalled); took != budget.DrainDelay+budget.Close {
			t.Errorf("the shutdown took %s, want %s", took, budget.DrainDelay+budget.Close)
		}
		close(release)
	})
}

func TestAFailedTaskStopsTheProcess(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		boom := errors.New("boom")
		f := start(t, 0, func(f *fixture) {
			f.process.Tasks = append(f.process.Tasks, func(context.Context) error { time.Sleep(time.Minute); return boom })
		})
		if err := <-f.done; !errors.Is(err, boom) {
			t.Errorf("Run() = %v, want the failure of the task", err)
		}
	})
}

func TestEveryKeepsGoingAfterAFailure(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		calls := 0
		ctx, cancel := context.WithTimeout(t.Context(), 3*time.Hour+time.Minute)
		defer cancel()
		task := runtime.Every(time.Hour, "purge", func(context.Context) error { calls++; return errors.New("down") }, slog.New(slog.DiscardHandler))
		if err := task(ctx); err != nil || calls != 3 {
			t.Errorf("%d calls in three hours, %v", calls, err)
		}
	})
}
