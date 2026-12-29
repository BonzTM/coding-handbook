package core

import (
	"context"
	"fmt"
	"slices"
)

// Role permits one kind of action on one resource.
type Role string

// The roles that the service checks. The names follow platform/security.md.
const (
	RoleReader Role = "widgets.reader"
	RoleWriter Role = "widgets.writer"
)

// Principal is the authenticated caller. Subject and TenantID are never empty.
type Principal struct {
	Subject  string
	TenantID string
	Roles    []Role
}

type principalKey struct{}

// WithPrincipal stores the caller in the request context.
func WithPrincipal(ctx context.Context, p Principal) context.Context {
	return context.WithValue(ctx, principalKey{}, p)
}

// PrincipalFrom returns the caller. The result is false when there is none.
func PrincipalFrom(ctx context.Context) (Principal, bool) {
	p, ok := ctx.Value(principalKey{}).(Principal)
	return p, ok
}

// Authorize returns the caller if it has the role. Every use case calls it, so
// a transport that forgets the check cannot open a use case.
func Authorize(ctx context.Context, want Role) (Principal, error) {
	p, ok := PrincipalFrom(ctx)
	if !ok {
		return Principal{}, ErrUnauthenticated
	}
	if !slices.Contains(p.Roles, want) {
		return Principal{}, fmt.Errorf("%w: role %s is required", ErrForbidden, want)
	}
	return p, nil
}
