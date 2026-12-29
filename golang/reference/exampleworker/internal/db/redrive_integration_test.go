//go:build integration

package db_test

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"log/slog"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/nats-io/nats-server/v2/server"

	"github.com/example/exampleworker/internal/broker"
	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/db"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/telemetry"
	"github.com/example/exampleworker/internal/testutil"
)

const topic = "widgets.widget.created.v1"

// startBroker returns a client with a stream on a broker in this process.
func startBroker(t *testing.T) *broker.NATS {
	t.Helper()
	srv, err := server.NewServer(&server.Options{Host: "127.0.0.1", Port: server.RANDOM_PORT, JetStream: true, StoreDir: t.TempDir(), NoSigs: true})
	if err != nil {
		t.Fatal(err)
	}
	srv.Start()
	t.Cleanup(func() {
		srv.Shutdown()
		srv.WaitForShutdown()
	})
	if !srv.ReadyForConnections(5 * time.Second) {
		t.Fatal("the test broker did not start")
	}
	queue, err := broker.Connect(config.BrokerConfig{URL: srv.ClientURL(), Stream: "EVENTS", Consumer: "catalog"}, "test", slog.New(slog.DiscardHandler))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = queue.Close(context.WithoutCancel(t.Context())) })
	if err := errors.Join(queue.Provision(t.Context()), queue.Subscribe(t.Context())); err != nil {
		t.Fatal(err)
	}
	return queue
}

func body(id string) []byte {
	return fmt.Appendf(nil, `{"specversion":"1.0","id":%q,"source":"/widgets","type":%q,"subject":"w","time":"2026-01-02T03:04:05Z","tenantid":"t1","data":{}}`, id, topic)
}

// take receives and acknowledges every event that waits.
func take(t *testing.T, queue *broker.NATS) []events.Event {
	t.Helper()
	var all []events.Event
	for {
		ctx, cancel := context.WithTimeout(t.Context(), time.Second)
		delivery, err := queue.Receive(ctx)
		cancel()
		if err != nil {
			return all
		}
		event, err := events.Parse(delivery.Body())
		if err = errors.Join(err, delivery.Ack(t.Context())); err != nil {
			t.Fatal(err)
		}
		all = append(all, event)
	}
}

func process(t *testing.T, store *db.Postgres, e events.Event) (attempt int, applied bool) {
	t.Helper()
	attempt, _, err := store.Count(t.Context(), e.Source, e.ID)
	if err != nil {
		t.Fatal(err)
	}
	duplicate, err := store.ProcessOnce(t.Context(), e.Source, e.ID, func(context.Context, core.Tx) error { return nil })
	if err != nil {
		t.Fatal(err)
	}
	return attempt, !duplicate
}

// The consumer "catalog" gave up on three events that the consumer "search" already
// processed. The redrive fails on its second message, and the operator runs it again
// at once, inside the time in which the broker drops duplicates.
func TestARepeatedRedriveLosesNothing(t *testing.T) {
	for name, publishFirst := range map[string]bool{"the broker did not get it": false, "the answer was lost": true} {
		t.Run(name, func(t *testing.T) {
			catalog, pool := open(t)
			search := db.NewPostgres(pool, "search", testutil.NewClock().Now)
			queue := startBroker(t)
			want := []string{"e1", "e2", "e3"}
			for _, id := range want {
				if err := queue.Publish(t.Context(), messaging.Message{ID: id, Topic: topic, Body: body(id)}); err != nil {
					t.Fatal(err)
				}
			}
			for _, e := range take(t, queue) {
				for range 5 {
					if _, _, err := catalog.Count(t.Context(), e.Source, e.ID); err != nil {
						t.Fatal(err)
					}
				}
				process(t, search, e)
			}
			for _, id := range want {
				letter := messaging.DeadLetter{Source: "/widgets", ID: id, Topic: topic, Body: body(id), Class: messaging.ClassExhausted, Reason: "bug", Attempts: 5}
				if err := catalog.Store(t.Context(), letter); err != nil {
					t.Fatal(err)
				}
			}

			calls, lost := 0, errors.New("no answer of the broker")
			sent, err := catalog.Redrive(t.Context(), 10, func(ctx context.Context, m messaging.Message) error {
				if calls++; calls != 2 {
					return queue.Publish(ctx, m)
				}
				if publishFirst {
					return errors.Join(queue.Publish(ctx, m), lost)
				}
				return lost
			})
			if sent.Sent != 1 || !errors.Is(err, lost) {
				t.Fatalf("first run: %+v, %v", sent, err)
			}
			if sent, err = catalog.Redrive(t.Context(), 10, queue.Publish); sent.Sent != 2 || err != nil {
				t.Fatalf("second run: %+v, %v", sent, err)
			}

			var applied []string
			for _, e := range take(t, queue) {
				if attempt, first := process(t, catalog, e); first {
					applied = append(applied, e.ID)
					if attempt != 1 {
						t.Errorf("%s starts with attempt %d", e.ID, attempt)
					}
				}
				if _, again := process(t, search, e); again {
					t.Errorf("the other consumer applies %s again", e.ID)
				}
			}
			if !slices.Equal(applied, want) || count(t, pool, "dead_letters") != 0 {
				t.Errorf("applied %v, want %v, and %d dead letters are left", applied, want, count(t, pool, "dead_letters"))
			}
		})
	}
}

// The oldest dead letter is over the size limit of the broker, so it never leaves.
func TestARefusedDeadLetterDoesNotBlockTheOthers(t *testing.T) {
	store, pool := open(t)
	queue := startBroker(t)
	large := bytes.Replace(body("large"), []byte(`"data":{}`), []byte(`"data":{"name":"`+strings.Repeat("n", 1<<20)+`"}`), 1)
	keep(t, store, large, body("e2"), body("e3"))
	logs := &testutil.Lines{}
	err := messaging.Redrive(t.Context(), store, queue, 2, telemetry.NewLogger(logs, telemetry.Identity{}, slog.LevelInfo))
	if !errors.Is(err, messaging.ErrRefused) {
		t.Errorf("Redrive() error = %v, want ErrRefused for the exit code", err)
	}
	events := take(t, queue)
	arrived := make([]string, 0, len(events))
	for _, e := range events {
		arrived = append(arrived, e.ID)
	}
	if !slices.Equal(arrived, []string{"e2", "e3"}) || count(t, pool, "dead_letters") != 1 {
		t.Errorf("arrived %v, and %d dead letters stay, want e2, e3 and one", arrived, count(t, pool, "dead_letters"))
	}
	named := logs.Find(t, "the broker refuses a dead letter; it stays")
	if len(named) != 1 || named[0]["event_id"] != "large" || named[0]["dead_letter"] != float64(1) {
		t.Errorf("records of what stayed = %v", named)
	}
}

// brokenBroker takes no message. down is its answer to the question after it.
type brokenBroker struct {
	calls int
	down  error
}

func (b *brokenBroker) Publish(context.Context, messaging.Message) error {
	b.calls++
	return errors.New("not stored")
}

func (b *brokenBroker) Answers(context.Context) error { return b.down }

// A dead letter can be something that is not an event. Its position still names it.
func TestARefusedMessageWithoutAnEventHasItsPosition(t *testing.T) {
	store, _ := open(t)
	keep(t, store, []byte("hello"))
	logs := &testutil.Lines{}
	err := messaging.Redrive(t.Context(), store, &brokenBroker{}, 10, telemetry.NewLogger(logs, telemetry.Identity{}, slog.LevelInfo))
	named := logs.Find(t, "the broker refuses a dead letter; it stays")
	if !errors.Is(err, messaging.ErrRefused) || len(named) != 1 || named[0]["dead_letter"] != float64(1) || named[0]["event_id"] != nil {
		t.Errorf("Redrive() error = %v, records = %v", err, named)
	}
}

func TestARedriveStopsWithoutABroker(t *testing.T) {
	store, pool := open(t)
	keep(t, store, body("e1"), body("e2"), body("e3"))
	queue := &brokenBroker{down: errors.New("no answer")}
	err := messaging.Redrive(t.Context(), store, queue, 10, slog.New(slog.DiscardHandler))
	if err == nil || errors.Is(err, messaging.ErrRefused) || queue.calls != 1 || count(t, pool, "dead_letters") != 3 {
		t.Errorf("Redrive() error = %v after %d calls, and %d dead letters stay", err, queue.calls, count(t, pool, "dead_letters"))
	}
}

func keep(t *testing.T, store *db.Postgres, bodies ...[]byte) {
	t.Helper()
	for _, b := range bodies {
		letter := messaging.DeadLetter{Topic: topic, Body: b, Class: messaging.ClassExhausted, Reason: "bug", Attempts: 5}
		if err := store.Store(t.Context(), letter); err != nil {
			t.Fatal(err)
		}
	}
}
