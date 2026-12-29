package messaging_test

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"testing/synctest"
	"time"

	noopmetric "go.opentelemetry.io/otel/metric/noop"
	nooptrace "go.opentelemetry.io/otel/trace/noop"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/messaging"
)

const topic = "widgets.widget.created.v1"

func body(id string) []byte {
	return fmt.Appendf(nil, `{"specversion":"1.0","id":%q,"source":"/widgets","type":%q,"subject":"w1","time":"2026-01-02T03:04:05Z",
		"datacontenttype":"application/json","tenantid":"t1","data":{"name":"a"}}`, id, topic)
}

// broker redelivers like a real one: after the delay that the consumer asked
// for, or after ackWait when the consumer did not settle.
type broker struct {
	queue    chan *delivery
	mu       sync.Mutex
	attempts int
	acked    int
	delays   []time.Duration
}

type delivery struct {
	broker  *broker
	body    []byte
	attempt int
}

func newBroker(bodies ...[]byte) *broker {
	b := &broker{queue: make(chan *delivery, 10)}
	for _, body := range bodies {
		b.queue <- &delivery{broker: b, body: body, attempt: 1}
	}
	return b
}

func (b *broker) Receive(ctx context.Context) (messaging.Delivery, error) {
	select {
	case d := <-b.queue:
		b.mu.Lock()
		defer b.mu.Unlock()
		b.attempts++
		return d, nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

func (d *delivery) Topic() string { return topic }
func (d *delivery) Body() []byte  { return d.body }
func (d *delivery) Attempt() int  { return d.attempt }

func (d *delivery) Ack(context.Context) error {
	d.broker.mu.Lock()
	defer d.broker.mu.Unlock()
	d.broker.acked++
	return nil
}

func (d *delivery) Retry(delay time.Duration) error {
	d.broker.mu.Lock()
	defer d.broker.mu.Unlock()
	d.broker.delays = append(d.broker.delays, delay)
	time.AfterFunc(delay, func() { d.broker.queue <- &delivery{broker: d.broker, body: d.body, attempt: d.attempt + 1} })
	return nil
}

// store keeps the inbox, the effects and the dead letters. fail runs in place
// of the first failures attempts.
type store struct {
	mu          sync.Mutex
	seen        map[string]bool
	effects     int
	failures    int
	fail        func(context.Context) error
	dlqFailures int
	letters     []messaging.DeadLetter
}

// ProcessOnce does not hold the lock while fail or apply runs, because synctest
// does not advance the time while a goroutine waits for a mutex.
func (s *store) ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (bool, error) {
	s.mu.Lock()
	duplicate, fail := s.seen[source+id], s.failures > 0
	if !duplicate && fail {
		s.failures--
	}
	s.mu.Unlock()
	if duplicate {
		return true, nil
	}
	if fail {
		return false, s.fail(ctx)
	}
	if err := apply(ctx, s); err != nil {
		return false, err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.seen == nil {
		s.seen = map[string]bool{}
	}
	s.seen[source+id] = true
	return false, nil
}

func (s *store) PutEntry(context.Context, core.Change) (bool, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.effects++
	return true, nil
}

func (s *store) Announce(context.Context, core.Fact) error { return nil }

func (s *store) Store(_ context.Context, d messaging.DeadLetter) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.dlqFailures > 0 {
		s.dlqFailures--
		return errors.New("dead letter table is down")
	}
	s.letters = append(s.letters, d)
	return nil
}

// consume runs a consumer in fake time until every message is settled.
func consume(t *testing.T, b *broker, s *store) {
	t.Helper()
	c := newConsumer(t, b, s, 1)
	served := make(chan error, 1)
	go func() { served <- c.Serve(t.Context()) }()
	time.Sleep(10 * time.Minute)
	if err := errors.Join(c.Stop(t.Context()), <-served); err != nil {
		t.Error(err)
	}
}

func newConsumer(t *testing.T, b *broker, s *store, workers int) *messaging.Consumer {
	t.Helper()
	c, err := messaging.NewConsumer(messaging.ConsumerDeps{
		Receiver: b, Inbox: s, DeadLetters: s, Workers: workers, Logger: slog.New(slog.DiscardHandler),
		Tracer: nooptrace.NewTracerProvider(), Meter: noopmetric.NewMeterProvider(),
	})
	if err != nil {
		t.Fatal(err)
	}
	return c
}

func TestConsumer(t *testing.T) {
	down := func(context.Context) error { return errors.New("database restarts") }
	for name, tc := range map[string]struct {
		bodies   [][]byte
		store    *store
		attempts int
		effects  int
		class    string
	}{
		"one event":                        {[][]byte{body("1")}, &store{}, 1, 1, ""},
		"the same event twice":             {[][]byte{body("1"), body("1")}, &store{}, 2, 1, ""},
		"a transient failure":              {[][]byte{body("1")}, &store{failures: 1, fail: down}, 2, 1, ""},
		"the last attempt succeeds":        {[][]byte{body("1")}, &store{failures: 4, fail: down}, 5, 1, ""},
		"no attempt succeeds":              {[][]byte{body("1")}, &store{failures: 9, fail: down}, 5, 0, messaging.ClassExhausted},
		"a panic":                          {[][]byte{body("1")}, &store{failures: 9, fail: func(context.Context) error { panic("bug") }}, 5, 0, messaging.ClassExhausted},
		"an attempt that hangs":            {[][]byte{body("1")}, &store{failures: 9, fail: func(ctx context.Context) error { <-ctx.Done(); return ctx.Err() }}, 5, 0, messaging.ClassExhausted},
		"not an event":                     {[][]byte{[]byte("hello")}, &store{}, 1, 0, messaging.ClassInvalid},
		"a rejected change":                {[][]byte{[]byte(strings.Replace(string(body("1")), `"a"`, `" "`, 1))}, &store{}, 1, 0, messaging.ClassPermanent},
		"a failed dead-letter write":       {[][]byte{[]byte("hello")}, &store{dlqFailures: 1}, 2, 0, messaging.ClassInvalid},
		"a poison event before a good one": {[][]byte{[]byte("hello"), body("1")}, &store{}, 2, 1, messaging.ClassInvalid},
	} {
		t.Run(name, func(t *testing.T) {
			synctest.Test(t, func(t *testing.T) {
				b := newBroker(tc.bodies...)
				consume(t, b, tc.store)
				if b.attempts != tc.attempts || tc.store.effects != tc.effects {
					t.Errorf("%d attempts and %d effects, want %d and %d", b.attempts, tc.store.effects, tc.attempts, tc.effects)
				}
				if b.acked != len(tc.bodies) {
					t.Errorf("%d messages were acknowledged, want %d", b.acked, len(tc.bodies))
				}
				letters := tc.store.letters
				if (len(letters) == 1) != (tc.class != "") || (len(letters) == 1 && letters[0].Class != tc.class) {
					t.Errorf("dead letters = %+v, want class %q", letters, tc.class)
				}
			})
		})
	}
}

func TestRetryDelaysStayBelowTheirCeilings(t *testing.T) {
	ceilings := []time.Duration{time.Second, 4 * time.Second, 16 * time.Second, time.Minute}
	synctest.Test(t, func(t *testing.T) {
		b := newBroker(body("1"))
		consume(t, b, &store{failures: 9, fail: func(context.Context) error { return errors.New("down") }})
		if len(b.delays) != len(ceilings) {
			t.Fatalf("delays = %v", b.delays)
		}
		for i, delay := range b.delays {
			if delay < 0 || delay >= ceilings[i] {
				t.Errorf("delay %d = %s, want less than %s", i+1, delay, ceilings[i])
			}
		}
	})
}

func TestStopWaitsForTheMessageInProgress(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		b := newBroker(body("1"), body("2"), body("3"))
		s := &store{failures: 1, fail: func(ctx context.Context) error {
			time.Sleep(3 * time.Second)
			return ctx.Err()
		}}
		c := newConsumer(t, b, s, 2)
		served := make(chan error, 1)
		go func() { served <- c.Serve(t.Context()) }()
		synctest.Wait()

		short, cancel := context.WithTimeout(t.Context(), time.Second)
		defer cancel()
		if err := c.Stop(short); !errors.Is(err, context.DeadlineExceeded) {
			t.Errorf("Stop() with a short budget = %v", err)
		}
		if err := c.Stop(t.Context()); err != nil {
			t.Error(err)
		}
		if err := <-served; err != nil {
			t.Error(err)
		}
		if left := len(b.queue); b.acked != b.attempts || left != 3-b.attempts {
			t.Errorf("%d received, %d acknowledged, %d left in the broker", b.attempts, b.acked, left)
		}
	})
}

// outbox gives out messages until one publish fails.
type outbox struct{ messages []messaging.Message }

func (o *outbox) Drain(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (int, error) {
	for sent, m := range o.messages[:min(limit, len(o.messages))] {
		if err := publish(ctx, m); err != nil {
			o.messages = o.messages[sent:]
			return sent, err
		}
	}
	sent := min(limit, len(o.messages))
	o.messages = o.messages[sent:]
	return sent, nil
}

type publisher struct {
	failAt int
	sent   []string
}

func (p *publisher) Publish(_ context.Context, m messaging.Message) error {
	if p.failAt--; p.failAt == 0 {
		return errors.New("broker down")
	}
	p.sent = append(p.sent, m.ID)
	return nil
}

func TestRelayKeepsTheOrderAfterAFailure(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		o := &outbox{}
		want := make([]string, 250)
		for i := range want {
			want[i] = strconv.Itoa(i)
			o.messages = append(o.messages, messaging.Message{ID: want[i]})
		}
		p := &publisher{failAt: 120}
		ctx, cancel := context.WithTimeout(t.Context(), 2500*time.Millisecond)
		defer cancel()
		if err := messaging.NewRelay(o, p, time.Second, slog.New(slog.DiscardHandler)).Run(ctx); err != nil {
			t.Fatal(err)
		}
		if !slices.Equal(p.sent, want) {
			t.Errorf("sent %d messages, want %d in order", len(p.sent), len(want))
		}
	})
}
