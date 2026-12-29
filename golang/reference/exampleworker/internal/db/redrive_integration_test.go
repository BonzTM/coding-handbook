//go:build integration

package db_test

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"slices"
	"testing"
	"time"

	"github.com/nats-io/nats-server/v2/server"

	"github.com/example/exampleworker/internal/broker"
	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/db"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/messaging"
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
			if sent != 1 || !errors.Is(err, lost) {
				t.Fatalf("first run: %d sent, %v", sent, err)
			}
			if sent, err = catalog.Redrive(t.Context(), 10, queue.Publish); sent != 2 || err != nil {
				t.Fatalf("second run: %d sent, %v", sent, err)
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
