//go:build boundaryprobe

// Package boundaryprobe breaks the import rule of its parent on purpose. The
// build tag keeps it out of every build. `make boundary-check` expects one
// finding for each import.
package boundaryprobe

import (
	_ "net/http"

	_ "github.com/nats-io/nats.go"

	_ "github.com/example/exampleworker/internal/broker"
	_ "github.com/example/exampleworker/internal/runtime"
	_ "github.com/example/exampleworker/internal/testutil"
)
