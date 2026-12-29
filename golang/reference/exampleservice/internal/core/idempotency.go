package core

import (
	"context"
	"time"
)

// IdempotencyRetention is how long a stored response can be replayed.
const IdempotencyRetention = 24 * time.Hour

// IdempotencyScope identifies one logical write. It contains the subject, so
// another user of the tenant cannot receive the stored response.
type IdempotencyScope struct {
	TenantID  string
	Subject   string
	Operation string
	Key       string
}

// StoredResponse is the exact success response that a replay returns.
type StoredResponse struct {
	Status int
	Body   []byte
}

// Change applies a write with tx and returns the success response. It returns
// an error for every other result. An error rolls back the change and the claim
// of the key, so the client can retry with the same key.
type Change func(ctx context.Context, tx Writer) (StoredResponse, error)

// IdempotentWrites runs a change and stores its response in one transaction.
type IdempotentWrites interface {
	// Execute returns replayed=true and the stored response when the scope
	// already completed with the same request hash. It returns
	// ErrIdempotencyInProgress or ErrIdempotencyKeyReused for a conflict.
	Execute(ctx context.Context, scope IdempotencyScope, requestHash []byte, change Change) (resp StoredResponse, replayed bool, err error)
}
