package messaging

import (
	"context"
	"errors"
	"log/slog"
	"math/rand/v2"
	"time"

	"go.opentelemetry.io/otel/metric"

	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	// storeTimeout limits each short call to the store around an attempt.
	storeTimeout = 3 * time.Second
	// maxOutageWait is the longest wait between two checks of the store.
	maxOutageWait = time.Minute
)

var errPaused = errors.New("consumption pauses until the store answers")

// pause returns the message and stops the receive loop until the store answers.
func (c *Consumer) pause(ctx context.Context, m message, cause error) string {
	if !c.outage.Swap(true) {
		c.logger.LogAttrs(ctx, slog.LevelError, "the store does not answer; consumption pauses", telemetry.ErrorAttrs(cause)...)
	}
	c.giveBack(ctx, m.delivery, 0)
	return "returned"
}

// awaitStore returns at once, or after the store answers again. An outage is
// not a fault of a message, so the check has no limit.
func (c *Consumer) awaitStore(ctx context.Context) {
	for wait := time.Second; c.outage.Load() && ctx.Err() == nil; wait = min(2*wait, maxOutageWait) {
		if c.storeAnswers(ctx) && c.takeBack(ctx) {
			c.outage.Store(false)
			c.logger.LogAttrs(ctx, slog.LevelInfo, "the store answers; consumption resumes")
			return
		}
		select {
		case <-ctx.Done():
		case <-time.After(wait/2 + rand.N(wait/2)): //nolint:gosec // the wait is not a secret
		}
	}
}

// Ready returns an error while the consumer does not receive.
func (c *Consumer) Ready(context.Context) error {
	if c.outage.Load() {
		return errPaused
	}
	return nil
}

func (c *Consumer) storeAnswers(ctx context.Context) bool {
	ctx, cancel := context.WithTimeout(ctx, storeTimeout)
	defer cancel()
	return c.store.Ping(ctx) == nil
}

func (c *Consumer) rememberUncounted(e events.Event) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.uncounted = append(c.uncounted, e)
}

// takeBack removes the attempts that the outage ended. It keeps the rest for the
// next check when the store fails again.
func (c *Consumer) takeBack(ctx context.Context) bool {
	c.mu.Lock()
	pending := c.uncounted
	c.uncounted = nil
	c.mu.Unlock()
	for i, e := range pending {
		if err := c.inbox.TakeBack(ctx, e.Source, e.ID); err != nil {
			c.mu.Lock()
			c.uncounted = append(c.uncounted, pending[i:]...)
			c.mu.Unlock()
			return false
		}
	}
	return true
}

func (c *Consumer) observePause(_ context.Context, o metric.Int64Observer) error {
	paused := int64(0)
	if c.outage.Load() {
		paused = 1
	}
	o.Observe(paused)
	return nil
}
