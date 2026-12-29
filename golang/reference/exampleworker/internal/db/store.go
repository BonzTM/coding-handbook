package db

import (
	"context"
	"database/sql"
	"errors"
	"strings"
	"time"
	"uuid"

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
	// publishIdleLimit is longer than the longest publish inside a transaction.
	publishIdleLimit = messaging.MaxPublishTime + 9*time.Second
	purgeBatch       = 1000
)

// Postgres holds the catalog, the inbox, the outbox and the dead letters.
type Postgres struct {
	pool     *sql.DB
	consumer string
	now      func() time.Time
}

var (
	_ messaging.Inbox       = (*Postgres)(nil)
	_ messaging.Outbox      = (*Postgres)(nil)
	_ messaging.DeadLetters = (*Postgres)(nil)
	_ messaging.Redriver    = (*Postgres)(nil)
)

// NewPostgres returns a store on a pool from Open. consumer is the name of the
// broker subscription. Consumers with different names can share one database,
// and each of them processes every event.
func NewPostgres(pool *sql.DB, consumer string, now func() time.Time) *Postgres {
	return &Postgres{pool: pool, consumer: consumer, now: now}
}

// inTx commits when work returns nil, and rolls back on an error or a panic.
func (p *Postgres) inTx(ctx context.Context, work func(*sqlcgen.Queries) error) error {
	tx, err := p.pool.BeginTx(ctx, nil)
	if err != nil {
		return failed("begin", err)
	}
	defer func() { _ = tx.Rollback() }() //nolint:errcheck // after a commit this does nothing; a failed rollback closes the connection
	if err := work(sqlcgen.New(tx)); err != nil {
		return err
	}
	if err := tx.Commit(); err != nil {
		return failed("commit", err)
	}
	return nil
}

// Count implements messaging.Inbox.
func (p *Postgres) Count(ctx context.Context, source, id string) (int, bool, error) {
	row, err := sqlcgen.New(p.pool).CountAttempt(ctx, sqlcgen.CountAttemptParams{Consumer: p.consumer, Source: source, ID: id})
	if err != nil {
		return 0, false, failed("count the attempt", err)
	}
	return int(row.Attempts), row.Processed, nil
}

// TakeBack implements messaging.Inbox.
func (p *Postgres) TakeBack(ctx context.Context, source, id string) error {
	if err := sqlcgen.New(p.pool).TakeBackAttempt(ctx, sqlcgen.TakeBackAttemptParams{Consumer: p.consumer, Source: source, ID: id}); err != nil {
		return failed("take the attempt back", err)
	}
	return nil
}

// ProcessOnce implements messaging.Inbox.
func (p *Postgres) ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (bool, error) {
	duplicate := false
	err := p.inTx(ctx, func(q *sqlcgen.Queries) error {
		marked, err := q.MarkProcessed(ctx, sqlcgen.MarkProcessedParams{Consumer: p.consumer, Source: source, ID: id})
		if err != nil {
			return failed("mark the event", err)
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
		return false, failed("write the entry", err)
	}
	return changed == 1, nil
}

func (t transaction) Announce(ctx context.Context, f core.Fact) error {
	event, err := events.Encode(ctx, f, t.now())
	if err != nil {
		return err
	}
	if err := t.queries.AddToOutbox(ctx, sqlcgen.AddToOutboxParams{ID: event.ID, Topic: event.Type, Body: event.Body}); err != nil {
		return failed("write the outbox", err)
	}
	return nil
}

// inPublishTx is inTx for a transaction that waits for the broker.
func (p *Postgres) inPublishTx(ctx context.Context, work func(*sqlcgen.Queries) error) error {
	return p.inTx(ctx, func(q *sqlcgen.Queries) error {
		if err := q.LimitIdleTime(ctx, millis(publishIdleLimit)); err != nil {
			return failed("set the idle limit", err)
		}
		return work(q)
	})
}

// Drain implements messaging.Outbox. After a failed publish it commits what
// happened before, and then returns the failure.
func (p *Postgres) Drain(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (messaging.Drained, error) {
	var done messaging.Drained
	var publishErr error
	err := p.inPublishTx(ctx, func(q *sqlcgen.Queries) error {
		locked, err := q.TryLockRelay(ctx, relayLock)
		if err != nil {
			return failed("lock the relay", err)
		}
		if !locked {
			return nil
		}
		rows, err := q.NextInOutbox(ctx, int32(limit)) //nolint:gosec // the caller passes a small constant
		if err != nil {
			return failed("read the outbox", err)
		}
		for _, row := range rows {
			m := messaging.Message{ID: row.ID, Topic: row.Topic, Body: row.Body}
			failure := publish(ctx, m)
			if failure == nil {
				done.Sent++
			} else {
				moved, err := giveUpRefused(ctx, q, row, failure)
				if err != nil {
					return err
				}
				if !moved {
					publishErr = failure
					return nil // the row keeps its place, and the rows behind it wait
				}
				done.DeadLettered = append(done.DeadLettered, m)
			}
			// Delete exactly this row. A transaction with a lower position can
			// commit while the relay runs, so a range could delete an unsent event.
			if err := q.DeleteFromOutbox(ctx, row.Position); err != nil {
				return failed("delete an event from the outbox", err)
			}
		}
		return nil
	})
	if err != nil {
		return messaging.Drained{}, errors.Join(publishErr, err) // the rollback undid every move
	}
	return done, publishErr
}

// giveUpRefused counts a refusal and stores a dead letter after the last one. A
// failure without an answer of the broker does not count.
func giveUpRefused(ctx context.Context, q *sqlcgen.Queries, row sqlcgen.NextInOutboxRow, failure error) (moved bool, err error) {
	if !errors.Is(failure, messaging.ErrRefused) {
		return false, nil
	}
	refusals, err := q.CountRefusal(ctx, row.Position)
	if err != nil {
		return false, failed("count the refusal", err)
	}
	if refusals < messaging.MaxRefusals {
		return false, nil
	}
	err = q.AddDeadLetter(ctx, sqlcgen.AddDeadLetterParams{
		Topic: row.Topic, Body: row.Body, Class: messaging.ClassExhausted, Reason: text(failure.Error()), Attempts: refusals,
	})
	if err != nil {
		return false, failed("write the dead letter", err)
	}
	return true, nil
}

// Store implements messaging.DeadLetters. It also resets the attempts, so the
// message has all of them again after a redrive.
func (p *Postgres) Store(ctx context.Context, d messaging.DeadLetter) error {
	return p.inTx(ctx, func(q *sqlcgen.Queries) error {
		if err := q.ResetAttempts(ctx, sqlcgen.ResetAttemptsParams{Consumer: p.consumer, Source: d.Source, ID: d.ID}); err != nil {
			return failed("reset the attempts", err)
		}
		err := q.AddDeadLetter(ctx, sqlcgen.AddDeadLetterParams{
			Topic: d.Topic, Body: append([]byte{}, d.Body...), // an empty message is not NULL
			Class: d.Class, Reason: text(d.Reason),
			Attempts: int32(d.Attempts), //nolint:gosec // at most the attempt limit
		})
		if err != nil {
			return failed("write the dead letter", err)
		}
		return nil
	})
}

// text removes what a TEXT column refuses. An error can quote a broken message.
func text(s string) string {
	return strings.ReplaceAll(strings.ToValidUTF8(s, "?"), "\x00", "?")
}

// Redrive implements messaging.Redriver. Each dead letter has its own transaction, so
// a failure keeps the rest.
func (p *Postgres) Redrive(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (messaging.Redriven, error) {
	var done messaging.Redriven
	for after := int64(0); done.Sent < limit; {
		position, err := p.redriveAfter(ctx, after, publish)
		switch {
		case errors.Is(err, messaging.ErrRefused):
			done.Kept++
		case err != nil || position == 0:
			return done, err
		default:
			done.Sent++
		}
		after = position
	}
	return done, nil
}

// redriveAfter publishes the first dead letter behind a position. It returns the
// position of that one, or 0 when there is none.
func (p *Postgres) redriveAfter(ctx context.Context, after int64, publish func(context.Context, messaging.Message) error) (int64, error) {
	var position int64
	err := p.inPublishTx(ctx, func(q *sqlcgen.Queries) error {
		rows, err := q.NextDeadLetters(ctx, after)
		if err != nil {
			return failed("read the dead letters", err)
		}
		if len(rows) == 0 {
			return nil
		}
		position = rows[0].Position
		// A new ID: with the ID of the event, the broker drops this as a duplicate.
		m := messaging.Message{ID: uuid.NewV7().String(), Topic: rows[0].Topic, Body: rows[0].Body, DeadLetter: position}
		if err := publish(ctx, m); err != nil {
			return err
		}
		if err := q.DeleteDeadLetter(ctx, position); err != nil {
			return failed("delete the dead letter", err)
		}
		return nil
	})
	return position, err
}

// PurgeInbox deletes old inbox records in batches.
func (p *Postgres) PurgeInbox(ctx context.Context) error {
	for {
		deleted, err := sqlcgen.New(p.pool).PurgeInbox(ctx, sqlcgen.PurgeInboxParams{
			SeenAt: p.now().Add(-inboxRetention), Limit: purgeBatch,
		})
		if err != nil {
			return failed("purge the inbox", err)
		}
		if deleted < purgeBatch {
			return nil
		}
	}
}
