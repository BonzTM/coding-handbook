package runtime

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"
)

// HTTP makes an http.Server a Server.
func HTTP(server *http.Server, listener net.Listener) Server {
	return &httpServer{server: server, listener: listener}
}

type httpServer struct {
	server   *http.Server
	listener net.Listener
}

func (s *httpServer) Serve(ctx context.Context) error {
	s.server.BaseContext = func(net.Listener) context.Context { return ctx }
	if err := s.server.Serve(s.listener); !errors.Is(err, http.ErrServerClosed) {
		return fmt.Errorf("serve HTTP: %w", err)
	}
	return nil
}

func (s *httpServer) Stop(ctx context.Context) error {
	if err := s.server.Shutdown(ctx); err != nil {
		return fmt.Errorf("stop HTTP: %w", errors.Join(err, s.server.Close()))
	}
	return nil
}
