package db

import (
	"bytes"
	"context"
	"slices"
	"strings"
	"sync"
	"time"

	"github.com/example/exampleservice/internal/core"
)

// Memory keeps widgets and stored responses in the process. It serves
// development and tests. Config refuses it in every other environment, because
// a second replica would not see its data.
type Memory struct {
	now func() time.Time

	// changes runs one change at a time, as a serializable transaction would.
	changes sync.Mutex

	mu         sync.Mutex
	widgets    []core.Widget
	responses  map[core.IdempotencyScope]memoryResponse
	inProgress map[core.IdempotencyScope]bool
}

type memoryResponse struct {
	requestHash []byte
	response    core.StoredResponse
	expiresAt   time.Time
}

var (
	_ core.Reader           = (*Memory)(nil)
	_ core.IdempotentWrites = (*Memory)(nil)
)

// NewMemory returns an empty store.
func NewMemory(now func() time.Time) *Memory {
	return &Memory{
		now:        now,
		responses:  map[core.IdempotencyScope]memoryResponse{},
		inProgress: map[core.IdempotencyScope]bool{},
	}
}

// Get implements core.Reader.
func (m *Memory) Get(_ context.Context, tenantID, id string) (core.Widget, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, w := range m.widgets {
		if w.TenantID == tenantID && w.ID == id {
			return w, nil
		}
	}
	return core.Widget{}, core.ErrNotFound
}

// List implements core.Reader.
func (m *Memory) List(_ context.Context, tenantID string, after *core.Cursor, limit int) ([]core.Widget, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	found := []core.Widget{}
	for _, w := range m.widgets {
		if w.TenantID == tenantID && (after == nil || compare(w, core.Widget{CreatedAt: after.CreatedAt, ID: after.ID}) > 0) {
			found = append(found, w)
		}
	}
	slices.SortFunc(found, compare)
	return found[:min(limit, len(found))], nil
}

func compare(a, b core.Widget) int {
	if order := a.CreatedAt.Compare(b.CreatedAt); order != 0 {
		return order
	}
	return strings.Compare(a.ID, b.ID)
}

// Execute implements core.IdempotentWrites. It buffers the writes of the change
// and applies them with the response, so an error leaves no trace.
func (m *Memory) Execute(ctx context.Context, scope core.IdempotencyScope, requestHash []byte, change core.Change) (core.StoredResponse, bool, error) {
	stored, found, err := m.claim(scope, requestHash)
	if err != nil || found {
		return stored, found, err
	}
	defer m.release(scope)
	m.changes.Lock()
	defer m.changes.Unlock()

	tx := &memoryWriter{store: m}
	resp, err := change(ctx, tx)
	if err != nil {
		return core.StoredResponse{}, false, err
	}
	if err := ctx.Err(); err != nil {
		return core.StoredResponse{}, false, err
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	m.widgets = append(m.widgets, tx.created...)
	m.responses[scope] = memoryResponse{requestHash: requestHash, response: resp, expiresAt: m.now().Add(core.IdempotencyRetention)}
	return resp, false, nil
}

func (m *Memory) claim(scope core.IdempotencyScope, requestHash []byte) (core.StoredResponse, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.inProgress[scope] {
		return core.StoredResponse{}, false, core.ErrIdempotencyInProgress
	}
	if stored, ok := m.responses[scope]; ok && m.now().Before(stored.expiresAt) {
		if !bytes.Equal(stored.requestHash, requestHash) {
			return core.StoredResponse{}, false, core.ErrIdempotencyKeyReused
		}
		return stored.response, true, nil
	}
	m.inProgress[scope] = true
	return core.StoredResponse{}, false, nil
}

func (m *Memory) release(scope core.IdempotencyScope) {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.inProgress, scope)
}

type memoryWriter struct {
	store   *Memory
	created []core.Widget
}

func (w *memoryWriter) Create(_ context.Context, widget core.Widget) error {
	w.store.mu.Lock()
	defer w.store.mu.Unlock()
	for _, existing := range w.store.widgets {
		if existing.TenantID == widget.TenantID && existing.Name == widget.Name {
			return core.ErrNameTaken
		}
	}
	w.created = append(w.created, widget)
	return nil
}
