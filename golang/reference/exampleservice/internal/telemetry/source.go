package telemetry

import (
	"context"
	"net/netip"
	"strings"
)

type sourceKey struct{}

// WithSource returns a context that carries the client address. Every audit
// record under this context has it.
func WithSource(ctx context.Context, source string) context.Context {
	return context.WithValue(ctx, sourceKey{}, source)
}

func sourceFrom(ctx context.Context) string {
	source, _ := ctx.Value(sourceKey{}).(string) //nolint:errcheck // absent means empty
	return source
}

// ClientAddress returns the address of the client. peer is the address of the
// connection, and forwarded holds the X-Forwarded-For values.
//
// Each proxy appends the address that it saw. The last address that is not a
// trusted proxy is therefore the client. A client can forge everything before
// it. Without a trusted proxy, the function ignores the header.
func ClientAddress(peer string, forwarded []string, trusted []netip.Prefix) string {
	connection, err := netip.ParseAddrPort(peer)
	if err != nil {
		return peer
	}
	client := connection.Addr().Unmap()
	hops := strings.Split(strings.Join(forwarded, ","), ",")
	for len(hops) > 0 && within(client, trusted) {
		hop, err := netip.ParseAddr(strings.TrimSpace(hops[len(hops)-1]))
		if err != nil {
			break
		}
		client, hops = hop.Unmap(), hops[:len(hops)-1]
	}
	return client.String()
}

func within(addr netip.Addr, prefixes []netip.Prefix) bool {
	for _, prefix := range prefixes {
		if prefix.Contains(addr) {
			return true
		}
	}
	return false
}
