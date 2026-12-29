package db

import (
	"context"
	"database/sql"
	"errors"
	"fmt"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/metric"

	"github.com/example/exampleworker/internal/db/sqlcgen"
)

// ObservePool publishes the state of the pool. A growing wait time shows a pool
// that is too small before requests start to time out.
func ObservePool(meters metric.MeterProvider, pool *sql.DB) error {
	meter := meters.Meter("github.com/example/exampleworker/internal/db")
	connections, err1 := meter.Int64ObservableUpDownCounter("db.client.connection.count", metric.WithUnit("{connection}"))
	limit, err2 := meter.Int64ObservableUpDownCounter("db.client.connection.max", metric.WithUnit("{connection}"))
	waits, err3 := meter.Int64ObservableCounter("db.pool.waits", metric.WithUnit("{wait}"))
	waitTime, err4 := meter.Float64ObservableCounter("db.pool.wait_time", metric.WithUnit("s"))
	if err := errors.Join(err1, err2, err3, err4); err != nil {
		return fmt.Errorf("create the pool metrics: %w", err)
	}

	name := attribute.String("db.client.connection.pool.name", "main")
	used := metric.WithAttributes(name, attribute.String("db.client.connection.state", "used"))
	idle := metric.WithAttributes(name, attribute.String("db.client.connection.state", "idle"))
	_, err := meter.RegisterCallback(func(_ context.Context, o metric.Observer) error {
		stats := pool.Stats()
		o.ObserveInt64(connections, int64(stats.InUse), used)
		o.ObserveInt64(connections, int64(stats.Idle), idle)
		o.ObserveInt64(limit, int64(stats.MaxOpenConnections), metric.WithAttributes(name))
		o.ObserveInt64(waits, stats.WaitCount, metric.WithAttributes(name))
		o.ObserveFloat64(waitTime, stats.WaitDuration.Seconds(), metric.WithAttributes(name))
		return nil
	}, connections, limit, waits, waitTime)
	if err != nil {
		return fmt.Errorf("register the pool metrics: %w", err)
	}
	return nil
}

// ObserveBacklog publishes the dead-letter count and the age of the oldest
// unsent event. Alert on both.
func (p *Postgres) ObserveBacklog(meters metric.MeterProvider) error {
	meter := meters.Meter("github.com/example/exampleworker/internal/db")
	letters, err1 := meter.Int64ObservableGauge("catalog.dead_letter.count", metric.WithUnit("{message}"))
	age, err2 := meter.Float64ObservableGauge("catalog.outbox.age", metric.WithUnit("s"))
	if err := errors.Join(err1, err2); err != nil {
		return fmt.Errorf("create the backlog metrics: %w", err)
	}
	_, err := meter.RegisterCallback(func(ctx context.Context, o metric.Observer) error {
		backlog, err := sqlcgen.New(p.pool).Backlog(ctx)
		if err != nil {
			return fmt.Errorf("read the backlog: %w", err)
		}
		o.ObserveInt64(letters, backlog.DeadLetters)
		o.ObserveFloat64(age, backlog.OutboxAgeSeconds)
		return nil
	}, letters, age)
	if err != nil {
		return fmt.Errorf("register the backlog metrics: %w", err)
	}
	return nil
}
