// Package testutil holds helpers that several test packages use. Production
// code must not import it.
package testutil

import (
	"bytes"
	"encoding/json/v2"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"
)

// Clock is a time source that moves only when a test moves it.
type Clock struct {
	mu  sync.Mutex
	now time.Time
}

// NewClock returns a clock that stands at a fixed time.
func NewClock() *Clock {
	return &Clock{now: time.Date(2026, time.January, 2, 3, 4, 5, 0, time.UTC)}
}

// Now returns the time of the clock.
func (c *Clock) Now() time.Time {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.now
}

// Advance moves the clock.
func (c *Clock) Advance(d time.Duration) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.now = c.now.Add(d)
}

// Lines is a writer that keeps JSON log lines. It is safe for concurrent use.
type Lines struct {
	mu  sync.Mutex
	buf bytes.Buffer
}

func (l *Lines) Write(p []byte) (int, error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	return l.buf.Write(p) //nolint:wrapcheck // a buffer never fails
}

// Records parses every line. It fails the test on a line that is not JSON.
func (l *Lines) Records(t *testing.T) []map[string]any {
	t.Helper()
	l.mu.Lock()
	defer l.mu.Unlock()
	var records []map[string]any
	for line := range strings.Lines(l.buf.String()) {
		var record map[string]any
		if err := json.Unmarshal([]byte(line), &record); err != nil {
			t.Fatalf("log line %q: %v", line, err)
		}
		records = append(records, record)
	}
	return records
}

// Find returns the records with the message.
func (l *Lines) Find(t *testing.T, message string) []map[string]any {
	t.Helper()
	return slices.DeleteFunc(l.Records(t), func(r map[string]any) bool { return r["message"] != message })
}

// Fixture reads a shared example from testdata/platform-fixtures of the module.
func Fixture(t *testing.T, name string) []byte {
	t.Helper()
	dir, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	for ; dir != filepath.Dir(dir); dir = filepath.Dir(dir) {
		raw, err := os.ReadFile(filepath.Join(dir, "testdata", "platform-fixtures", name))
		if err == nil {
			return raw
		}
	}
	t.Fatalf("fixture %s not found", name)
	return nil
}

// SameShape compares the member names and JSON types of got with a fixture. It
// does not compare values. It does not look inside the members in opaque.
func SameShape(t *testing.T, got []byte, fixture string, opaque ...string) {
	t.Helper()
	var actual, expected any
	if err := json.Unmarshal(got, &actual); err != nil {
		t.Fatalf("not JSON: %v\n%s", err, got)
	}
	if err := json.Unmarshal(Fixture(t, fixture), &expected); err != nil {
		t.Fatal(err)
	}
	for _, difference := range compare("", actual, expected, opaque) {
		t.Errorf("%s: %s\ngot: %s", fixture, difference, got)
	}
}

func compare(path string, got, want any, opaque []string) []string {
	if slices.Contains(opaque, path) {
		return nil
	}
	if fmt.Sprintf("%T", got) != fmt.Sprintf("%T", want) {
		return []string{fmt.Sprintf("%q has type %T, want %T", path, got, want)}
	}
	var differences []string
	switch want := want.(type) {
	case map[string]any:
		got := got.(map[string]any) //nolint:errcheck,forcetypeassert // the types are equal
		for name := range got {
			if _, ok := want[name]; !ok {
				differences = append(differences, fmt.Sprintf("unexpected member %q", path+name))
			}
		}
		for name, value := range want {
			if _, ok := got[name]; !ok {
				differences = append(differences, fmt.Sprintf("missing member %q", path+name))
				continue
			}
			differences = append(differences, compare(path+name, got[name], value, opaque)...)
		}
	case []any:
		got := got.([]any) //nolint:errcheck,forcetypeassert // the types are equal
		if len(got) > 0 && len(want) > 0 {
			return compare(path+".", got[0], want[0], opaque)
		}
	}
	return differences
}
