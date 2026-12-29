//go:build boundaryprobe

package core

// This file breaks the import rule on purpose. The build tag keeps it out of
// every build. `make boundary-check` lints it and expects a depguard finding.

import (
	_ "database/sql"
	_ "net/http"
)
