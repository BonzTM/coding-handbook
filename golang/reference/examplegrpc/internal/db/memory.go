// Package db holds the storage. This reference has only a memory store, so its
// config refuses every environment except development and test. For PostgreSQL,
// copy internal/db of the HTTP reference.
package db

import (
	"context"
	"slices"
	"strings"
	"sync"

	"github.com/example/examplegrpc/internal/core"
)

// Memory implements core.Store. It is safe for concurrent use.
type Memory struct {
	mu      sync.Mutex
	widgets []core.Widget
}

var _ core.Store = (*Memory)(nil)

// Create implements core.Store.
func (m *Memory) Create(_ context.Context, w core.Widget) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, existing := range m.widgets {
		if existing.TenantID == w.TenantID && existing.Name == w.Name {
			return core.ErrNameTaken
		}
	}
	m.widgets = append(m.widgets, w)
	return nil
}

// Get implements core.Store.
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

// List implements core.Store.
func (m *Memory) List(_ context.Context, tenantID string, after *core.Cursor, limit int) ([]core.Widget, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	var found []core.Widget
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
