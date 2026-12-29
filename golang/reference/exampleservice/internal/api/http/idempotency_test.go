package http_test

import (
	"context"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"sync/atomic"
	"testing"

	httpapi "github.com/example/exampleservice/internal/api/http"
	"github.com/example/exampleservice/internal/core"
)

// hookedStore runs before, and then the real store.
type hookedStore struct {
	core.IdempotentWrites
	before func(ctx context.Context) error
}

func (s hookedStore) Execute(ctx context.Context, scope core.IdempotencyScope, hash []byte, change core.Change) (core.StoredResponse, bool, error) {
	return s.IdempotentWrites.Execute(ctx, scope, hash, func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
		if err := s.before(ctx); err != nil {
			return core.StoredResponse{}, err
		}
		return change(ctx, tx)
	})
}

func withHook(before func(context.Context) error) func(*httpapi.Deps) {
	return func(d *httpapi.Deps) { d.Writes = hookedStore{d.Writes, before} }
}

func TestReplayReturnsTheFirstResponse(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	first := h.send(t, create("writer", "k1", "n"))
	second := h.send(t, create("writer", "k1", "n"))
	if second.Code != http.StatusCreated || second.Body.String() != first.Body.String() {
		t.Errorf("replay = %d %s, want %s", second.Code, second.Body, first.Body)
	}
	if first.Header().Get("Idempotency-Replayed") != "" || second.Header().Get("Idempotency-Replayed") != "true" {
		t.Error("only the replay must carry Idempotency-Replayed")
	}
}

func TestKeyConflicts(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	h.send(t, create("writer", "k1", "n"))
	if w := h.send(t, create("writer", "k1", "other")); w.Code != http.StatusUnprocessableEntity {
		t.Errorf("another body: status %d, want 422", w.Code)
	}
	// Another user of the tenant with the same key and body reaches the change.
	if w := h.send(t, create("other-writer", "k1", "n")); w.Code != http.StatusConflict || parse[problemBody](t, w.Body.Bytes()).Code != "widget_name_taken" {
		t.Errorf("another user received %d %s", w.Code, w.Body)
	}
}

func TestConcurrentDuplicateGetsConflict(t *testing.T) {
	started, finish := make(chan struct{}), make(chan struct{})
	h := newHarness(t, slog.LevelInfo, withHook(func(context.Context) error {
		close(started)
		<-finish
		return nil
	}))
	first := make(chan *httptest.ResponseRecorder)
	go func() {
		w := httptest.NewRecorder()
		h.handler.ServeHTTP(w, create("writer", "k1", "n").build(t.Context()))
		first <- w
	}()
	<-started
	second := h.send(t, create("writer", "k1", "n"))
	close(finish)
	if second.Code != http.StatusConflict || second.Header().Get("Retry-After") == "" {
		t.Errorf("duplicate = %d %v %s", second.Code, second.Header(), second.Body)
	}
	if w := <-first; w.Code != http.StatusCreated {
		t.Errorf("first = %d %s", w.Code, w.Body)
	}
}

// A failure of any kind must leave the key free for a retry.
func TestRetryAfterFailure(t *testing.T) {
	for name, failure := range map[string]error{
		"server error":       errors.New("boom"),
		"dependency failure": core.ErrUnavailable,
		"client error":       core.ErrNameTaken,
	} {
		t.Run(name, func(t *testing.T) {
			var calls atomic.Int32
			h := newHarness(t, slog.LevelInfo, withHook(func(context.Context) error {
				if calls.Add(1) == 1 {
					return failure
				}
				return nil
			}))
			if w := h.send(t, create("writer", "k1", "n")); w.Code < 400 {
				t.Fatalf("first = %d", w.Code)
			}
			if w := h.send(t, create("writer", "k1", "n")); w.Code != http.StatusCreated || w.Header().Get("Idempotency-Replayed") != "" {
				t.Errorf("retry = %d %s", w.Code, w.Body)
			}
		})
	}
}

func TestRetryAfterClientDisconnect(t *testing.T) {
	ctx, disconnect := context.WithCancel(t.Context())
	h := newHarness(t, slog.LevelInfo, withHook(func(context.Context) error {
		disconnect()
		return nil
	}))
	h.sendContext(t, ctx, create("writer", "k1", "n"))
	if w := h.send(t, create("writer", "k1", "n")); w.Code != http.StatusCreated {
		t.Errorf("retry = %d %s", w.Code, w.Body)
	}
}

// largeBody is far over the limit, but it ends. An endless body would use all
// memory of the machine if someone removed the limit.
type largeBody struct{ read int64 }

func (b *largeBody) Read(p []byte) (int, error) {
	if b.read >= 1024*maxBody {
		return 0, io.EOF
	}
	b.read += int64(len(p))
	return len(p), nil
}

func TestLargeBodyUsesBoundedMemory(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	body := &largeBody{}
	req := create("writer", "k1", "n").build(t.Context())
	req.Body, req.ContentLength = io.NopCloser(body), -1
	w := httptest.NewRecorder()
	h.handler.ServeHTTP(w, req)
	if w.Code != http.StatusRequestEntityTooLarge {
		t.Errorf("status = %d, want 413", w.Code)
	}
	if body.read > 4*maxBody {
		t.Errorf("the server read %d bytes, the limit is %d", body.read, maxBody)
	}
}
