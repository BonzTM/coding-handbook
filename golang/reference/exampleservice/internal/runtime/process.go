// Package runtime runs the parts of a process and stops them in the order that
// platform/operations.md defines.
package runtime

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"time"

	"golang.org/x/sync/errgroup"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/telemetry"
)

// Server accepts work from the outside: requests, calls or messages.
type Server interface {
	// Serve accepts work until Stop. It returns nil after a Stop. The end of ctx
	// cancels the accepted work.
	Serve(ctx context.Context) error
	// Stop stops accepting and waits for the accepted work until ctx ends. Then
	// it returns an error.
	Stop(ctx context.Context) error
}

// Task is a loop that runs until its context ends.
type Task func(ctx context.Context) error

// Closer releases a resource within the deadline of ctx.
type Closer struct {
	Name  string
	Close func(ctx context.Context) error
}

// Process is everything that main starts.
type Process struct {
	Servers   []Server
	Tasks     []Task
	Readiness *telemetry.Readiness
	// OnDrain runs when the process stops being ready. It is optional.
	OnDrain func()
	// Closers run in order. Put the telemetry flush last.
	Closers []Closer
	Budget  config.ShutdownConfig
	Logger  *slog.Logger
}

// Run serves until ctx ends or a part fails, and then stops every part. It
// returns only the failure that ended the process. A slow stop is a warning.
func (p *Process) Run(ctx context.Context) error {
	// The end of ctx starts the shutdown. It must not cancel accepted work.
	detached := context.WithoutCancel(ctx)
	work, cancelWork := context.WithCancel(detached)
	defer cancelWork()
	servers, serving := errgroup.WithContext(work)
	for _, server := range p.Servers {
		servers.Go(func() error { return server.Serve(work) })
	}
	background, stopTasks := context.WithCancel(detached)
	defer stopTasks()
	tasks, running := errgroup.WithContext(background)
	for _, task := range p.Tasks {
		tasks.Go(func() error { return task(running) })
	}
	p.Readiness.Started()
	p.log(ctx, "process started")

	select {
	case <-ctx.Done():
		p.drain(detached)
	case <-serving.Done(): // a server failed
	case <-running.Done(): // a task failed
	}
	p.stopServers(detached, cancelWork)
	stopTasks()
	return p.close(detached, servers, tasks)
}

// drain reports "not ready" and keeps accepting work while the platform removes
// this instance from its load balancers.
func (p *Process) drain(ctx context.Context) {
	p.notReady()
	p.log(ctx, "drain started", slog.String("delay", p.Budget.DrainDelay.String()))
	time.Sleep(p.Budget.DrainDelay)
}

func (p *Process) notReady() {
	p.Readiness.Drain()
	if p.OnDrain != nil {
		p.OnDrain()
	}
}

// stopServers lets the accepted work finish, and cancels what is left at the end
// of the grace period.
func (p *Process) stopServers(ctx context.Context, cancelWork func()) {
	p.notReady()
	ctx, cancel := context.WithTimeout(ctx, p.Budget.Grace)
	defer cancel()
	var stops errgroup.Group
	for _, server := range p.Servers {
		stops.Go(func() error { return server.Stop(ctx) })
	}
	if err := stops.Wait(); err != nil {
		p.warn(ctx, "accepted work cancelled at the end of the grace period", err)
	}
	cancelWork()
}

// close waits for every part and releases the resources in one shared budget. It
// returns the error of a part that failed by itself.
func (p *Process) close(ctx context.Context, parts ...*errgroup.Group) error {
	ctx, cancel := context.WithTimeout(ctx, p.Budget.Close)
	defer cancel()
	failures := make([]error, 0, len(parts))
	for _, part := range parts {
		ended := make(chan error, 1)
		go func() { ended <- part.Wait() }()
		select {
		case err := <-ended:
			failures = append(failures, err)
		case <-ctx.Done():
			p.warn(ctx, "a part did not stop in time", ctx.Err())
		}
	}
	for _, c := range p.Closers {
		if err := c.Close(ctx); err != nil {
			p.warn(ctx, "close failed", fmt.Errorf("%s: %w", c.Name, err))
		}
	}
	p.log(ctx, "process stopped")
	return errors.Join(failures...)
}

func (p *Process) log(ctx context.Context, message string, attrs ...slog.Attr) {
	p.Logger.LogAttrs(ctx, slog.LevelInfo, message, attrs...)
}

func (p *Process) warn(ctx context.Context, message string, err error) {
	p.Logger.LogAttrs(ctx, slog.LevelWarn, message, telemetry.ErrorAttrs(err)...)
}

// Every returns a Task that calls work at each interval. A failed call is
// logged and tried again at the next interval.
func Every(interval time.Duration, name string, work Task, logger *slog.Logger) Task {
	return func(ctx context.Context) error {
		ticker := time.NewTicker(interval)
		defer ticker.Stop()
		for {
			select {
			case <-ctx.Done():
				return nil
			case <-ticker.C:
				if err := work(ctx); err != nil && ctx.Err() == nil {
					logger.LogAttrs(ctx, slog.LevelWarn, "background task failed",
						append(telemetry.ErrorAttrs(err), slog.String("task", name))...)
				}
			}
		}
	}
}
