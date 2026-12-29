package db

import (
	"context"
	"crypto/sha256"
	"database/sql"
	"database/sql/driver"
	"encoding/binary"
	"errors"
	"fmt"
	"net"
	"strings"

	"github.com/jackc/pgx/v5/pgconn"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db/sqlcgen"
)

// purgeBatch limits one purge statement, so it does not hold many row locks.
const purgeBatch = 1000

// Postgres stores widgets and the responses of idempotent writes.
type Postgres struct{ pool *sql.DB }

var (
	_ core.Reader           = (*Postgres)(nil)
	_ core.IdempotentWrites = (*Postgres)(nil)
)

// NewPostgres returns a store on a pool from Open.
func NewPostgres(pool *sql.DB) *Postgres { return &Postgres{pool: pool} }

// Ping reports whether the database answers.
func (p *Postgres) Ping(ctx context.Context) error { return mapError(p.pool.PingContext(ctx)) }

// Get implements core.Reader.
func (p *Postgres) Get(ctx context.Context, tenantID, id string) (core.Widget, error) {
	row, err := sqlcgen.New(p.pool).GetWidget(ctx, sqlcgen.GetWidgetParams{TenantID: tenantID, ID: id})
	if err != nil {
		return core.Widget{}, mapError(err)
	}
	return toWidget(row), nil
}

// List implements core.Reader.
func (p *Postgres) List(ctx context.Context, tenantID string, after *core.Cursor, limit int) ([]core.Widget, error) {
	queries := sqlcgen.New(p.pool)
	var rows []sqlcgen.Widget
	var err error
	if after == nil {
		rows, err = queries.ListFirstWidgets(ctx, sqlcgen.ListFirstWidgetsParams{
			TenantID: tenantID,
			Limit:    int32(limit), //nolint:gosec // core limits the page size to 101
		})
	} else {
		rows, err = queries.ListWidgetsAfter(ctx, sqlcgen.ListWidgetsAfterParams{
			TenantID:       tenantID,
			AfterCreatedAt: after.CreatedAt,
			AfterID:        after.ID,
			Limit:          int32(limit), //nolint:gosec // core limits the page size to 101
		})
	}
	if err != nil {
		return nil, mapError(err)
	}
	widgets := make([]core.Widget, len(rows))
	for i, row := range rows {
		widgets[i] = toWidget(row)
	}
	return widgets, nil
}

// Execute implements core.IdempotentWrites with one transaction: lock the
// scope, look for a stored response, apply the change, store the response.
func (p *Postgres) Execute(ctx context.Context, scope core.IdempotencyScope, requestHash []byte, change core.Change) (core.StoredResponse, bool, error) {
	none := core.StoredResponse{}
	tx, err := p.pool.BeginTx(ctx, nil)
	if err != nil {
		return none, false, mapError(err)
	}
	defer func() { _ = tx.Rollback() }() //nolint:errcheck // after a commit this does nothing; a failed rollback closes the connection

	queries := sqlcgen.New(tx)
	// An INSERT of a duplicate key would wait for the first transaction. The
	// try-lock returns at once, so the client gets "in progress".
	locked, err := queries.TryLockIdempotencyScope(ctx, lockID(scope))
	if err != nil {
		return none, false, mapError(err)
	}
	if !locked {
		return none, false, core.ErrIdempotencyInProgress
	}
	stored, found, err := findResponse(ctx, queries, scope, requestHash)
	if err != nil || found {
		return stored, found, err
	}

	resp, err := change(ctx, writer{queries})
	if err != nil {
		return none, false, err
	}
	if err := storeResponse(ctx, queries, scope, requestHash, resp); err != nil {
		return none, false, err
	}
	if err := tx.Commit(); err != nil {
		return none, false, mapError(err)
	}
	return resp, false, nil
}

func findResponse(ctx context.Context, queries *sqlcgen.Queries, scope core.IdempotencyScope, requestHash []byte) (core.StoredResponse, bool, error) {
	row, err := queries.GetIdempotencyRecord(ctx, sqlcgen.GetIdempotencyRecordParams{
		TenantID:       scope.TenantID,
		Subject:        scope.Subject,
		Operation:      scope.Operation,
		IdempotencyKey: scope.Key,
	})
	switch {
	case errors.Is(err, sql.ErrNoRows):
		return core.StoredResponse{}, false, nil
	case err != nil:
		return core.StoredResponse{}, false, mapError(err)
	case string(row.RequestHash) != string(requestHash):
		return core.StoredResponse{}, false, core.ErrIdempotencyKeyReused
	default:
		return core.StoredResponse{Status: int(row.ResponseStatus), Body: row.ResponseBody}, true, nil
	}
}

func storeResponse(ctx context.Context, queries *sqlcgen.Queries, scope core.IdempotencyScope, requestHash []byte, resp core.StoredResponse) error {
	return mapError(queries.PutIdempotencyRecord(ctx, sqlcgen.PutIdempotencyRecordParams{
		TenantID:         scope.TenantID,
		Subject:          scope.Subject,
		Operation:        scope.Operation,
		IdempotencyKey:   scope.Key,
		RequestHash:      requestHash,
		ResponseStatus:   int32(resp.Status), //nolint:gosec // an HTTP status fits
		ResponseBody:     resp.Body,
		RetentionSeconds: int32(core.IdempotencyRetention.Seconds()),
	}))
}

// lockID hashes the scope to the 64-bit key of an advisory lock. Each part has
// a length prefix, so ("a", "bc") and ("ab", "c") differ. A collision causes at
// most one needless "in progress".
func lockID(scope core.IdempotencyScope) int64 {
	h := sha256.New()
	for _, part := range []string{scope.TenantID, scope.Subject, scope.Operation, scope.Key} {
		_ = binary.Write(h, binary.BigEndian, uint64(len(part))) //nolint:errcheck // a hash never returns an error
		h.Write([]byte(part))
	}
	return int64(binary.BigEndian.Uint64(h.Sum(nil))) //nolint:gosec // every bit pattern is a valid lock ID
}

// PurgeExpired deletes expired responses in batches.
func (p *Postgres) PurgeExpired(ctx context.Context) error {
	for {
		deleted, err := sqlcgen.New(p.pool).PurgeIdempotencyRecords(ctx, purgeBatch)
		if err != nil {
			return mapError(err)
		}
		if deleted < purgeBatch {
			return nil
		}
	}
}

// writer implements core.Writer inside the transaction of Execute.
type writer struct{ queries *sqlcgen.Queries }

func (w writer) Create(ctx context.Context, widget core.Widget) error {
	return mapError(w.queries.CreateWidget(ctx, sqlcgen.CreateWidgetParams{
		ID:        widget.ID,
		TenantID:  widget.TenantID,
		Name:      widget.Name,
		CreatedAt: widget.CreatedAt,
	}))
}

func toWidget(row sqlcgen.Widget) core.Widget {
	return core.Widget{ID: row.ID, TenantID: row.TenantID, Name: row.Name, CreatedAt: row.CreatedAt.UTC()}
}

// mapError adds the domain meaning to a driver error and keeps the cause. It
// matches on types and SQLSTATE codes, never on text.
func mapError(err error) error {
	if err == nil {
		return nil
	}
	if errors.Is(err, sql.ErrNoRows) {
		return core.ErrNotFound
	}
	if pg, ok := errors.AsType[*pgconn.PgError](err); ok {
		switch {
		case pg.ConstraintName == "widgets_tenant_name_key":
			return core.ErrNameTaken
		case pg.Code == "57014": // query_canceled, by statement_timeout or by us
			return fmt.Errorf("%w: %w", context.DeadlineExceeded, driverError{err})
		case unavailable(pg.Code):
			return fmt.Errorf("%w: %w", core.ErrUnavailable, driverError{err})
		}
		return driverError{err}
	}
	if lostConnection(err) {
		return fmt.Errorf("%w: %w", core.ErrUnavailable, driverError{err})
	}
	return driverError{err}
}

// unavailable reports SQLSTATE classes 08 (connection), 53 (resources) and the
// 57P codes that a server sends while it starts or stops.
func unavailable(code string) bool {
	return strings.HasPrefix(code, "08") || strings.HasPrefix(code, "53") || strings.HasPrefix(code, "57P")
}

func lostConnection(err error) bool {
	_, connect := errors.AsType[*pgconn.ConnectError](err)
	netErr, network := errors.AsType[net.Error](err)
	return connect || errors.Is(err, driver.ErrBadConn) || (network && !netErr.Timeout())
}
