// Package core keeps a catalog of the widgets that another service owns. It
// imports only the standard library.
package core

import (
	"context"
	"errors"
	"fmt"
	"strings"
)

// ErrRejected means that a domain rule refuses the change. A retry cannot help.
var ErrRejected = errors.New("change rejected by the catalog")

// Change says that a widget was created or deleted. Version is the version of
// the widget after the change.
type Change struct {
	TenantID string
	WidgetID string
	Version  int64
	Name     string
	Deleted  bool
}

// Fact is what the catalog announces after a change.
type Fact struct {
	TenantID string
	WidgetID string
	Version  int64
	Name     string
	Removed  bool
}

// Tx is one storage transaction. The record of the processed message, the entry
// and the fact commit together or not at all.
type Tx interface {
	// PutEntry stores the change and returns true. It returns false and stores
	// nothing when the entry already has the same or a newer version.
	PutEntry(ctx context.Context, c Change) (bool, error)
	// Announce adds a fact to the outbox.
	Announce(ctx context.Context, f Fact) error
}

// Apply updates the catalog. A delayed retry can put an older change behind a
// newer one, so the version decides and not the order of arrival.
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
	if err := tx.Announce(ctx, Fact{TenantID: c.TenantID, WidgetID: c.WidgetID, Version: c.Version, Name: c.Name, Removed: c.Deleted}); err != nil {
		return fmt.Errorf("announce the change: %w", err)
	}
	return nil
}
