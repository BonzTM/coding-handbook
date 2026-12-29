// Package core holds the widget domain and the interfaces that it needs from
// the outside. It imports only the standard library.
package core

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"
	"unicode/utf8"
	"uuid"
)

// The transport maps each of these errors to one status code.
var (
	ErrUnauthenticated = errors.New("no authenticated caller")
	ErrForbidden       = errors.New("caller lacks permission")
	ErrNotFound        = errors.New("widget not found")
	ErrNameTaken       = errors.New("widget name is already in use")
	ErrUnavailable     = errors.New("dependency unavailable")
)

// The field codes that platform/http-contract.md defines.
const (
	CodeRequired      = "required"
	CodeInvalidFormat = "invalid_format"
	CodeOutOfRange    = "out_of_range"
	CodeTooLong       = "too_long"
)

// ValidationError is one invalid input value.
type ValidationError struct {
	Field   string
	Code    string
	Message string
}

func (e *ValidationError) Error() string { return "invalid " + e.Field + ": " + e.Code }

// Invalid returns a ValidationError.
func Invalid(field, code, message string) error {
	return &ValidationError{Field: field, Code: code, Message: message}
}

const maxNameLength = 128

// Page size limits. The service clamps a larger request.
const (
	DefaultPageSize = 20
	MaxPageSize     = 100
)

// Widget is the domain entity. It does not change after creation.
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

// Store is the storage. Every method filters by tenant.
type Store interface {
	// Create returns ErrNameTaken when the tenant already has the name.
	Create(ctx context.Context, w Widget) error
	Get(ctx context.Context, tenantID, id string) (Widget, error)
	// List returns at most limit widgets after the cursor, ordered by creation
	// time and ID. A nil cursor starts at the beginning.
	List(ctx context.Context, tenantID string, after *Cursor, limit int) ([]Widget, error)
}

// Service holds the widget use cases.
type Service struct {
	store Store
	now   func() time.Time
	newID func() string
}

// NewService returns a Service. The clock and the ID source are parameters, so
// tests control both.
func NewService(store Store, now func() time.Time, newID func() string) *Service {
	return &Service{store: store, now: now, newID: newID}
}

// CreateWidget creates a widget in the tenant of the caller.
func (s *Service) CreateWidget(ctx context.Context, name string) (Widget, error) {
	p, err := Authorize(ctx, RoleWriter)
	if err != nil {
		return Widget{}, err
	}
	if name == "" {
		return Widget{}, Invalid("name", CodeRequired, "Name is required.")
	}
	if utf8.RuneCountInString(name) > maxNameLength {
		return Widget{}, Invalid("name", CodeTooLong, fmt.Sprintf("Name must have at most %d characters.", maxNameLength))
	}
	if strings.ContainsRune(name, 0) { // PostgreSQL cannot store it in a text
		return Widget{}, Invalid("name", CodeInvalidFormat, "Name must not contain a NUL character.")
	}
	w := Widget{ID: s.newID(), TenantID: p.TenantID, Name: name, CreatedAt: s.now().UTC().Truncate(time.Microsecond)}
	if err := s.store.Create(ctx, w); err != nil {
		return Widget{}, fmt.Errorf("create widget: %w", err)
	}
	return w, nil
}

// GetWidget returns ErrNotFound for a widget of another tenant.
func (s *Service) GetWidget(ctx context.Context, id string) (Widget, error) {
	p, err := Authorize(ctx, RoleReader)
	if err != nil {
		return Widget{}, err
	}
	if _, err = uuid.Parse(id); err != nil {
		return Widget{}, ErrNotFound // an ID in another form cannot belong to a widget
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
	if size < 0 {
		return Page{}, Invalid("page_size", CodeOutOfRange, "Page size must not be negative.")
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
