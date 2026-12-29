package core_test

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/testutil"
)

const id = "0197a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"

// fakeStore records the calls. The storage tests cover the real stores.
type fakeStore struct {
	created []core.Widget
	limit   int
	tenant  string
	rows    []core.Widget
}

func (f *fakeStore) Create(_ context.Context, w core.Widget) error {
	f.created = append(f.created, w)
	return nil
}

func (f *fakeStore) Get(_ context.Context, tenantID, _ string) (core.Widget, error) {
	f.tenant = tenantID
	return core.Widget{ID: id}, nil
}

func (f *fakeStore) List(_ context.Context, tenantID string, _ *core.Cursor, limit int) ([]core.Widget, error) {
	f.tenant, f.limit = tenantID, limit
	return f.rows[:min(limit, len(f.rows))], nil
}

func newService() (*core.Service, *fakeStore) {
	store := &fakeStore{}
	return core.NewService(store, testutil.NewClock().Now, func() string { return id }), store
}

func as(ctx context.Context, roles ...core.Role) context.Context {
	return core.WithPrincipal(ctx, core.Principal{Subject: "user-1", TenantID: "tenant-1", Roles: roles})
}

func TestCreateWidget(t *testing.T) {
	service, store := newService()
	got, err := service.CreateWidget(as(t.Context(), core.RoleWriter), store, "name")
	if err != nil {
		t.Fatal(err)
	}
	if got.ID != id || got.TenantID != "tenant-1" || len(store.created) != 1 || store.created[0] != got {
		t.Errorf("created %+v, stored %+v", got, store.created)
	}
}

func TestCreateWidgetValidatesTheName(t *testing.T) {
	service, store := newService()
	for name, code := range map[string]string{
		"":                            core.CodeRequired,
		strings.Repeat("n", 129):      core.CodeTooLong,
		"a\x00b":                      core.CodeInvalidFormat,
		strings.Repeat("\u00e9", 128): "",
	} {
		_, err := service.CreateWidget(as(t.Context(), core.RoleWriter), store, name)
		invalid, ok := errors.AsType[*core.ValidationError](err)
		if ok != (code != "") || (ok && invalid.Fields[0].Code != code) {
			t.Errorf("name of %d bytes: error = %v, want code %q", len(name), err, code)
		}
	}
}

// Each use case denies by default, without help from a transport.
func TestUseCasesCheckTheRole(t *testing.T) {
	service, store := newService()
	for name, tc := range map[string]struct {
		role core.Role
		call func(context.Context) error
	}{
		"create": {core.RoleWriter, func(ctx context.Context) error { _, err := service.CreateWidget(ctx, store, "n"); return err }},
		"get":    {core.RoleReader, func(ctx context.Context) error { _, err := service.GetWidget(ctx, id); return err }},
		"list":   {core.RoleReader, func(ctx context.Context) error { _, err := service.ListWidgets(ctx, nil, 0); return err }},
	} {
		t.Run(name, func(t *testing.T) {
			other := core.RoleReader
			if tc.role == other {
				other = core.RoleWriter
			}
			if err := tc.call(t.Context()); !errors.Is(err, core.ErrUnauthenticated) {
				t.Errorf("without a caller: %v", err)
			}
			if err := tc.call(as(t.Context(), other)); !errors.Is(err, core.ErrForbidden) {
				t.Errorf("with role %s: %v", other, err)
			}
			if err := tc.call(as(t.Context(), tc.role)); err != nil {
				t.Errorf("with role %s: %v", tc.role, err)
			}
		})
	}
	if store.tenant != "tenant-1" {
		t.Errorf("the store was asked for tenant %q", store.tenant)
	}
}

func TestListWidgetsLimitsThePage(t *testing.T) {
	service, store := newService()
	store.rows = make([]core.Widget, 200)
	for requested, want := range map[int]int{0: 20, 1: 1, 100: 100, 5000: 100} {
		page, err := service.ListWidgets(as(t.Context(), core.RoleReader), nil, requested)
		if err != nil {
			t.Fatal(err)
		}
		if len(page.Widgets) != want || store.limit != want+1 || page.Next == nil {
			t.Errorf("size %d: %d widgets with limit %d, want %d", requested, len(page.Widgets), store.limit, want)
		}
	}
}

func TestCursorRoundTrip(t *testing.T) {
	want := core.Cursor{CreatedAt: time.Date(2026, 1, 2, 3, 4, 5, 678000, time.UTC), ID: id}
	got, err := core.DecodeCursor(want.Encode())
	if err != nil || !got.CreatedAt.Equal(want.CreatedAt) || got.ID != want.ID {
		t.Errorf("DecodeCursor() = %+v, %v", got, err)
	}
	if first, err := core.DecodeCursor(""); first != nil || err != nil {
		t.Errorf("empty token = %+v, %v", first, err)
	}
}

func FuzzDecodeCursor(f *testing.F) {
	f.Add(core.Cursor{CreatedAt: time.Unix(1, 0), ID: id}.Encode())
	f.Add("!")
	f.Fuzz(func(t *testing.T, token string) {
		c, err := core.DecodeCursor(token)
		if err != nil {
			if _, ok := errors.AsType[*core.ValidationError](err); !ok {
				t.Fatalf("error type %T", err)
			}
			return
		}
		if c == nil {
			return
		}
		if again, err := core.DecodeCursor(c.Encode()); err != nil || *again != *c {
			t.Fatalf("%+v does not survive a round trip: %+v, %v", c, again, err)
		}
	})
}
