package db

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"fmt"
	"io"
	"strings"
	"syscall"

	"github.com/jackc/pgx/v5/pgconn"
)

// driverError hides the text of the driver. That text can quote a value that a
// client sent, and so can the fields Detail and Where. The SQLSTATE and the names
// from the schema say what happened. errors.Is and errors.AsType still see the
// cause.
type driverError struct{ cause error }

func (e driverError) Unwrap() error { return e.cause }

func (e driverError) Error() string {
	if connect, ok := errors.AsType[*pgconn.ConnectError](e.cause); ok {
		return connect.Error() // it names only the address, the user and the database
	}
	if refused, ok := errors.AsType[*pgconn.PgError](e.cause); ok {
		return describe(refused)
	}
	if number, ok := errors.AsType[syscall.Errno](e.cause); ok {
		return number.Error()
	}
	for _, known := range []error{
		context.Canceled, context.DeadlineExceeded, sql.ErrNoRows, sql.ErrTxDone, sql.ErrConnDone, driver.ErrBadConn, io.ErrUnexpectedEOF,
	} {
		if errors.Is(e.cause, known) {
			return known.Error()
		}
	}
	return "the driver refuses the call" // for example a value that it cannot encode
}

func describe(e *pgconn.PgError) string {
	parts := []string{"SQLSTATE " + e.Code}
	for _, name := range []struct{ kind, value string }{
		{"constraint", e.ConstraintName}, {"table", e.TableName}, {"column", e.ColumnName},
	} {
		if name.value != "" {
			parts = append(parts, name.kind+" "+name.value)
		}
	}
	return strings.Join(parts, ", ")
}

// failed says which step failed. Every error of the driver goes through it or
// through driverError before it leaves this package.
func failed(step string, err error) error { return fmt.Errorf("%s: %w", step, driverError{err}) }
