package db

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/db/sqlcgen"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/messaging"
)

const (
	// relayLock is the advisory lock of the relay. The number has no meaning, but
	// each use of advisory locks in a database needs its own.
	relayLock = 7_301_001
	// inboxRetention must be longer than the broker keeps a message.
	inboxRetention = 30 * 24 * time.Hour
	purgeBatch     = 1000
)

// Postgres holds the catalog, the inbox, the outbox and the dead letters.
type Postgres struct {
	pool *sql.DB
	now  func() time.Time
}

var (
	_ messaging.Inbox       = (*Postgres)(nil)
	_ messaging.Outbox      = (*Postgres)(nil)
	_ messaging.DeadLetters = (*Postgres)(nil)
)

// NewPostgres returns a store on a pool from Open.
func NewPostgres(pool *sql.DB, now func() time.Time) *Postgres {
	return &Postgres{pool: pool, now: now}
}

// Ping reports whether the database answers.
func (p *Postgres) Ping(ctx context.Context) error {
	if err := p.pool.PingContext(ctx); err != nil {
		return fmt.Errorf("ping the database: %w", err)
	}
	return nil
}

// inTx commits when work returns nil, and rolls back on an error or a panic.
func (p *Postgres) inTx(ctx context.Context, work func(*sqlcgen.Queries) error) error {
	tx, err := p.pool.BeginTx(ctx, nil)
	if err != nil {
		return fmt.Errorf("begin: %w", err)
	}
	defer func() { _ = tx.Rollback() }() //nolint:errcheck // after a commit this does nothing; a failed rollback closes the connection
	if err := work(sqlcgen.New(tx)); err != nil {
		return err
	}
	if err := tx.Commit(); err != nil {
		return fmt.Errorf("commit: %w", err)
	}
	return nil
}

// Count implements messaging.Inbox.
func (p *Postgres) Count(ctx context.Context, source, id string) (int, bool, error) {
	row, err := sqlcgen.New(p.pool).CountAttempt(ctx, sqlcgen.CountAttemptParams{Source: source, ID: id})
	if err != nil {
		return 0, false, fmt.Errorf("count the attempt: %w", err)
	}
	return int(row.Attempts), row.Processed, nil
}

// TakeBack implements messaging.Inbox.
func (p *Postgres) TakeBack(ctx context.Context, source, id string) error {
	if err := sqlcgen.New(p.pool).TakeBackAttempt(ctx, sqlcgen.TakeBackAttemptParams{Source: source, ID: id}); err != nil {
		return fmt.Errorf("take the attempt back: %w", err)
	}
	return nil
}

// ProcessOnce implements messaging.Inbox.
func (p *Postgres) ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (bool, error) {
	duplicate := false
	err := p.inTx(ctx, func(q *sqlcgen.Queries) error {
		marked, err := q.MarkProcessed(ctx, sqlcgen.MarkProcessedParams{Source: source, ID: id})
		if err != nil {
			return fmt.Errorf("mark the event: %w", err)
		}
		if marked == 0 {
			duplicate = true
			return nil
		}
		return apply(ctx, transaction{queries: q, now: p.now})
	})
	return duplicate, err
}

// transaction implements core.Tx.
type transaction struct {
	queries *sqlcgen.Queries
	now     func() time.Time
}

func (t transaction) PutEntry(ctx context.Context, c core.Change) (bool, error) {
	changed, err := t.queries.PutEntry(ctx, sqlcgen.PutEntryParams{
		TenantID: c.TenantID, WidgetID: c.WidgetID, Version: c.Version, Name: c.Name, Deleted: c.Deleted,
	})
	if err != nil {
		return false, fmt.Errorf("write the entry: %w", err)
	}
	return changed == 1, nil
}

func (t transaction) Announce(ctx context.Context, f core.Fact) error {
	event, err := events.Encode(ctx, f, t.now())
	if err != nil {
		return err
	}
	if err := t.queries.AddToOutbox(ctx, sqlcgen.AddToOutboxParams{ID: event.ID, Topic: event.Type, Body: event.Body}); err != nil {
		return fmt.Errorf("write the outbox: %w", err)
	}
	return nil
}

// Drain implements messaging.Outbox. After a failed publish it commits the
// deletion of the messages that were sent, and then returns the failure.
func (p *Postgres) Drain(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (int, error) {
	sent := 0
	var publishErr error
	err := p.inTx(ctx, func(q *sqlcgen.Queries) error {
		locked, err := q.TryLockRelay(ctx, relayLock)
		if err != nil || !locked {
			return err
		}
		rows, err := q.NextInOutbox(ctx, int32(limit)) //nolint:gosec // the caller passes a small constant
		if err != nil {
			return fmt.Errorf("read the outbox: %w", err)
		}
		for _, row := range rows {
			if publishErr = publish(ctx, messaging.Message{ID: row.ID, Topic: row.Topic, Body: row.Body}); publishErr != nil {
				return nil //nolint:nilerr // commit the deletions so far; Drain returns publishErr
			}
			// Delete exactly this row. A transaction with a lower position can
			// commit while the relay runs, so a range could delete an unsent event.
			if err := q.DeleteFromOutbox(ctx, row.Position); err != nil {
				return fmt.Errorf("delete a sent event: %w", err)
			}
			sent++
		}
		return nil
	})
	return sent, errors.Join(publishErr, err)
}

// Store implements messaging.DeadLetters. It also resets the attempts, so the
// message has all of them again after a redrive.
func (p *Postgres) Store(ctx context.Context, d messaging.DeadLetter) error {
	return p.inTx(ctx, func(q *sqlcgen.Queries) error {
		if err := q.ResetAttempts(ctx, sqlcgen.ResetAttemptsParams{Source: d.Source, ID: d.ID}); err != nil {
			return fmt.Errorf("reset the attempts: %w", err)
		}
		err := q.AddDeadLetter(ctx, sqlcgen.AddDeadLetterParams{
			Topic: d.Topic, Body: append([]byte{}, d.Body...), // an empty message is not NULL
			Class: d.Class, Reason: text(d.Reason),
			Attempts: int32(d.Attempts), //nolint:gosec // at most the attempt limit
		})
		if err != nil {
			return fmt.Errorf("write the dead letter: %w", err)
		}
		return nil
	})
}

// text removes what a TEXT column refuses. An error can quote a broken message.
func text(s string) string {
	return strings.ReplaceAll(strings.ToValidUTF8(s, "?"), "\x00", "?")
}

// Redrive publishes up to limit dead letters again and deletes them. Each one
// has its own transaction, so a failure keeps the rest.
func (p *Postgres) Redrive(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (int, error) {
	for sent := range limit {
		found := false
		err := p.inTx(ctx, func(q *sqlcgen.Queries) error {
			rows, err := q.NextDeadLetters(ctx, 1)
			if err != nil || len(rows) == 0 {
				return err
			}
			found = true
			// No message ID: the broker must not take this for a duplicate.
			if err := publish(ctx, messaging.Message{Topic: rows[0].Topic, Body: rows[0].Body}); err != nil {
				return err
			}
			return q.DeleteDeadLetter(ctx, rows[0].Position)
		})
		if err != nil || !found {
			return sent, err
		}
	}
	return limit, nil
}

// PurgeInbox deletes old inbox records in batches.
func (p *Postgres) PurgeInbox(ctx context.Context) error {
	for {
		deleted, err := sqlcgen.New(p.pool).PurgeInbox(ctx, sqlcgen.PurgeInboxParams{
			SeenAt: p.now().Add(-inboxRetention), Limit: purgeBatch,
		})
		if err != nil {
			return fmt.Errorf("purge the inbox: %w", err)
		}
		if deleted < purgeBatch {
			return nil
		}
	}
}
