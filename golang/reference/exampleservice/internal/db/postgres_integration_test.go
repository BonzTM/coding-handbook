//go:build integration

package db_test

import (
	"context"
	"database/sql"
	"errors"
	"testing"
	"time"

	"golang.org/x/sync/errgroup"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
)

const statementTimeout = 2 * time.Second

func runMigration(ctx context.Context, cfg config.DatabaseConfig) error {
	pool, err := db.OpenForMigration(ctx, cfg)
	if err != nil {
		return err
	}
	return errors.Join(db.Migrate(ctx, pool), pool.Close())
}

func migrate(t *testing.T, cfg config.DatabaseConfig) {
	t.Helper()
	if err := runMigration(t.Context(), cfg); err != nil {
		t.Fatal(err)
	}
}

func openPool(t *testing.T, cfg config.DatabaseConfig) *sql.DB {
	t.Helper()
	pool, err := db.Open(t.Context(), cfg, statementTimeout)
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

func TestPostgres(t *testing.T) {
	testStore(t, func(t *testing.T) store {
		t.Helper()
		d := newDatabase(t)
		migrate(t, d.owner)
		return db.NewPostgres(openPool(t, d.app))
	})
}

// Two instances of the service share only the database.
func TestPostgresReplaysAcrossInstances(t *testing.T) {
	d := newDatabase(t)
	migrate(t, d.owner)
	first, second := db.NewPostgres(openPool(t, d.app)), db.NewPostgres(openPool(t, d.app))
	w := widget("tenant-1", "a", time.Now().UTC().Truncate(time.Microsecond))

	_, _, err := first.Execute(t.Context(), scope("k"), []byte("hash"), func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
		if _, _, err := second.Execute(t.Context(), scope("k"), []byte("hash"), insert(w)); !errors.Is(err, core.ErrIdempotencyInProgress) {
			t.Errorf("while the first runs: %v", err)
		}
		return insert(w)(ctx, tx)
	})
	if err != nil {
		t.Fatal(err)
	}
	if got, replayed, err := second.Execute(t.Context(), scope("k"), []byte("hash"), insert(w)); err != nil || !replayed || string(got.Body) != "a" {
		t.Errorf("after the first: %+v, %v, %v", got, replayed, err)
	}
}

func TestPostgresStopsASlowStatement(t *testing.T) {
	pool := openPool(t, newDatabase(t).app)
	start := time.Now()
	_, err := pool.ExecContext(t.Context(), "SELECT pg_sleep(30)")
	if err == nil || time.Since(start) > 5*statementTimeout {
		t.Errorf("the statement ended after %s with %v", time.Since(start), err)
	}
}

func TestPostgresPurgesExpiredResponses(t *testing.T) {
	d := newDatabase(t)
	migrate(t, d.owner)
	pool := openPool(t, d.app)
	s := db.NewPostgres(pool)
	mustInsert(t, s, widget("tenant-1", "old", time.Now().UTC()))
	if _, err := pool.ExecContext(t.Context(), "UPDATE idempotency_keys SET expires_at = now() - interval '1 second'"); err != nil {
		t.Fatal(err)
	}
	mustInsert(t, s, widget("tenant-1", "new", time.Now().UTC()))
	if err := s.PurgeExpired(t.Context()); err != nil {
		t.Fatal(err)
	}
	var left int
	if err := pool.QueryRowContext(t.Context(), "SELECT count(*) FROM idempotency_keys").Scan(&left); err != nil || left != 1 {
		t.Errorf("%d records left, want the new one: %v", left, err)
	}
}

func TestMigrateIsSafeToRunTwiceAtTheSameTime(t *testing.T) {
	d := newDatabase(t)
	var g errgroup.Group
	for range 3 {
		g.Go(func() error { return runMigration(t.Context(), d.owner) })
	}
	if err := g.Wait(); err != nil {
		t.Fatal(err)
	}
}

// A Down that never ran does not work when someone needs it.
func TestMigrationsGoDownAndUpAgain(t *testing.T) {
	d := newDatabase(t)
	migrate(t, d.owner)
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
