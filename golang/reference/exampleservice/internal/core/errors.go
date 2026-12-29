package core

import "errors"

// The transport maps each of these errors to one status and one code.
var (
	ErrUnauthenticated = errors.New("no authenticated caller")
	ErrForbidden       = errors.New("caller lacks permission")
	ErrNotFound        = errors.New("widget not found")
	ErrNameTaken       = errors.New("widget name is already in use")
	// ErrUnavailable means that a required dependency does not answer.
	ErrUnavailable = errors.New("dependency unavailable")
	// ErrIdempotencyInProgress means that another request with the key runs now.
	ErrIdempotencyInProgress = errors.New("a request with this idempotency key is in progress")
	// ErrIdempotencyKeyReused means that the key belongs to a different body.
	ErrIdempotencyKeyReused = errors.New("the idempotency key was used with a different request body")
)

// The field codes that platform/http-contract.md defines.
const (
	CodeRequired      = "required"
	CodeInvalidType   = "invalid_type"
	CodeInvalidFormat = "invalid_format"
	CodeOutOfRange    = "out_of_range"
	CodeTooLong       = "too_long"
	CodeUnknownField  = "unknown_field"
)

// FieldError is one invalid input value. Field is the path as the client sent it.
type FieldError struct {
	Field   string
	Code    string
	Message string
}

// ValidationError lists every invalid input value of a request.
type ValidationError struct{ Fields []FieldError }

func (e *ValidationError) Error() string { return "request validation failed" }

// Invalid returns a ValidationError for one field.
func Invalid(field, code, message string) error {
	return &ValidationError{Fields: []FieldError{{Field: field, Code: code, Message: message}}}
}
