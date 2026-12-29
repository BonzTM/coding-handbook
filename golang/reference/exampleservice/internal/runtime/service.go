// Package runtime runs an HTTP service and stops it in the order that
// platform/operations.md defines.
package runtime

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"time"

	"golang.org/x/sync/errgroup"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/telemetry"
)

// Task is a loop that runs until its context ends.
type Task func(ctx context.Context) error

// Closer releases a resource within the deadline of ctx.
type Closer struct {
	Name  string
	Close func(ctx context.Context) error
}

// Service is a server with its background tasks and resources.
type Service struct {
	Server    *http.Server
	Listener  net.Listener
	Readiness *telemetry.Readiness
	Tasks     []Task
	// Closers run in order. Put the telemetry flush last.
	Closers []Closer
	Budget  config.ShutdownConfig
	Logger  *slog.Logger
}

// Run serves until ctx ends or a part fails, and then stops every part. It
// returns only the failure that ended the service. A slow stop is a warning.
func (s *Service) Run(ctx context.Context) error {
	// The end of ctx starts the shutdown. It must not cancel accepted requests.
	detached := context.WithoutCancel(ctx)
	requests, cancelRequests := context.WithCancel(detached)
	defer cancelRequests()
	s.Server.BaseContext = func(net.Listener) context.Context { return requests }

	taskCtx, stopTasks := context.WithCancel(detached)
	defer stopTasks()
	tasks, taskCtx := errgroup.WithContext(taskCtx)
	for _, task := range s.Tasks {
		tasks.Go(func() error { return task(taskCtx) })
	}
	served := make(chan error, 1)
	go func() { served <- s.Server.Serve(s.Listener) }()
	s.Readiness.Started()
	s.log(ctx, "service started", slog.String("address", s.Listener.Addr().String()))

	var failure error
	select {
	case <-ctx.Done():
		s.drain(detached)
	case err := <-served:
		failure = fmt.Errorf("serve: %w", err)
	case <-taskCtx.Done():
		failure = errors.New("a background task stopped")
	}
	s.finishRequests(detached, cancelRequests)
	stopTasks()
	return errors.Join(failure, s.close(detached, tasks))
}

// drain reports "not ready" and keeps serving while the platform removes this
// instance from its load balancers.
func (s *Service) drain(ctx context.Context) {
	s.Readiness.Drain()
	s.log(ctx, "drain started", slog.String("delay", s.Budget.DrainDelay.String()))
	time.Sleep(s.Budget.DrainDelay)
}

func (s *Service) finishRequests(ctx context.Context, cancelRequests func()) {
	s.Readiness.Drain()
	ctx, cancel := context.WithTimeout(ctx, s.Budget.Grace)
	defer cancel()
	if err := s.Server.Shutdown(ctx); err != nil {
		s.warn(ctx, "requests cancelled at the end of the grace period", err)
		cancelRequests()
		if err := s.Server.Close(); err != nil {
			s.warn(ctx, "listener close failed", err)
		}
	}
}

// close waits for the tasks and releases the resources in one shared budget. It
// returns the error of a task that failed by itself.
func (s *Service) close(ctx context.Context, tasks *errgroup.Group) error {
	ctx, cancel := context.WithTimeout(ctx, s.Budget.Close)
	defer cancel()

	stopped := make(chan error, 1)
	go func() { stopped <- tasks.Wait() }()
	var failure error
	select {
	case failure = <-stopped:
	case <-ctx.Done():
		s.warn(ctx, "background tasks did not stop in time", ctx.Err())
	}
	for _, c := range s.Closers {
		if err := c.Close(ctx); err != nil {
			s.warn(ctx, "close failed", fmt.Errorf("%s: %w", c.Name, err))
		}
	}
	s.log(ctx, "service stopped")
	return failure
}

func (s *Service) log(ctx context.Context, message string, attrs ...slog.Attr) {
	s.Logger.LogAttrs(ctx, slog.LevelInfo, message, attrs...)
}

func (s *Service) warn(ctx context.Context, message string, err error) {
	s.Logger.LogAttrs(ctx, slog.LevelWarn, message, telemetry.ErrorAttrs(err)...)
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
