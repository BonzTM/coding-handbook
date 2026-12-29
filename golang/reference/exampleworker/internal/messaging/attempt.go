package messaging

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"math/rand/v2"
	"time"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	// AttemptTimeout ends one attempt. It is shorter than the grace period of the
	// shutdown, so a shutdown does not interrupt an attempt.
	AttemptTimeout = 10 * time.Second
	maxAttempts    = 5
)

// retryCeilings are the longest waits before attempts 2 to 5.
var retryCeilings = []time.Duration{time.Second, 4 * time.Second, 16 * time.Second, time.Minute}

// Failure classes of a dead letter.
const (
	ClassInvalid   = "invalid"
	ClassPermanent = "permanent"
	ClassExhausted = "exhausted"
)

// DeadLetter is a message that the consumer gave up on. Source and ID are empty
// when the message is not an event.
type DeadLetter struct {
	Source   string
	ID       string
	Topic    string
	Body     []byte
	Class    string
	Reason   string
	Attempts int
}

// DeadLetters stores dead letters until an operator sends them again.
type DeadLetters interface {
	Store(ctx context.Context, d DeadLetter) error
}

// process returns the outcome for the metric and the failure of the attempt.
func (c *Consumer) process(ctx context.Context, m message) (string, error) {
	if m.invalid != nil {
		return c.giveUp(ctx, m, ClassInvalid, 1, m.invalid), m.invalid
	}
	attempt, processed, err := c.count(ctx, m.event)
	switch {
	case err != nil:
		return c.settleStoreFailure(ctx, m, err), err
	case processed:
		c.acknowledge(ctx, m.delivery)
		return "duplicate", nil
	case attempt > maxAttempts:
		// Every earlier attempt ended without a result: it crashed the process.
		err = errors.New("the attempts ended without a result")
		return c.giveUp(ctx, m, ClassExhausted, maxAttempts, err), err
	}
	duplicate, err := c.attempt(ctx, m.event)
	if err != nil {
		return c.settleFailure(ctx, m, attempt, err), err
	}
	c.acknowledge(ctx, m.delivery)
	if duplicate {
		return "duplicate", nil
	}
	return "processed", nil
}

func (c *Consumer) count(ctx context.Context, e events.Event) (attempt int, processed bool, err error) {
	ctx, cancel := context.WithTimeout(ctx, storeTimeout)
	defer cancel()
	attempt, processed, err = c.inbox.Count(ctx, e.Source, e.ID)
	if err != nil {
		return 0, false, fmt.Errorf("count the attempt: %w", err)
	}
	return attempt, processed, nil
}

// attempt applies the event within the attempt timeout. A panic is a failed
// attempt, so one bad message cannot stop the process.
func (c *Consumer) attempt(ctx context.Context, e events.Event) (duplicate bool, err error) {
	defer func() {
		if cause := recover(); cause != nil {
			err = errors.New("handler panicked: " + telemetry.PanicText(cause))
		}
	}()
	change, err := e.Decode()
	if err != nil {
		return false, err
	}
	ctx, cancel := context.WithTimeout(ctx, AttemptTimeout)
	defer cancel()
	return c.inbox.ProcessOnce(ctx, e.Source, e.ID, func(ctx context.Context, tx core.Tx) error {
		return core.Apply(ctx, tx, change)
	})
}

// settleFailure decides what a failed attempt means. The class of a storage
// error does not show whether the store is down or refuses this event. A check
// of the store does.
func (c *Consumer) settleFailure(ctx context.Context, m message, attempt int, cause error) string {
	switch {
	case errors.Is(cause, events.ErrInvalid):
		return c.giveUp(ctx, m, ClassInvalid, attempt, cause)
	case errors.Is(cause, core.ErrRejected):
		return c.giveUp(ctx, m, ClassPermanent, attempt, cause)
	case ctx.Err() != nil:
		return c.interrupt(ctx, m)
	case !c.storeAnswers(ctx):
		c.rememberUncounted(m.event)
		return c.pause(ctx, m, cause)
	case attempt == maxAttempts:
		return c.giveUp(ctx, m, ClassExhausted, attempt, cause)
	}
	delay := retryDelay(attempt)
	c.logger.LogAttrs(ctx, slog.LevelWarn, "attempt failed; the broker delivers the message again",
		append(attrs(m, cause), slog.Int("attempt", attempt), slog.String("delay", delay.String()))...)
	c.giveBack(ctx, m.delivery, delay)
	return "retry"
}

// interrupt returns a message whose attempt the shutdown cancelled. A shutdown is
// not a fault of the message, so the attempt does not count.
func (c *Consumer) interrupt(ctx context.Context, m message) string {
	detached, cancel := context.WithTimeout(context.WithoutCancel(ctx), storeTimeout)
	defer cancel()
	if err := c.inbox.TakeBack(detached, m.event.Source, m.event.ID); err != nil {
		c.warn(ctx, "attempt of the shutdown counts", err)
	}
	c.giveBack(ctx, m.delivery, 0)
	return "returned"
}

// giveUp stores a dead letter. It acknowledges the message only after that.
func (c *Consumer) giveUp(ctx context.Context, m message, class string, attempts int, cause error) string {
	letter := DeadLetter{
		Source: m.event.Source, ID: m.event.ID, Topic: m.delivery.Topic(), Body: m.delivery.Body(),
		Class: class, Reason: cause.Error(), Attempts: attempts,
	}
	storing, cancel := context.WithTimeout(ctx, storeTimeout)
	defer cancel()
	if err := c.deadLetters.Store(storing, letter); err != nil {
		return c.settleStoreFailure(ctx, m, fmt.Errorf("store the dead letter: %w", err))
	}
	c.logger.LogAttrs(ctx, slog.LevelError, "message dead-lettered",
		append(attrs(m, cause), slog.String("class", class), slog.Int("attempt", attempts))...)
	c.acknowledge(ctx, m.delivery)
	return "dead_lettered"
}

// settleStoreFailure returns a message whose bookkeeping failed. If the store
// answers a check, only this message waits.
func (c *Consumer) settleStoreFailure(ctx context.Context, m message, cause error) string {
	if !c.storeAnswers(ctx) {
		return c.pause(ctx, m, cause)
	}
	c.warn(ctx, "the store refused the bookkeeping of a message", cause)
	c.giveBack(ctx, m.delivery, retryDelay(maxAttempts))
	return "retry"
}

func attrs(m message, cause error) []slog.Attr {
	return append(telemetry.ErrorAttrs(cause), slog.String("message_id", m.event.ID), slog.String("topic", m.delivery.Topic()))
}

// retryDelay returns a random wait up to the ceiling for the attempt that
// failed. The full range spreads the retries of many messages.
func retryDelay(failedAttempt int) time.Duration {
	ceiling := retryCeilings[min(max(failedAttempt, 1), len(retryCeilings))-1]
	return rand.N(ceiling) //nolint:gosec // the wait is not a secret
}
