package core_test

import (
	"context"
	"errors"
	"testing"

	"github.com/example/exampleworker/internal/core"
)

type fakeTx struct {
	stale  bool
	facts  []core.Fact
	putErr error
}

func (f *fakeTx) PutEntry(context.Context, core.Change) (bool, error) { return !f.stale, f.putErr }

func (f *fakeTx) Announce(_ context.Context, fact core.Fact) error {
	f.facts = append(f.facts, fact)
	return nil
}

func TestApply(t *testing.T) {
	down := errors.New("database down")
	for name, tc := range map[string]struct {
		tx     *fakeTx
		change core.Change
		want   error
		facts  int
	}{
		"created":            {&fakeTx{}, core.Change{Name: "a"}, nil, 1},
		"deleted has a name": {&fakeTx{}, core.Change{Deleted: true}, nil, 1},
		"older change":       {&fakeTx{stale: true}, core.Change{Name: "a"}, nil, 0},
		"blank name":         {&fakeTx{}, core.Change{Name: "  "}, core.ErrRejected, 0},
		"storage failure":    {&fakeTx{putErr: down}, core.Change{Name: "a"}, down, 0},
	} {
		t.Run(name, func(t *testing.T) {
			if err := core.Apply(t.Context(), tc.tx, tc.change); !errors.Is(err, tc.want) {
				t.Errorf("Apply() = %v, want %v", err, tc.want)
			}
			if len(tc.tx.facts) != tc.facts {
				t.Errorf("announced %v, want %d facts", tc.tx.facts, tc.facts)
			}
		})
	}
}
