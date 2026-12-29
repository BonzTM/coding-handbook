package telemetry

import (
	"context"
	"sync"
	"sync/atomic"
	"time"
)

const (
	checkTimeout  = time.Second
	checkCacheTTL = 2 * time.Second
)

// Check returns an error while a dependency that every request needs is down.
type Check func(ctx context.Context) error

// Readiness answers /readyz. It is not ready before Started, after Drain and
// while a check fails. It caches the check result briefly, so frequent probes
// do not load the dependency.
type Readiness struct {
	checks   []Check
	started  atomic.Bool
	draining atomic.Bool

	mu        sync.Mutex
	checkedAt time.Time
	healthy   bool
}

// NewReadiness returns a Readiness that is not ready.
func NewReadiness(checks ...Check) *Readiness { return &Readiness{checks: checks} }

// Started allows Ready to return true.
func (r *Readiness) Started() { r.started.Store(true) }

// Drain makes Ready return false for the rest of the process.
func (r *Readiness) Drain() { r.draining.Store(true) }

// Ready reports whether the process can serve requests now.
func (r *Readiness) Ready(ctx context.Context) bool {
	if !r.started.Load() || r.draining.Load() {
		return false
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if !r.checkedAt.IsZero() && time.Since(r.checkedAt) < checkCacheTTL {
		return r.healthy
	}
	r.healthy = r.runChecks(ctx)
	r.checkedAt = time.Now()
	return r.healthy
}

func (r *Readiness) runChecks(ctx context.Context) bool {
	// A probe that disconnects must not store a false failure.
	ctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), checkTimeout)
	defer cancel()
	for _, check := range r.checks {
		if check(ctx) != nil {
			return false
		}
	}
	return true
}
