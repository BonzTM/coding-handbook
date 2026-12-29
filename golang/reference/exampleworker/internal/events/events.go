// Package events is the wire format of the messages: CloudEvents 1.0 in
// structured JSON mode. The rules are in platform/events.md. The payload schemas
// are in api/events.
package events

import (
	"context"
	"encoding/json/jsontext"
	"encoding/json/v2"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"
	"unicode"
	"uuid"

	"go.opentelemetry.io/otel/propagation"

	"github.com/example/exampleworker/internal/core"
)

// ContentType is the media type of an encoded event.
const ContentType = "application/cloudevents+json"

const (
	specVersion = "1.0"
	source      = "/exampleworker"

	// The events that this service consumes.
	typeWidgetCreated = "widgets.widget.created.v1"
	typeWidgetDeleted = "widgets.widget.deleted.v1"
	// The events that this service publishes.
	typeEntryAdded   = "catalog.entry.added.v1"
	typeEntryRemoved = "catalog.entry.removed.v1"
)

// Consumed lists the event types that Decode understands.
var Consumed = []string{typeWidgetCreated, typeWidgetDeleted}

// ErrInvalid means that the message is not a valid event. A retry cannot help.
var ErrInvalid = errors.New("invalid event")

// Event is the envelope.
type Event struct {
	SpecVersion     string         `json:"specversion"`
	ID              string         `json:"id"`
	Source          string         `json:"source"`
	Type            string         `json:"type"`
	Subject         string         `json:"subject"`
	Time            time.Time      `json:"time"`
	DataContentType string         `json:"datacontenttype"`
	TraceParent     string         `json:"traceparent,omitzero"`
	TenantID        string         `json:"tenantid"`
	Data            jsontext.Value `json:"data"`
}

// Parse reads the envelope. It ignores unknown attributes, so a producer can add
// one.
func Parse(raw []byte) (Event, error) {
	var e Event
	if err := json.Unmarshal(raw, &e); err != nil {
		return Event{}, malformed("envelope", err)
	}
	if e.SpecVersion != specVersion {
		return e, fmt.Errorf("%w: this specversion is not supported", ErrInvalid)
	}
	for name, value := range map[string]string{
		"id": e.ID, "source": e.Source, "type": e.Type, "subject": e.Subject, "tenantid": e.TenantID,
	} {
		if !storable(value) {
			return Event{}, fmt.Errorf("%w: attribute %s is missing or not valid", ErrInvalid, name)
		}
	}
	if e.Time.IsZero() {
		return e, fmt.Errorf("%w: attribute time is missing", ErrInvalid)
	}
	return e, nil
}

// malformed says where the JSON is wrong. The text of the decoder can quote the
// data, and the dead letter has the complete message.
func malformed(part string, err error) error {
	if syntax, ok := errors.AsType[*jsontext.SyntacticError](err); ok {
		return fmt.Errorf("%w: %s is not valid JSON at byte %d", ErrInvalid, part, syntax.ByteOffset)
	}
	if wrong, ok := errors.AsType[*json.SemanticError](err); ok {
		return fmt.Errorf("%w: %s has a wrong value at byte %d", ErrInvalid, part, wrong.ByteOffset)
	}
	return fmt.Errorf("%w: %s", ErrInvalid, part)
}

const maxAttributeBytes = 255

// storable reports whether the inbox can hold the value. A value that the
// database refuses would look like an outage and stop the consumer.
func storable(value string) bool {
	return value != "" && len(value) <= maxAttributeBytes && !strings.ContainsFunc(value, unicode.IsControl)
}

type widgetData struct {
	Name    string `json:"name"`
	Version int64  `json:"version"`
}

// Decode returns the domain change of the event.
func (e Event) Decode() (core.Change, error) {
	if !slices.Contains(Consumed, e.Type) {
		return core.Change{}, fmt.Errorf("%w: this type is not known", ErrInvalid)
	}
	var data widgetData
	if err := json.Unmarshal(e.Data, &data); err != nil {
		return core.Change{}, malformed("data", err)
	}
	if data.Version < 1 {
		return core.Change{}, fmt.Errorf("%w: data.version is missing", ErrInvalid)
	}
	return core.Change{
		TenantID: e.TenantID, WidgetID: e.Subject, Version: data.Version,
		Name: data.Name, Deleted: e.Type == typeWidgetDeleted,
	}, nil
}

// Context returns ctx with the trace of the producer.
func (e Event) Context(ctx context.Context) context.Context {
	return propagation.TraceContext{}.Extract(ctx, propagation.MapCarrier{"traceparent": e.TraceParent})
}

// Encoded is an event that is ready to publish.
type Encoded struct {
	ID   string
	Type string
	Body []byte
}

type entryData struct {
	WidgetID string `json:"widgetId"`
	Version  int64  `json:"version"`
	Name     string `json:"name,omitzero"`
}

// Encode returns the event that announces a fact. It carries the active trace.
func Encode(ctx context.Context, f core.Fact, now time.Time) (Encoded, error) {
	data, err := json.Marshal(entryData{WidgetID: f.WidgetID, Version: f.Version, Name: f.Name})
	if err != nil {
		return Encoded{}, fmt.Errorf("encode the event data: %w", err)
	}
	trace := propagation.MapCarrier{}
	propagation.TraceContext{}.Inject(ctx, trace)
	e := Event{
		SpecVersion: specVersion, ID: uuid.NewV7().String(), Source: source, Type: typeEntryAdded, Subject: f.WidgetID,
		Time: now.UTC(), DataContentType: "application/json", TraceParent: trace["traceparent"], TenantID: f.TenantID, Data: data,
	}
	if f.Removed {
		e.Type = typeEntryRemoved
	}
	body, err := json.Marshal(e)
	if err != nil {
		return Encoded{}, fmt.Errorf("encode the event: %w", err)
	}
	return Encoded{ID: e.ID, Type: e.Type, Body: body}, nil
}
