// Package db is the PostgreSQL storage. It implements the interfaces of core
// and owns the SQL, the migrations and the mapping of driver errors.
package db

import (
	"context"
	"database/sql"
	"fmt"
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

func open(ctx context.Context, cfg config.DatabaseConfig, params map[string]string) (*sql.DB, error) {
	conn, err := pgx.ParseConfig(cfg.URL)
	if err != nil {
		// The driver removes the password from this error.
		return nil, fmt.Errorf("parse DATABASE_URL: %w", err)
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
		return nil, fmt.Errorf("connect to the database: %w", err)
	}
	return pool, nil
}

func millis(d time.Duration) string { return strconv.FormatInt(d.Milliseconds(), 10) }
