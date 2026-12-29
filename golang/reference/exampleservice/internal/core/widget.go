// Package core holds the widget domain and the interfaces that it needs from
// the outside. It imports only the standard library.
package core

import (
	"context"
	"fmt"
	"strings"
	"time"
	"unicode/utf8"
)

const maxNameLength = 128

// Page size limits. The service clamps a larger request.
const (
	DefaultPageSize = 20
	MaxPageSize     = 100
)

// Widget is the domain entity. It does not change after creation, so it has no
// version for concurrent updates.
type Widget struct {
	ID        string
	TenantID  string
	Name      string
	CreatedAt time.Time
}

// Page is one page of widgets. Next is nil on the last page.
type Page struct {
	Widgets []Widget
	Next    *Cursor
}

// Reader is the read side of the storage. Every method filters by tenant, so a
// missing check in a caller cannot show data of another tenant.
type Reader interface {
	Get(ctx context.Context, tenantID, id string) (Widget, error)
	// List returns at most limit widgets after the cursor, ordered by creation
	// time and ID. A nil cursor starts at the beginning.
	List(ctx context.Context, tenantID string, after *Cursor, limit int) ([]Widget, error)
}

// Writer is the write side of the storage inside one transaction. See
// IdempotentWrites.
type Writer interface {
	// Create returns ErrNameTaken when the tenant already has the name.
	Create(ctx context.Context, w Widget) error
}

// Service holds the widget use cases.
type Service struct {
	store Reader
	now   func() time.Time
	newID func() string
}

// NewService returns a Service. The clock and the ID source are parameters, so
// tests control both.
func NewService(store Reader, now func() time.Time, newID func() string) *Service {
	return &Service{store: store, now: now, newID: newID}
}

// CreateWidget validates the input and writes the widget with tx. The tenant
// comes from the caller, never from the input.
func (s *Service) CreateWidget(ctx context.Context, tx Writer, name string) (Widget, error) {
	p, err := Authorize(ctx, RoleWriter)
	if err != nil {
		return Widget{}, err
	}
	if err := validateName(name); err != nil {
		return Widget{}, err
	}
	w := Widget{
		ID:       s.newID(),
		TenantID: p.TenantID,
		Name:     name,
		// PostgreSQL stores microseconds. Without the truncation the response to
		// the create differs from every later read.
		CreatedAt: s.now().UTC().Truncate(time.Microsecond),
	}
	if err := tx.Create(ctx, w); err != nil {
		return Widget{}, fmt.Errorf("create widget: %w", err)
	}
	return w, nil
}

func validateName(name string) error {
	switch {
	case name == "":
		return Invalid("name", CodeRequired, "Name is required.")
	case utf8.RuneCountInString(name) > maxNameLength:
		return Invalid("name", CodeTooLong, fmt.Sprintf("Name must have at most %d characters.", maxNameLength))
	case strings.ContainsRune(name, 0): // PostgreSQL cannot store it in a text
		return Invalid("name", CodeInvalidFormat, "Name must not contain a NUL character.")
	default:
		return nil
	}
}

// GetWidget returns ErrNotFound for a widget of another tenant.
func (s *Service) GetWidget(ctx context.Context, id string) (Widget, error) {
	p, err := Authorize(ctx, RoleReader)
	if err != nil {
		return Widget{}, err
	}
	w, err := s.store.Get(ctx, p.TenantID, id)
	if err != nil {
		return Widget{}, fmt.Errorf("get widget: %w", err)
	}
	return w, nil
}

// ListWidgets returns the page after the cursor. A size of 0 selects the default.
func (s *Service) ListWidgets(ctx context.Context, after *Cursor, size int) (Page, error) {
	p, err := Authorize(ctx, RoleReader)
	if err != nil {
		return Page{}, err
	}
	if size == 0 {
		size = DefaultPageSize
	}
	size = min(size, MaxPageSize)

	// One extra row shows whether another page exists, without a count.
	widgets, err := s.store.List(ctx, p.TenantID, after, size+1)
	if err != nil {
		return Page{}, fmt.Errorf("list widgets: %w", err)
	}
	if len(widgets) <= size {
		return Page{Widgets: widgets}, nil
	}
	last := widgets[size-1]
	return Page{Widgets: widgets[:size], Next: &Cursor{CreatedAt: last.CreatedAt, ID: last.ID}}, nil
}
