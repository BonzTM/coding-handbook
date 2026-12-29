//go:build integration

package db_test

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"math/rand/v2"
	"slices"
	"strconv"
	"sync"
	"testing"
	"time"

	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/db"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/testutil"
)

const statementTimeout = 5 * time.Second

// open returns a store of the application user and its pool.
func open(t *testing.T) (*db.Postgres, *sql.DB) {
	t.Helper()
	return openIn(t, newDatabase(t), statementTimeout)
}

func openIn(t *testing.T, d database, limit time.Duration) (*db.Postgres, *sql.DB) {
	t.Helper()
	if err := db.Migrate(t.Context(), openPool(t, d.owner)); err != nil {
		t.Fatal(err)
	}
	pool := openWith(t, d.app, limit)
	return db.NewPostgres(pool, "catalog", testutil.NewClock().Now), pool
}

func openPool(t *testing.T, cfg config.DatabaseConfig) *sql.DB {
	t.Helper()
	return openWith(t, cfg, statementTimeout)
}

func openWith(t *testing.T, cfg config.DatabaseConfig, limit time.Duration) *sql.DB {
	t.Helper()
	pool, err := db.Open(t.Context(), cfg, limit)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := pool.Close(); err != nil {
			t.Error(err)
		}
	})
	return pool
}

func count(t *testing.T, pool *sql.DB, table string) int {
	t.Helper()
	var n int
	if err := pool.QueryRowContext(t.Context(), "SELECT count(*) FROM "+table).Scan(&n); err != nil {
		t.Fatal(err)
	}
	return n
}

func apply(c core.Change) func(context.Context, core.Tx) error {
	return func(ctx context.Context, tx core.Tx) error { return core.Apply(ctx, tx, c) }
}

func change(name string, version int64) core.Change {
	return core.Change{TenantID: "t1", WidgetID: "w1", Name: name, Version: version}
}

func TestAFailedChangeKeepsTheEventForTheNextDelivery(t *testing.T) {
	store, pool := open(t)
	failure := errors.New("crash after the write")
	_, err := store.ProcessOnce(t.Context(), "/widgets", "1", func(ctx context.Context, tx core.Tx) error {
		if err := core.Apply(ctx, tx, change("a", 1)); err != nil {
			t.Fatal(err)
		}
		return failure
	})
	if !errors.Is(err, failure) {
		t.Fatalf("ProcessOnce() = %v", err)
	}
	for _, table := range []string{"inbox_events", "catalog_entries", "outbox_events"} {
		if n := count(t, pool, table); n != 0 {
			t.Errorf("%s has %d rows after the rollback", table, n)
		}
	}
	duplicate, err := store.ProcessOnce(t.Context(), "/widgets", "1", apply(change("a", 1)))
	if err != nil || duplicate || count(t, pool, "catalog_entries") != 1 || count(t, pool, "outbox_events") != 1 {
		t.Errorf("the next delivery: duplicate=%v, %v", duplicate, err)
	}
}

func TestConcurrentDeliveriesHaveOneEffect(t *testing.T) {
	store, pool := open(t)
	var mu sync.Mutex
	var duplicates int
	var group sync.WaitGroup
	for range 6 {
		group.Go(func() {
			duplicate, err := store.ProcessOnce(t.Context(), "/widgets", "1", apply(change("a", 1)))
			if err != nil {
				t.Error(err)
			}
			mu.Lock()
			defer mu.Unlock()
			if duplicate {
				duplicates++
			}
		})
	}
	group.Wait()
	if duplicates != 5 || count(t, pool, "outbox_events") != 1 {
		t.Errorf("%d duplicates and %d announcements, want 5 and 1", duplicates, count(t, pool, "outbox_events"))
	}
	if duplicate, err := store.ProcessOnce(t.Context(), "/other", "1", apply(change("b", 2))); err != nil || duplicate {
		t.Errorf("the same ID from another source: duplicate=%v, %v", duplicate, err)
	}
}

// Two consumers with one database each process the event once.
func TestTwoConsumersShareADatabase(t *testing.T) {
	first, pool := open(t)
	second := db.NewPostgres(pool, "search", testutil.NewClock().Now)
	applied := 0
	for name, store := range map[string]*db.Postgres{"catalog": first, "search": second} {
		attempt, processed, err := store.Count(t.Context(), "/widgets", "1")
		if err != nil || attempt != 1 || processed {
			t.Errorf("%s: Count() = %d, %v, %v", name, attempt, processed, err)
		}
		for range 2 {
			if _, err := store.ProcessOnce(t.Context(), "/widgets", "1", func(context.Context, core.Tx) error {
				applied++
				return nil
			}); err != nil {
				t.Fatal(err)
			}
		}
	}
	if applied != 2 {
		t.Errorf("the event was applied %d times, want once for each consumer", applied)
	}
}

// Eight workers get the versions of one widget in a random order. The highest
// version wins, and the announcements have the order of the versions.
func TestTheNewestVersionWins(t *testing.T) {
	store, pool := open(t)
	const last = 30
	changes := make(chan core.Change, last)
	for _, i := range rand.Perm(last) {
		c := change("name", int64(i+1))
		c.Deleted = c.Version == last
		changes <- c
	}
	close(changes)
	var group sync.WaitGroup
	for range 8 {
		group.Go(func() {
			for c := range changes {
				if _, err := store.ProcessOnce(t.Context(), "/widgets", strconv.FormatInt(c.Version, 10), apply(c)); err != nil {
					t.Error(err)
				}
			}
		})
	}
	group.Wait()
	var version int64
	var deleted bool
	if err := pool.QueryRowContext(t.Context(), "SELECT version, deleted FROM catalog_entries").Scan(&version, &deleted); err != nil {
		t.Fatal(err)
	}
	if version != last || !deleted {
		t.Errorf("version %d, deleted %v, want %d and true", version, deleted, last)
	}
	var disordered int
	if err := pool.QueryRowContext(t.Context(), `SELECT count(*) FROM (
		SELECT v <= lag(v) OVER (ORDER BY position) AS wrong
		FROM (SELECT position, (convert_from(body, 'UTF8')::json->'data'->>'version')::int AS v FROM outbox_events) AS o
	) AS w WHERE wrong`).Scan(&disordered); err != nil || disordered != 0 {
		t.Errorf("%d announcements are out of order, %v", disordered, err)
	}
}

func TestAttempts(t *testing.T) {
	store, _ := open(t)
	expect := func(step string, want int, wantProcessed bool) {
		t.Helper()
		got, processed, err := store.Count(t.Context(), "/widgets", "1")
		if err != nil || got != want || processed != wantProcessed {
			t.Errorf("%s: Count() = %d, %v, %v, want %d, %v", step, got, processed, err, want, wantProcessed)
		}
	}
	expect("first", 1, false)
	expect("second", 2, false)
	if err := store.TakeBack(t.Context(), "/widgets", "1"); err != nil {
		t.Fatal(err)
	}
	expect("after an outage", 2, false)
	// PostgreSQL refuses a NUL in a text, and it answers. This is not an outage.
	if _, err := store.ProcessOnce(t.Context(), "/widgets", "1", apply(change("a\x00b", 1))); err == nil {
		t.Fatal("the database accepted a NUL")
	}
	if err := store.Ping(t.Context()); err != nil {
		t.Fatal(err)
	}
	expect("after a refused change", 3, false)
	// An empty message without a body must fit into the table too.
	letter := messaging.DeadLetter{Source: "/widgets", ID: "1", Topic: "topic", Class: messaging.ClassExhausted, Reason: "bad \x00 \xff", Attempts: 5}
	if err := store.Store(t.Context(), letter); err != nil {
		t.Fatalf("Store() with a broken reason: %v", err)
	}
	expect("after a redrive", 1, false)
	if _, err := store.ProcessOnce(t.Context(), "/widgets", "1", apply(change("ab", 1))); err != nil {
		t.Fatal(err)
	}
	expect("after the success", 2, true)
}

func fillOutbox(t *testing.T, pool *sql.DB, ids ...string) {
	t.Helper()
	for _, id := range ids {
		if _, err := pool.ExecContext(t.Context(), "INSERT INTO outbox_events (id, topic, body) VALUES ($1, 'topic', '{}')", id); err != nil {
			t.Fatal(err)
		}
	}
}

func TestDrainKeepsWhatWasNotPublished(t *testing.T) {
	store, pool := open(t)
	fillOutbox(t, pool, "1", "2", "3")
	down := errors.New("broker down")
	var sent []string
	publish := func(failAt string) func(context.Context, messaging.Message) error {
		return func(_ context.Context, m messaging.Message) error {
			if m.ID == failAt {
				return down
			}
			sent = append(sent, m.ID)
			return nil
		}
	}
	if n, err := store.Drain(t.Context(), 10, publish("2")); n.Sent != 1 || !errors.Is(err, down) {
		t.Errorf("Drain() = %+v, %v", n, err)
	}
	if n, err := store.Drain(t.Context(), 10, publish("")); n.Sent != 2 || err != nil {
		t.Errorf("Drain() = %+v, %v", n, err)
	}
	if !slices.Equal(sent, []string{"1", "2", "3"}) || count(t, pool, "outbox_events") != 0 {
		t.Errorf("sent %v, %d left", sent, count(t, pool, "outbox_events"))
	}
}

func TestARefusedEventMovesToTheDeadLetters(t *testing.T) {
	store, pool := open(t)
	fillOutbox(t, pool, "1", "bad", "3")
	var sent []string
	publish := func(_ context.Context, m messaging.Message) error {
		if m.ID == "bad" {
			return fmt.Errorf("%w: too large", messaging.ErrRefused)
		}
		sent = append(sent, m.ID)
		return nil
	}
	for i := 1; i < messaging.MaxRefusals; i++ {
		if _, err := store.Drain(t.Context(), 10, publish); !errors.Is(err, messaging.ErrRefused) || count(t, pool, "outbox_events") != 2 {
			t.Fatalf("refusal %d: %v, and the later event did not wait", i, err)
		}
	}
	last, err := store.Drain(t.Context(), 10, publish)
	if err != nil || last.Sent != 1 || len(last.DeadLettered) != 1 {
		t.Errorf("last refusal: %+v, %v", last, err)
	}
	if !slices.Equal(sent, []string{"1", "3"}) || count(t, pool, "outbox_events") != 0 || count(t, pool, "dead_letters") != 1 {
		t.Errorf("sent %v, %d dead letters", sent, count(t, pool, "dead_letters"))
	}
}

// The log names each dead letter, so a move that was undone must not be in the result.
func TestAFailedCommitReportsNoDeadLetter(t *testing.T) {
	store, pool := open(t)
	fillOutbox(t, pool, "bad", "2")
	if _, err := pool.ExecContext(t.Context(), "UPDATE outbox_events SET refusals = $1 WHERE id = 'bad'", messaging.MaxRefusals-1); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(t.Context())
	defer cancel()
	done, err := store.Drain(ctx, 10, func(ctx context.Context, m messaging.Message) error {
		if m.ID == "bad" {
			return messaging.ErrRefused
		}
		cancel()
		return ctx.Err()
	})
	if err == nil || len(done.DeadLettered) != 0 || count(t, pool, "outbox_events") != 2 || count(t, pool, "dead_letters") != 0 {
		t.Errorf("Drain() = %+v, %v with %d dead letters", done, err, count(t, pool, "dead_letters"))
	}
}

// The broker needs longer for each answer than the pool lets a transaction wait.
// The deletions and the refusals must still be committed.
func TestASlowBrokerDoesNotUndoTheRelay(t *testing.T) {
	store, pool := openIn(t, newDatabase(t), 300*time.Millisecond)
	fillOutbox(t, pool, "slow", "bad")
	publish := func(_ context.Context, m messaging.Message) error {
		time.Sleep(600 * time.Millisecond)
		if m.ID == "bad" {
			return fmt.Errorf("%w: no answer in time", messaging.ErrRefused)
		}
		return nil
	}
	for i := 1; i < messaging.MaxRefusals; i++ {
		if _, err := store.Drain(t.Context(), 10, publish); !errors.Is(err, messaging.ErrRefused) {
			t.Fatalf("run %d: Drain() error = %v", i, err)
		}
		if n := count(t, pool, "outbox_events"); n != 1 {
			t.Fatalf("run %d: %d events are left, want only the refused one", i, n)
		}
	}
	if done, err := store.Drain(t.Context(), 10, publish); err != nil || len(done.DeadLettered) != 1 {
		t.Errorf("last run: %+v, %v", done, err)
	}
	if n, err := store.Redrive(t.Context(), 1, func(context.Context, messaging.Message) error {
		time.Sleep(600 * time.Millisecond)
		return nil
	}); n != 1 || err != nil {
		t.Errorf("Redrive() = %d, %v", n, err)
	}
}

func TestOnlyOneRelayRuns(t *testing.T) {
	store, pool := open(t)
	fillOutbox(t, pool, "1")
	n, err := store.Drain(t.Context(), 10, func(ctx context.Context, _ messaging.Message) error {
		other, err := store.Drain(ctx, 10, func(context.Context, messaging.Message) error {
			t.Error("a second relay published")
			return nil
		})
		if other.Sent != 0 {
			t.Errorf("the second relay sent %d", other.Sent)
		}
		return err
	})
	if n.Sent != 1 || err != nil {
		t.Errorf("Drain() = %+v, %v", n, err)
	}
}

// A transaction can take a position first and commit last.
func TestDrainDoesNotDeleteALateCommit(t *testing.T) {
	store, pool := open(t)
	late, err := pool.BeginTx(t.Context(), nil)
	if err != nil {
		t.Fatal(err)
	}
	if _, err = late.ExecContext(t.Context(), "INSERT INTO outbox_events (id, topic, body) VALUES ('late', 'topic', '{}')"); err != nil {
		t.Fatal(err)
	}
	fillOutbox(t, pool, "early")
	n, err := store.Drain(t.Context(), 10, func(context.Context, messaging.Message) error { return late.Commit() })
	if n.Sent != 1 || err != nil || count(t, pool, "outbox_events") != 1 {
		t.Errorf("Drain() = %+v, %v, and %d events are left, want the late one", n, err, count(t, pool, "outbox_events"))
	}
}

func TestRedrive(t *testing.T) {
	store, pool := open(t)
	for _, body := range []string{"a", "b"} {
		letter := messaging.DeadLetter{Topic: "topic", Body: []byte(body), Class: messaging.ClassExhausted, Reason: "down", Attempts: 5}
		if err := store.Store(t.Context(), letter); err != nil {
			t.Fatal(err)
		}
	}
	down := errors.New("broker down")
	if n, err := store.Redrive(t.Context(), 10, func(context.Context, messaging.Message) error { return down }); n != 0 || !errors.Is(err, down) {
		t.Errorf("Redrive() without a broker = %d, %v", n, err)
	}
	var sent []string
	n, err := store.Redrive(t.Context(), 10, func(_ context.Context, m messaging.Message) error {
		sent = append(sent, string(m.Body))
		return nil
	})
	if n != 2 || err != nil || !slices.Equal(sent, []string{"a", "b"}) || count(t, pool, "dead_letters") != 0 {
		t.Errorf("Redrive() = %d, %v, sent %v", n, err, sent)
	}
}

func TestPurgeKeepsRecentEvents(t *testing.T) {
	store, pool := open(t)
	now := testutil.NewClock().Now()
	for id, at := range map[string]time.Time{"old": now.Add(-31 * 24 * time.Hour), "recent": now.Add(-29 * 24 * time.Hour)} {
		if _, err := pool.ExecContext(t.Context(), "INSERT INTO inbox_events (consumer, source, id, attempts, seen_at) VALUES ('catalog', '/w', $1, 1, $2)", id, at); err != nil {
			t.Fatal(err)
		}
	}
	if err := store.PurgeInbox(t.Context()); err != nil {
		t.Fatal(err)
	}
	var left string
	if err := pool.QueryRowContext(t.Context(), "SELECT id FROM inbox_events").Scan(&left); err != nil || left != "recent" {
		t.Errorf("left = %q, %v", left, err)
	}
}

// A Down that never ran does not work when someone needs it.
func TestMigrationsGoDownAndUpAgain(t *testing.T) {
	d := newDatabase(t)
	openIn(t, d, statementTimeout)
	provider, err := db.NewProvider(openPool(t, d.owner))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := provider.DownTo(t.Context(), 0); err != nil {
		t.Fatalf("down: %v", err)
	}
	if _, err := provider.Up(t.Context()); err != nil {
		t.Fatalf("up again: %v", err)
	}
}
