//go:build integration

package db_test

import (
	"context"
	"net"
	"net/url"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/telemetry"
)

func openCheck(t *testing.T, cfg config.DatabaseConfig) *db.Check {
	t.Helper()
	check, err := db.OpenCheck(t.Context(), cfg)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = check.Close() }) // the test can have cut the connection
	return check
}

// proxy stands between one test and the server, so the test can stop its database.
type proxy struct {
	listener net.Listener
	target   string
	silent   atomic.Bool // drop everything and keep the connections open

	mu    sync.Mutex
	conns []net.Conn
	loops sync.WaitGroup
}

func newProxy(t *testing.T, target string) *proxy {
	t.Helper()
	listener, err := (&net.ListenConfig{}).Listen(t.Context(), "tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	p := &proxy{listener: listener, target: target}
	p.loops.Go(p.accept)
	t.Cleanup(p.loops.Wait)
	t.Cleanup(p.cut)
	return p
}

func (p *proxy) accept() {
	for {
		client, err := p.listener.Accept()
		if err != nil {
			return
		}
		server, err := (&net.Dialer{Timeout: time.Second}).DialContext(context.Background(), "tcp", p.target)
		if err != nil {
			_ = client.Close()
			continue
		}
		p.mu.Lock()
		p.conns = append(p.conns, client, server)
		p.mu.Unlock()
		p.loops.Go(func() { p.copy(server, client) })
		p.loops.Go(func() { p.copy(client, server) })
	}
}

func (p *proxy) copy(to, from net.Conn) {
	defer func() {
		_ = to.Close()
		_ = from.Close()
	}()
	buffer := make([]byte, 4096)
	for {
		n, err := from.Read(buffer)
		if err != nil {
			return
		}
		if p.silent.Load() {
			continue
		}
		if _, err := to.Write(buffer[:n]); err != nil {
			return
		}
	}
}

// cut refuses new connections and closes the others.
func (p *proxy) cut() {
	_ = p.listener.Close()
	p.mu.Lock()
	defer p.mu.Unlock()
	for _, conn := range p.conns {
		_ = conn.Close()
	}
}

// A check on the pool of the requests fails the first half, and all busy instances
// then leave the load balancer together. A check that skips a full pool fails the
// second half.
func TestReadinessWithAFullPool(t *testing.T) {
	for name, stop := range map[string]func(*proxy){
		"refused": (*proxy).cut,
		"silent":  func(p *proxy) { p.silent.Store(true) },
	} {
		t.Run(name, func(t *testing.T) {
			cfg := newDatabase(t).app
			address, err := url.Parse(cfg.URL)
			if err != nil {
				t.Fatal(err)
			}
			p := newProxy(t, address.Host)
			address.Host = p.listener.Addr().String()
			cfg.URL = address.String()
			pool, err := db.Open(t.Context(), cfg, statementTimeout)
			if err != nil {
				t.Fatal(err)
			}
			defer func() { _ = pool.Close() }()
			readiness := telemetry.NewReadiness(openCheck(t, cfg).Ping)
			readiness.Started()
			for range cfg.MaxOpenConns {
				conn, err := pool.Conn(t.Context())
				if err != nil {
					t.Fatal(err)
				}
				defer func() { _ = conn.Close() }()
			}
			defer p.cut() // the connections above close at once

			if !readiness.Ready(t.Context()) {
				t.Fatal("a full pool: not ready")
			}
			stop(p)
			for end := time.Now().Add(10 * time.Second); readiness.Ready(t.Context()); time.Sleep(50 * time.Millisecond) {
				if time.Now().After(end) {
					t.Fatal("no database: still ready")
				}
			}
			if used := pool.Stats().InUse; used != cfg.MaxOpenConns {
				t.Errorf("%d connections in use, want a full pool", used)
			}
		})
	}
}
