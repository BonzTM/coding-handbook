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
	_ "github.com/pressly/goose/v3"

	_ "github.com/example/exampleservice/internal/api/http"
	_ "github.com/example/exampleservice/internal/auth"
	_ "github.com/example/exampleservice/internal/config"
	_ "github.com/example/exampleservice/internal/db"
	_ "github.com/example/exampleservice/internal/runtime"
	_ "github.com/example/exampleservice/internal/telemetry"
	_ "github.com/example/exampleservice/internal/testutil"
)
