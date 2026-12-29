// Package db is the PostgreSQL storage. It implements the interfaces of core
// and owns the SQL, the migrations and the mapping of driver errors.
package db

import (
	"context"
	"database/sql"
	"errors"
	"maps"
	"strconv"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/stdlib"

	"github.com/example/exampleservice/internal/config"
)

const (
	pingTimeout = 5 * time.Second
	// migrationLockTimeout stops a migration that waits for a table lock. While
	// it waits, every later query on the table waits behind it.
	migrationLockTimeout = 5 * time.Second
)

// Open returns a pool for the service. PostgreSQL stops a statement at the
// request deadline, so a slow query cannot hold a connection after its request.
func Open(ctx context.Context, cfg config.DatabaseConfig, statementTimeout time.Duration) (*sql.DB, error) {
	return open(ctx, cfg, map[string]string{
		"statement_timeout":                   millis(statementTimeout),
		"idle_in_transaction_session_timeout": millis(statementTimeout),
	})
}

// OpenForMigration returns a pool for Migrate. A migration can run for a long
// time, but it must not wait long for a lock.
func OpenForMigration(ctx context.Context, cfg config.DatabaseConfig) (*sql.DB, error) {
	return open(ctx, cfg, map[string]string{"lock_timeout": millis(migrationLockTimeout)})
}

// Check asks whether the database answers. It has a connection of its own. With the
// pool of the requests, a busy instance would not be ready, and under load all
// instances would fail together.
type Check struct{ pool *sql.DB }

// OpenCheck returns a Check. Its connection does not expire, because a full server
// refuses a new one.
func OpenCheck(ctx context.Context, cfg config.DatabaseConfig) (*Check, error) {
	cfg.MaxOpenConns, cfg.MaxIdleConns, cfg.ConnMaxLifetime, cfg.ConnMaxIdleTime = 1, 1, 0, 0
	pool, err := open(ctx, cfg, nil)
	if err != nil {
		return nil, err
	}
	return &Check{pool: pool}, nil
}

// Ping returns an error while the database does not answer.
func (c *Check) Ping(ctx context.Context) error {
	if err := c.pool.PingContext(ctx); err != nil {
		return failed("ping the database", err)
	}
	return nil
}

// Close closes the connection.
func (c *Check) Close() error {
	if err := c.pool.Close(); err != nil {
		return failed("close the check connection", err)
	}
	return nil
}

func open(ctx context.Context, cfg config.DatabaseConfig, params map[string]string) (*sql.DB, error) {
	conn, err := pgx.ParseConfig(cfg.URL)
	if err != nil {
		return nil, errors.New("DATABASE_URL is not valid") // the text of the driver quotes the URL
	}
	maps.Copy(conn.RuntimeParams, params)
	pool := stdlib.OpenDB(*conn)
	pool.SetMaxOpenConns(cfg.MaxOpenConns)
	pool.SetMaxIdleConns(cfg.MaxIdleConns)
	pool.SetConnMaxLifetime(cfg.ConnMaxLifetime)
	pool.SetConnMaxIdleTime(cfg.ConnMaxIdleTime)

	ctx, cancel := context.WithTimeout(ctx, pingTimeout)
	defer cancel()
	if err := pool.PingContext(ctx); err != nil {
		_ = pool.Close() // the ping error is the one to report
		return nil, failed("connect to the database", err)
	}
	return pool, nil
}

func millis(d time.Duration) string { return strconv.FormatInt(d.Milliseconds(), 10) }
