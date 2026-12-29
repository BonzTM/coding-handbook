package messaging

import (
	"context"
	"errors"
	"fmt"
	"log/slog"

	"github.com/example/exampleworker/internal/telemetry"
)

// Redriver publishes dead letters again.
type Redriver interface {
	// Redrive publishes the oldest dead letters until limit of them are sent, and
	// deletes each one that is sent. It keeps a message with ErrRefused and continues
	// behind it. It stops at every other failure.
	Redrive(ctx context.Context, limit int, publish func(context.Context, Message) error) (Redriven, error)
}

// Redriven counts what happened to the dead letters.
type Redriven struct{ Sent, Kept int }

// Redrive publishes up to limit dead letters again. It logs each one that the broker
// refuses, and then returns ErrRefused, so an operator sees what is left.
func Redrive(ctx context.Context, letters Redriver, publisher Publisher, limit int, logger *slog.Logger) error {
	done, err := letters.Redrive(ctx, limit, func(ctx context.Context, m Message) error {
		err := send(ctx, publisher, m)
		if errors.Is(err, ErrRefused) {
			m.ID = "" // the new ID of the broker message does not name the event
			logger.LogAttrs(m.context(ctx), slog.LevelError, "the broker refuses a dead letter; it stays",
				append(telemetry.ErrorAttrs(err), slog.Int64("dead_letter", m.DeadLetter), slog.String("topic", m.Topic))...)
		}
		return err
	})
	logger.LogAttrs(ctx, slog.LevelInfo, "dead letters published again", slog.Int("count", done.Sent), slog.Int("kept", done.Kept))
	if err != nil {
		return fmt.Errorf("redrive: %w", err)
	}
	if done.Kept > 0 {
		return fmt.Errorf("%w: %d dead letters stay", ErrRefused, done.Kept)
	}
	return nil
}
