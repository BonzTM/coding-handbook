package db

import (
	"context"
	"database/sql"
	"errors"
	"fmt"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/metric"
)

// ObservePool publishes the state of the pool. A growing wait time shows a pool
// that is too small before requests start to time out.
func ObservePool(meters metric.MeterProvider, pool *sql.DB) error {
	meter := meters.Meter("github.com/example/exampleservice/internal/db")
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
