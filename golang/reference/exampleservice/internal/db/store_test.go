package db_test

import (
	"context"
	"database/sql"
	"errors"
	"testing"
	"time"
	"uuid"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/testutil"
)

// store is what both storages implement.
type store interface {
	core.Reader
	core.IdempotentWrites
}

func TestMemory(t *testing.T) {
	testStore(t, func(*testing.T) store { return db.NewMemory(testutil.NewClock().Now) })
}

func scope(key string) core.IdempotencyScope {
	return core.IdempotencyScope{TenantID: "tenant-1", Subject: "user-1", Operation: "widgets.create", Key: key}
}

func widget(tenant, name string, createdAt time.Time) core.Widget {
	return core.Widget{ID: uuid.NewV7().String(), TenantID: tenant, Name: name, CreatedAt: createdAt}
}

// insert returns a change that creates w and answers with its name.
func insert(w core.Widget) core.Change {
	return func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
		return core.StoredResponse{Status: 201, Body: []byte(w.Name)}, tx.Create(ctx, w)
	}
}

func mustInsert(t *testing.T, s store, w core.Widget) {
	t.Helper()
	if _, _, err := s.Execute(t.Context(), scope(w.ID), []byte("hash"), insert(w)); err != nil {
		t.Fatal(err)
	}
}

// testStore is the behavior that every storage must have.
func testStore(t *testing.T, open func(*testing.T) store) {
	t.Helper()
	base := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)

	t.Run("get filters by tenant", func(t *testing.T) {
		s := open(t)
		w := widget("tenant-1", "a", base)
		mustInsert(t, s, w)
		if got, err := s.Get(t.Context(), "tenant-1", w.ID); err != nil || got != w {
			t.Errorf("Get() = %+v, %v, want %+v", got, err, w)
		}
		if _, err := s.Get(t.Context(), "tenant-2", w.ID); !errors.Is(err, core.ErrNotFound) {
			t.Errorf("another tenant: error = %v", err)
		}
	})

	t.Run("list pages without gaps", func(t *testing.T) {
		s := open(t)
		want := map[string]bool{}
		for i, name := range []string{"a", "b", "c", "d", "e"} {
			// Three widgets share a time, so the ID must break the tie.
			w := widget("tenant-1", name, base.Add(time.Duration(i/3)*time.Second))
			want[w.ID] = true
			mustInsert(t, s, w)
		}
		mustInsert(t, s, widget("tenant-2", "a", base))
		var after *core.Cursor
		for range 3 {
			page, err := s.List(t.Context(), "tenant-1", after, 2)
			if err != nil {
				t.Fatal(err)
			}
			for _, w := range page {
				if !want[w.ID] {
					t.Fatalf("widget %s is a duplicate or belongs to another tenant", w.Name)
				}
				delete(want, w.ID)
				after = &core.Cursor{CreatedAt: w.CreatedAt, ID: w.ID}
			}
		}
		if len(want) != 0 {
			t.Errorf("the pages missed %d widgets", len(want))
		}
	})

	t.Run("a name is unique in a tenant", func(t *testing.T) {
		s := open(t)
		mustInsert(t, s, widget("tenant-1", "a", base))
		mustInsert(t, s, widget("tenant-2", "a", base))
		if _, _, err := s.Execute(t.Context(), scope("k"), nil, insert(widget("tenant-1", "a", base))); !errors.Is(err, core.ErrNameTaken) {
			t.Errorf("error = %v, want ErrNameTaken", err)
		}
	})

	t.Run("a replay does not run the change", func(t *testing.T) {
		s := open(t)
		w := widget("tenant-1", "a", base)
		if _, replayed, err := s.Execute(t.Context(), scope("k"), []byte("hash"), insert(w)); replayed || err != nil {
			t.Fatalf("first: replayed %v, %v", replayed, err)
		}
		forbidden := func(context.Context, core.Writer) (core.StoredResponse, error) {
			t.Error("the change ran")
			return core.StoredResponse{}, nil
		}
		got, replayed, err := s.Execute(t.Context(), scope("k"), []byte("hash"), forbidden)
		if err != nil || !replayed || got.Status != 201 || string(got.Body) != "a" {
			t.Errorf("replay = %+v, %v, %v", got, replayed, err)
		}
		if _, _, err := s.Execute(t.Context(), scope("k"), []byte("other"), forbidden); !errors.Is(err, core.ErrIdempotencyKeyReused) {
			t.Errorf("another body: error = %v", err)
		}
	})

	t.Run("a failed change leaves nothing", func(t *testing.T) {
		s := open(t)
		w := widget("tenant-1", "a", base)
		boom := errors.New("boom")
		_, _, err := s.Execute(t.Context(), scope("k"), []byte("hash"), func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
			return core.StoredResponse{}, errors.Join(tx.Create(ctx, w), boom)
		})
		if !errors.Is(err, boom) {
			t.Fatal(err)
		}
		if _, err := s.Get(t.Context(), "tenant-1", w.ID); !errors.Is(err, core.ErrNotFound) {
			t.Errorf("the write survived: %v", err)
		}
		if _, replayed, err := s.Execute(t.Context(), scope("k"), []byte("hash"), insert(w)); replayed || err != nil {
			t.Errorf("retry: replayed %v, %v", replayed, err)
		}
	})

	t.Run("a cancelled change leaves nothing", func(t *testing.T) {
		s := open(t)
		w := widget("tenant-1", "a", base)
		ctx, cancel := context.WithCancel(t.Context())
		_, _, err := s.Execute(ctx, scope("k"), []byte("hash"), func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
			resp, err := insert(w)(ctx, tx)
			cancel()
			return resp, err
		})
		if !errors.Is(err, context.Canceled) {
			t.Fatalf("error = %v, want context.Canceled", err)
		}
		if _, replayed, err := s.Execute(t.Context(), scope("k"), []byte("hash"), insert(w)); replayed || err != nil {
			t.Errorf("retry: replayed %v, %v", replayed, err)
		}
	})

	t.Run("a concurrent duplicate is in progress", func(t *testing.T) {
		s := open(t)
		w := widget("tenant-1", "a", base)
		var duplicate error
		_, _, err := s.Execute(t.Context(), scope("k"), []byte("hash"), func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
			_, _, duplicate = s.Execute(t.Context(), scope("k"), []byte("hash"), insert(w))
			return insert(w)(ctx, tx)
		})
		if err != nil || !errors.Is(duplicate, core.ErrIdempotencyInProgress) {
			t.Errorf("first: %v, duplicate: %v", err, duplicate)
		}
	})
}

func TestPostgresReportsAnUnreachableServer(t *testing.T) {
	pool, err := sql.Open("pgx", "postgres://user@127.0.0.1:1/none?connect_timeout=1")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = pool.Close() })
	s := db.NewPostgres(pool)
	if _, err := s.Get(t.Context(), "tenant-1", uuid.NewV7().String()); !errors.Is(err, core.ErrUnavailable) {
		t.Errorf("Get() error = %v, want ErrUnavailable", err)
	}
	if err := s.Ping(t.Context()); !errors.Is(err, core.ErrUnavailable) {
		t.Errorf("Ping() error = %v, want ErrUnavailable", err)
	}
}
