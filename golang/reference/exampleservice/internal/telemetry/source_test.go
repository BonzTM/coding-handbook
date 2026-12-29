package telemetry_test

import (
	"net/netip"
	"testing"

	"github.com/example/exampleservice/internal/telemetry"
)

func TestClientAddress(t *testing.T) {
	trusted := []netip.Prefix{netip.MustParsePrefix("10.0.0.0/8"), netip.MustParsePrefix("fd00::/8")}
	for name, tc := range map[string]struct {
		peer      string
		forwarded []string
		want      string
	}{
		"direct client":                 {"203.0.113.9:4711", nil, "203.0.113.9"},
		"direct client forges a header": {"203.0.113.9:4711", []string{"198.51.100.1"}, "203.0.113.9"},
		"one proxy":                     {"10.0.0.1:80", []string{"203.0.113.9"}, "203.0.113.9"},
		"two proxies":                   {"10.0.0.1:80", []string{"203.0.113.9, 10.0.0.2"}, "203.0.113.9"},
		"two headers":                   {"10.0.0.1:80", []string{"203.0.113.9", "10.0.0.2"}, "203.0.113.9"},
		"client forges a hop":           {"10.0.0.1:80", []string{"198.51.100.1, 203.0.113.9"}, "203.0.113.9"},
		"proxy sends no header":         {"10.0.0.1:80", nil, "10.0.0.1"},
		"not an address":                {"10.0.0.1:80", []string{"unknown"}, "10.0.0.1"},
		"mapped address":                {"[::ffff:10.0.0.1]:80", []string{"2001:db8::1"}, "2001:db8::1"},
		"in-memory connection":          {"bufconn", nil, "bufconn"},
	} {
		if got := telemetry.ClientAddress(tc.peer, tc.forwarded, trusted); got != tc.want {
			t.Errorf("%s: ClientAddress() = %q, want %q", name, got, tc.want)
		}
	}
}
