// Package core keeps a catalog of the widgets that another service owns. It
// imports only the standard library.
package core

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"
)

// ErrRejected means that a domain rule refuses the change. A retry cannot help.
var ErrRejected = errors.New("change rejected by the catalog")

// Change says that a widget was created or deleted at a point in time.
type Change struct {
	TenantID string
	WidgetID string
	Name     string
	Deleted  bool
	At       time.Time
}

// Fact is what the catalog announces after a change.
type Fact struct {
	TenantID string
	WidgetID string
	Name     string
	Removed  bool
}

// Tx is one storage transaction. The record of the processed message, the entry
// and the fact commit together or not at all.
type Tx interface {
	// PutEntry stores the change and returns true. It returns false and stores
	// nothing when the entry already has the state of a later change.
	PutEntry(ctx context.Context, c Change) (bool, error)
	// Announce adds a fact to the outbox.
	Announce(ctx context.Context, f Fact) error
}

// Apply updates the catalog. Redelivery can change the order of two changes of
// one widget, so an older change after a newer one has no effect.
func Apply(ctx context.Context, tx Tx, c Change) error {
	if !c.Deleted && strings.TrimSpace(c.Name) == "" {
		return fmt.Errorf("%w: the name is blank", ErrRejected)
	}
	stored, err := tx.PutEntry(ctx, c)
	if err != nil {
		return fmt.Errorf("put entry: %w", err)
	}
	if !stored {
		return nil
	}
	if err := tx.Announce(ctx, Fact{TenantID: c.TenantID, WidgetID: c.WidgetID, Name: c.Name, Removed: c.Deleted}); err != nil {
		return fmt.Errorf("announce the change: %w", err)
	}
	return nil
}
