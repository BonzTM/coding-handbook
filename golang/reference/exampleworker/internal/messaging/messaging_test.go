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
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"

	"go.opentelemetry.io/otel/metric"
	noopmetric "go.opentelemetry.io/otel/metric/noop"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"
	nooptrace "go.opentelemetry.io/otel/trace/noop"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/telemetry"
	"github.com/example/exampleworker/internal/testutil"
)

const topic = "widgets.widget.created.v1"

func event(id, subject string) []byte {
	return fmt.Appendf(nil, `{"specversion":"1.0","id":%q,"source":"/widgets","type":%q,"subject":%q,"time":"2026-01-02T03:04:05Z",
		"datacontenttype":"application/json","tenantid":"t1","data":{"name":"a","version":1}}`, id, topic, subject)
}

func body(id string) []byte { return event(id, "w1") }

// broker delivers a returned message again after its delay.
type broker struct {
	queue    chan *delivery
	mu       sync.Mutex
	received int
	acked    int
	delays   []time.Duration
}

type delivery struct {
	broker *broker
	body   []byte
}

func newBroker(bodies ...[]byte) *broker {
	b := &broker{queue: make(chan *delivery, 1000)}
	for _, body := range bodies {
		b.publish(body)
	}
	return b
}

func (b *broker) publish(body []byte) { b.queue <- &delivery{b, body} }

func (b *broker) Receive(ctx context.Context) (messaging.Delivery, error) {
	select {
	case d := <-b.queue:
		b.mu.Lock()
		defer b.mu.Unlock()
		if b.received++; b.received > 1000 {
			panic("the consumer gets the same messages again and again") // ends a loop without a wait
		}
		return d, nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

func (d *delivery) Topic() string { return topic }
func (d *delivery) Body() []byte  { return d.body }

func (d *delivery) Ack(context.Context) error {
	d.broker.mu.Lock()
	defer d.broker.mu.Unlock()
	d.broker.acked++
	return nil
}

func (d *delivery) Return(delay time.Duration) error {
	d.broker.mu.Lock()
	defer d.broker.mu.Unlock()
	d.broker.delays = append(d.broker.delays, delay)
	time.AfterFunc(delay, func() { d.broker.queue <- d })
	return nil
}

// store keeps the inbox, the effects and the dead letters. work runs in place
// of the transaction of an event.
type store struct {
	mu        sync.Mutex
	down      bool
	attempts  map[string]int
	processed map[string]bool
	effects   int
	letters   []messaging.DeadLetter
	refuse    int // dead letters to refuse

	work func(ctx context.Context, id string, attempt int) error
}

var errDown = errors.New("connection refused")

// locked runs f under the lock, or fails while the store is down. It never
// waits with the lock, because synctest does not advance the time then.
func (s *store) locked(f func()) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.down {
		return errDown
	}
	f()
	return nil
}

func (s *store) setDown(down bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.down = down
}

func (s *store) Ping(context.Context) error { return s.locked(func() {}) }

func (s *store) Count(_ context.Context, source, id string) (attempt int, processed bool, err error) {
	err = s.locked(func() {
		if s.attempts == nil {
			s.attempts, s.processed = map[string]int{}, map[string]bool{}
		}
		s.attempts[source+id]++
		attempt, processed = s.attempts[source+id], s.processed[source+id]
	})
	return attempt, processed, err
}

func (s *store) TakeBack(_ context.Context, source, id string) error {
	return s.locked(func() { s.attempts[source+id]-- })
}

func (s *store) ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (bool, error) {
	var attempt int
	if err := s.locked(func() { attempt = s.attempts[source+id] }); err != nil {
		return false, err
	}
	if s.work != nil {
		if err := s.work(ctx, id, attempt); err != nil {
			return false, err
		}
	}
	if err := apply(ctx, tx{}); err != nil {
		return false, err
	}
	return false, s.locked(func() {
		s.processed[source+id] = true
		s.effects++
	})
}

func (s *store) Store(_ context.Context, d messaging.DeadLetter) error {
	var refused bool
	err := s.locked(func() {
		if refused = s.refuse > 0; refused {
			s.refuse--
			return
		}
		s.letters = append(s.letters, d)
	})
	if refused {
		return errors.New("the table is full")
	}
	return err
}

type tx struct{}

func (tx) PutEntry(context.Context, core.Change) (bool, error) { return true, nil }
func (tx) Announce(context.Context, core.Fact) error           { return nil }

func newConsumer(t *testing.T, b *broker, s *store, workers int, meters metric.MeterProvider) *messaging.Consumer {
	t.Helper()
	c, err := messaging.NewConsumer(messaging.ConsumerDeps{
		Receiver: b, Inbox: s, DeadLetters: s, Store: s, Workers: workers, Logger: slog.New(slog.DiscardHandler),
		Tracer: nooptrace.NewTracerProvider(), Meter: meters,
	})
	if err != nil {
		t.Fatal(err)
	}
	return c
}

// during runs a consumer in fake time while story runs, and then stops it.
func during(t *testing.T, b *broker, s *store, workers int, story func(*messaging.Consumer)) {
	t.Helper()
	c := newConsumer(t, b, s, workers, noopmetric.NewMeterProvider())
	served := make(chan error, 1)
	go func() { served <- c.Serve(t.Context()) }()
	story(c)
	if err := errors.Join(c.Stop(t.Context()), <-served); err != nil {
		t.Error(err)
	}
}

func consume(t *testing.T, b *broker, s *store) {
	t.Helper()
	during(t, b, s, 1, func(*messaging.Consumer) { time.Sleep(10 * time.Minute) })
}

// failUntil fails every attempt before the given one.
func failUntil(good int, failure func(context.Context) error) func(context.Context, string, int) error {
	return func(ctx context.Context, _ string, attempt int) error {
		if attempt < good {
			return failure(ctx)
		}
		return nil
	}
}

func TestConsumer(t *testing.T) {
	const never = 100
	refused := func(context.Context) error { return errors.New("value out of range") }
	for name, tc := range map[string]struct {
		bodies   [][]byte
		store    *store
		received int
		effects  int
		class    string
	}{
		"one event":                        {[][]byte{body("1")}, &store{}, 1, 1, ""},
		"the same event twice":             {[][]byte{body("1"), body("1")}, &store{}, 2, 1, ""},
		"a transient failure":              {[][]byte{body("1")}, &store{work: failUntil(2, refused)}, 2, 1, ""},
		"the last attempt succeeds":        {[][]byte{body("1")}, &store{work: failUntil(5, refused)}, 5, 1, ""},
		"no attempt succeeds":              {[][]byte{body("1")}, &store{work: failUntil(never, refused)}, 5, 0, messaging.ClassExhausted},
		"a panic":                          {[][]byte{body("1")}, &store{work: failUntil(never, func(context.Context) error { panic("bug") })}, 5, 0, messaging.ClassExhausted},
		"an attempt that hangs":            {[][]byte{body("1")}, &store{work: failUntil(never, func(ctx context.Context) error { <-ctx.Done(); return ctx.Err() })}, 5, 0, messaging.ClassExhausted},
		"five crashes of the process":      {[][]byte{body("1")}, &store{attempts: map[string]int{"/widgets1": 5}, processed: map[string]bool{}}, 1, 0, messaging.ClassExhausted},
		"not an event":                     {[][]byte{[]byte("hello")}, &store{}, 1, 0, messaging.ClassInvalid},
		"an unknown type":                  {[][]byte{[]byte(strings.Replace(string(body("1")), topic, "widgets.widget.painted.v1", 1))}, &store{}, 1, 0, messaging.ClassInvalid},
		"a rejected change":                {[][]byte{[]byte(strings.Replace(string(body("1")), `"a"`, `" "`, 1))}, &store{}, 1, 0, messaging.ClassPermanent},
		"a refused dead letter":            {[][]byte{[]byte("hello")}, &store{refuse: 1}, 2, 0, messaging.ClassInvalid},
		"a poison event before a good one": {[][]byte{[]byte("hello"), body("1")}, &store{}, 2, 1, messaging.ClassInvalid},
	} {
		t.Run(name, func(t *testing.T) {
			synctest.Test(t, func(t *testing.T) {
				b := newBroker(tc.bodies...)
				consume(t, b, tc.store)
				if b.received != tc.received || tc.store.effects != tc.effects {
					t.Errorf("%d deliveries and %d effects, want %d and %d", b.received, tc.store.effects, tc.received, tc.effects)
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

// Messages arrive during an outage that is longer than the retry schedule. The
// outage is not their fault, so none of them loses an attempt.
func TestAnOutageDoesNotCountAsAnAttempt(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		b := newBroker()
		s := &store{}
		var once sync.Once
		s.work = func(context.Context, string, int) (err error) {
			once.Do(func() { // the store stops during the first attempt
				s.setDown(true)
				err = errDown
			})
			return err
		}
		during(t, b, s, 4, func(c *messaging.Consumer) {
			if err := c.Ready(t.Context()); err != nil {
				t.Errorf("before the outage: %v", err)
			}
			for i := range 20 {
				b.publish(event(strconv.Itoa(i), "w"+strconv.Itoa(i)))
				time.Sleep(30 * time.Second)
			}
			synctest.Wait()
			received := b.received
			time.Sleep(10 * time.Minute)
			synctest.Wait()
			if b.received != received || received > 6 {
				t.Errorf("the consumer received %d messages during the outage, and then %d", received, b.received-received)
			}
			s.setDown(false)
			if c.Ready(t.Context()) == nil {
				t.Error("ready although the consumer still waits for its next check")
			}
			time.Sleep(2 * time.Minute) // the check waits at most one
			if err := c.Ready(t.Context()); err != nil {
				t.Errorf("after the outage: %v", err)
			}
		})
		if s.effects != 20 || len(s.letters) != 0 {
			t.Errorf("%d effects and %d dead letters, want 20 and none", s.effects, len(s.letters))
		}
		if got := s.attempts["/widgets0"]; got != 1 {
			t.Errorf("the interrupted event has %d attempts, want only the one that succeeded", got)
		}
	})
}

// The store answers, and refuses one event each time. Only that event fails.
func TestOneRefusedEventDoesNotStopTheOthers(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		s := &store{work: func(_ context.Context, id string, _ int) error {
			if id == "bad" {
				return errors.New("connection reset: value too long")
			}
			return nil
		}}
		b := newBroker(body("bad"), body("1"), event("2", "w2"))
		during(t, b, s, 2, func(*messaging.Consumer) {
			time.Sleep(2 * time.Second)
			synctest.Wait()
			if s.effects != 2 {
				t.Errorf("%d other events were processed after two seconds, want 2", s.effects)
			}
			time.Sleep(5 * time.Minute)
		})
		if len(s.letters) != 1 || s.letters[0].Class != messaging.ClassExhausted || s.letters[0].Attempts != 5 {
			t.Errorf("dead letters = %+v", s.letters)
		}
	})
}

func TestEventsOfOneSubjectDoNotOverlap(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		var mu sync.Mutex
		running := map[string]int{}
		parallel, overlaps := 0, 0
		track := func(subject string, change int) {
			mu.Lock()
			defer mu.Unlock()
			running[subject] += change
			total := 0
			for _, n := range running {
				total += n
			}
			parallel = max(parallel, total)
			if running[subject] > 1 {
				overlaps++
			}
		}
		s := &store{work: func(_ context.Context, id string, _ int) error {
			subject, _, _ := strings.Cut(id, "-")
			track(subject, 1)
			time.Sleep(time.Second)
			track(subject, -1)
			return nil
		}}
		b := newBroker()
		for i := range 40 {
			subject := "w" + strconv.Itoa(i/5) // five events of one subject in a row
			b.publish(event(subject+"-"+strconv.Itoa(i), subject))
		}
		during(t, b, s, 4, func(*messaging.Consumer) { time.Sleep(time.Minute) })
		if overlaps != 0 || parallel < 2 || s.effects != 40 {
			t.Errorf("%d overlaps, %d in parallel, %d effects", overlaps, parallel, s.effects)
		}
	})
}

// Every record about an event names it, from the first retry to the dead letter.
func TestEveryRecordNamesItsEvent(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		logs := &testutil.Lines{}
		logger := telemetry.NewLogger(logs, telemetry.Identity{}, slog.LevelDebug)
		s := &store{work: failUntil(100, func(context.Context) error { return errors.New("no") })}
		c, err := messaging.NewConsumer(messaging.ConsumerDeps{
			Receiver: newBroker(event("e1", "w1")), Inbox: s, DeadLetters: s, Store: s, Workers: 1, Logger: logger,
			Tracer: nooptrace.NewTracerProvider(), Meter: noopmetric.NewMeterProvider(),
		})
		if err != nil {
			t.Fatal(err)
		}
		served := make(chan error, 1)
		go func() { served <- c.Serve(t.Context()) }()
		time.Sleep(10 * time.Minute)
		if err = errors.Join(c.Stop(t.Context()), <-served); err != nil {
			t.Fatal(err)
		}
		o := &outbox{refusals: map[string]int{}, messages: []messaging.Message{{ID: "e1", Topic: topic, Body: event("e1", "w1")}}}
		r, err := messaging.NewRelay(o, &publisher{refuse: "e1"}, time.Second, logger, noopmetric.NewMeterProvider())
		if err != nil {
			t.Fatal(err)
		}
		ctx, cancel := context.WithTimeout(t.Context(), 10*time.Second)
		defer cancel()
		if err := r.Run(ctx); err != nil {
			t.Fatal(err)
		}
		named := map[any]int{}
		for _, record := range logs.Records(t) {
			if record["event_id"] == nil {
				t.Errorf("no event in the record %v", record)
			}
			if record["event_id"] == "e1" && record["event_type"] == topic && record["event_subject"] == "w1" {
				named[record["message"]]++
			}
		}
		for message, want := range map[string]int{
			"attempt failed; the broker delivers the message again": 4, "message dead-lettered": 1,
			"the broker refuses an event": 5, "event dead-lettered; the broker refuses it": 1,
		} {
			if named[message] != want {
				t.Errorf("%d records %q name the event, want %d", named[message], message, want)
			}
		}
	})
}

func TestRetryDelaysStayBelowTheirCeilings(t *testing.T) {
	ceilings := []time.Duration{time.Second, 4 * time.Second, 16 * time.Second, time.Minute}
	synctest.Test(t, func(t *testing.T) {
		b := newBroker(body("1"))
		consume(t, b, &store{work: failUntil(100, func(context.Context) error { return errors.New("no") })})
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
		s := &store{work: func(ctx context.Context, _ string, _ int) error {
			time.Sleep(3 * time.Second)
			return ctx.Err()
		}}
		c := newConsumer(t, b, s, 2, noopmetric.NewMeterProvider())
		served := make(chan error, 1)
		go func() { served <- c.Serve(t.Context()) }()
		synctest.Wait()

		short, cancel := context.WithTimeout(t.Context(), time.Second)
		defer cancel()
		if err := c.Stop(short); !errors.Is(err, context.DeadlineExceeded) {
			t.Errorf("Stop() with a short budget = %v", err)
		}
		if err := errors.Join(c.Stop(t.Context()), <-served); err != nil {
			t.Error(err)
		}
		synctest.Wait()
		if left := len(b.queue); s.effects != 1 || b.acked != 1 || left != 2 {
			t.Errorf("%d effects, %d acknowledged, %d left in the broker, want 1, 1 and 2", s.effects, b.acked, left)
		}
	})
}

func TestAShutdownDoesNotCountAsAnAttempt(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		b := newBroker(body("1"))
		s := &store{work: func(ctx context.Context, _ string, _ int) error { <-ctx.Done(); return ctx.Err() }}
		c := newConsumer(t, b, s, 1, noopmetric.NewMeterProvider())
		ctx, cancel := context.WithCancel(t.Context())
		served := make(chan error, 1)
		go func() { served <- c.Serve(ctx) }()
		time.Sleep(time.Second)
		cancel() // the grace period ended
		if err := <-served; err != nil {
			t.Error(err)
		}
		synctest.Wait()
		if s.attempts["/widgets1"] != 0 || len(b.queue) != 1 || b.acked != 0 {
			t.Errorf("%d attempts, %d messages in the broker, %d acknowledged", s.attempts["/widgets1"], len(b.queue), b.acked)
		}
	})
}

// Each duration of a usual attempt must have its own bucket. The default of the
// SDK puts all of them into one.
func TestDurationBoundariesFitSeconds(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		reader := sdkmetric.NewManualReader()
		s := &store{work: func(_ context.Context, id string, _ int) error {
			ms, err := strconv.Atoi(id)
			time.Sleep(time.Duration(ms) * time.Millisecond)
			return err
		}}
		c := newConsumer(t, newBroker(body("20"), body("200"), body("2000")), s, 1, sdkmetric.NewMeterProvider(sdkmetric.WithReader(reader)))
		served := make(chan error, 1)
		go func() { served <- c.Serve(t.Context()) }()
		time.Sleep(time.Minute)
		if err := errors.Join(c.Stop(t.Context()), <-served); err != nil {
			t.Fatal(err)
		}
		var got metricdata.ResourceMetrics
		if err := reader.Collect(t.Context(), &got); err != nil {
			t.Fatal(err)
		}
		used := 0
		for _, m := range got.ScopeMetrics[0].Metrics {
			if data, ok := m.Data.(metricdata.Histogram[float64]); ok {
				for _, n := range data.DataPoints[0].BucketCounts {
					if n > 0 {
						used++
					}
				}
			}
		}
		if used != 3 {
			t.Errorf("three durations use %d buckets, want 3", used)
		}
	})
}

// outbox behaves like the table: a refused message keeps its place until the
// last refusal.
type outbox struct {
	messages []messaging.Message
	refusals map[string]int
	letters  []string
}

func (o *outbox) Drain(ctx context.Context, limit int, publish func(context.Context, messaging.Message) error) (messaging.Drained, error) {
	var done messaging.Drained
	before := slices.Clone(o.messages)
	defer func() {
		if ctx.Err() != nil {
			o.messages = before // the commit fails
		}
	}()
	for len(o.messages) > 0 && done.Sent+len(done.DeadLettered) < limit {
		m := o.messages[0]
		if err := publish(ctx, m); err == nil {
			done.Sent++
		} else {
			if errors.Is(err, messaging.ErrRefused) {
				o.refusals[m.ID]++
			}
			if o.refusals[m.ID] < messaging.MaxRefusals {
				return done, err
			}
			o.letters = append(o.letters, m.ID)
			done.DeadLettered = append(done.DeadLettered, m)
		}
		o.messages = o.messages[1:]
	}
	return done, nil
}

type publisher struct {
	down   atomic.Bool
	takes  time.Duration
	refuse string
	sent   []string
}

func (p *publisher) Answers(context.Context) error {
	if p.down.Load() {
		return errors.New("no stream")
	}
	return nil
}

func (p *publisher) Publish(ctx context.Context, m messaging.Message) error {
	if err := p.Answers(ctx); err != nil {
		return err
	}
	select {
	case <-time.After(p.takes):
	case <-ctx.Done():
		return ctx.Err()
	}
	if m.ID == p.refuse {
		return errors.New("maximum payload exceeded")
	}
	p.sent = append(p.sent, m.ID)
	return nil
}

// relay runs a relay on 250 messages while story runs.
func relay(t *testing.T, p *publisher, story func()) *outbox {
	t.Helper()
	o := &outbox{refusals: map[string]int{}}
	for i := range 250 {
		o.messages = append(o.messages, messaging.Message{ID: strconv.Itoa(i)})
	}
	r, err := messaging.NewRelay(o, p, time.Second, slog.New(slog.DiscardHandler), noopmetric.NewMeterProvider())
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(t.Context())
	done := make(chan error, 1)
	go func() { done <- r.Run(ctx) }()
	story()
	cancel()
	if err := <-done; err != nil {
		t.Error(err)
	}
	return o
}

func expectOrder(t *testing.T, sent []string, without string) {
	t.Helper()
	var want []string
	for i := range 250 {
		if id := strconv.Itoa(i); id != without {
			want = append(want, id)
		}
	}
	if !slices.Equal(sent, want) {
		t.Errorf("sent %d messages, want %d in order", len(sent), len(want))
	}
}

func TestARefusedMessageDoesNotBlockTheOthers(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		p := &publisher{refuse: "120"}
		o := relay(t, p, func() { time.Sleep(10 * time.Second) })
		if !slices.Equal(o.letters, []string{"120"}) || o.refusals["120"] != 5 {
			t.Errorf("dead letters = %v after %v refusals", o.letters, o.refusals)
		}
		expectOrder(t, p.sent, "120")
	})
}

// Each publish takes two seconds, so a batch holds only some messages. Each batch
// must commit, or the relay sends the first messages again and again.
func TestASlowBrokerMakesProgress(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		p := &publisher{takes: 2 * time.Second}
		relay(t, p, func() { time.Sleep(10 * time.Minute) })
		expectOrder(t, p.sent, "")
	})
}

func TestABrokerOutageIsNotARefusal(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		p := &publisher{}
		p.down.Store(true)
		o := relay(t, p, func() {
			time.Sleep(10*time.Minute + 500*time.Millisecond) // between two runs of the relay
			p.down.Store(false)
			time.Sleep(5 * time.Second)
		})
		if len(o.letters) != 0 || len(o.refusals) != 0 {
			t.Errorf("dead letters = %v, refusals = %v", o.letters, o.refusals)
		}
		expectOrder(t, p.sent, "")
	})
}
