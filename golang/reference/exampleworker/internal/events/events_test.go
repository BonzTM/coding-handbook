package events_test

import (
	"bytes"
	"encoding/json/v2"
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/testutil"
)

func TestParseAcceptsTheFixture(t *testing.T) {
	fixture := testutil.Fixture(t, "event.json")
	extended := bytes.Replace(fixture, []byte("{"), []byte(`{"priority": "high",`), 1)
	for name, raw := range map[string][]byte{"as published": fixture, "with an unknown attribute": extended} {
		e, err := events.Parse(raw)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if e.TenantID != "tenant-1" || e.Subject != "0197a1b2-0000-7000-8000-000000000001" {
			t.Errorf("%s: %+v", name, e)
		}
		if span := trace.SpanContextFromContext(e.Context(t.Context())); span.TraceID().String() != "4bf92f3577b34da6a3ce929d0e0e4736" {
			t.Errorf("%s: trace %s", name, span.TraceID())
		}
	}
}

func TestParseRejects(t *testing.T) {
	fixture := string(testutil.Fixture(t, "event.json"))
	for name, raw := range map[string]string{
		"no JSON":         "hello",
		"other version":   strings.Replace(fixture, `"1.0"`, `"0.3"`, 1),
		"no tenant":       strings.Replace(fixture, `"tenantid"`, `"tenant"`, 1),
		"no id":           strings.Replace(fixture, `"id"`, `"identifier"`, 1),
		"id with a NUL":   strings.Replace(fixture, `"id": "`, `"id": "\u0000`, 1),
		"long subject":    strings.Replace(fixture, `"subject": "`, `"subject": "`+strings.Repeat("s", 256), 1),
		"time is no time": strings.Replace(fixture, "2026-12-29T18:00:00Z", "yesterday", 1),
	} {
		if _, err := events.Parse([]byte(raw)); !errors.Is(err, events.ErrInvalid) {
			t.Errorf("%s: error = %v", name, err)
		}
	}
}

func TestDecode(t *testing.T) {
	for name, tc := range map[string]struct {
		kind, data string
		want       core.Change
		invalid    bool
	}{
		"created":         {"widgets.widget.created.v1", `{"name":"a","version":1,"colour":"red"}`, core.Change{Name: "a", Version: 1}, false},
		"deleted":         {"widgets.widget.deleted.v1", `{"version":2}`, core.Change{Version: 2, Deleted: true}, false},
		"unknown type":    {"widgets.widget.created.v2", `{"name":"a","version":1}`, core.Change{}, true},
		"wrong data":      {"widgets.widget.created.v1", `{"name":7,"version":1}`, core.Change{}, true},
		"without version": {"widgets.widget.created.v1", `{"name":"a"}`, core.Change{}, true},
	} {
		got, err := events.Event{Type: tc.kind, Data: []byte(tc.data)}.Decode()
		if got != tc.want || errors.Is(err, events.ErrInvalid) != tc.invalid {
			t.Errorf("%s: Decode() = %+v, %v", name, got, err)
		}
	}
}

// The schema files are the published contract, so they must name exactly the
// members that Encode writes.
func TestEncodedDataMatchesItsSchema(t *testing.T) {
	for _, fact := range []core.Fact{{WidgetID: "w", Version: 1, Name: "a"}, {WidgetID: "w", Version: 2, Removed: true}} {
		encoded, err := events.Encode(t.Context(), fact, testutil.NewClock().Now())
		if err != nil {
			t.Fatal(err)
		}
		raw, err := os.ReadFile(filepath.Join("..", "..", "api", "events", encoded.Type+".schema.json"))
		if err != nil {
			t.Fatal(err)
		}
		var schema struct {
			Properties map[string]any `json:"properties"`
		}
		var event struct {
			Data map[string]any `json:"data"`
		}
		if err := errors.Join(json.Unmarshal(raw, &schema), json.Unmarshal(encoded.Body, &event)); err != nil {
			t.Fatal(err)
		}
		if got, want := slices.Sorted(maps.Keys(event.Data)), slices.Sorted(maps.Keys(schema.Properties)); !slices.Equal(got, want) {
			t.Errorf("%s has the members %v, and its schema has %v", encoded.Type, got, want)
		}
	}
}

func TestEncodeMatchesTheFixture(t *testing.T) {
	ctx, span := sdktrace.NewTracerProvider().Tracer("test").Start(t.Context(), "work")
	defer span.End()
	got, err := events.Encode(ctx, core.Fact{TenantID: "t", WidgetID: "w", Name: "a"}, testutil.NewClock().Now())
	if err != nil {
		t.Fatal(err)
	}
	testutil.SameShape(t, got.Body, "event.json", "data")
	var e events.Event
	if err = json.Unmarshal(got.Body, &e); err != nil {
		t.Fatal(err)
	}
	if e.Type != "catalog.entry.added.v1" || e.Type != got.Type || e.ID != got.ID || !strings.Contains(e.TraceParent, span.SpanContext().TraceID().String()) {
		t.Errorf("event = %+v", e)
	}
	removed, err := events.Encode(t.Context(), core.Fact{Removed: true}, testutil.NewClock().Now())
	if err != nil || removed.Type != "catalog.entry.removed.v1" {
		t.Errorf("removed = %+v, %v", removed, err)
	}
}
