//go:build boundaryprobe

// Package boundaryprobe breaks the import rule of its parent on purpose. The
// build tag keeps it out of every build. `make boundary-check` expects one
// finding for each import.
package boundaryprobe

import (
	_ "database/sql"
	_ "database/sql/driver"
	_ "net/http"

	_ "github.com/jackc/pgx/v5"
	_ "github.com/nats-io/nats.go"
	_ "github.com/pressly/goose/v3"

	_ "github.com/example/exampleworker/internal/broker"
	_ "github.com/example/exampleworker/internal/config"
	_ "github.com/example/exampleworker/internal/db"
	_ "github.com/example/exampleworker/internal/events"
	_ "github.com/example/exampleworker/internal/messaging"
	_ "github.com/example/exampleworker/internal/runtime"
	_ "github.com/example/exampleworker/internal/telemetry"
	_ "github.com/example/exampleworker/internal/testutil"
)
