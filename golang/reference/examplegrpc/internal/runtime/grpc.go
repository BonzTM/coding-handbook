package runtime

import (
	"context"
	"errors"
	"fmt"
	"net"

	"google.golang.org/grpc"
)

// GRPC makes a grpc.Server a Server. endStreams ends the streams that stay open until
// the client leaves, because GracefulStop waits for them.
func GRPC(server *grpc.Server, listener net.Listener, endStreams func()) Server {
	return &grpcServer{server: server, listener: listener, endStreams: endStreams}
}

type grpcServer struct {
	server     *grpc.Server
	listener   net.Listener
	endStreams func()
}

func (s *grpcServer) Serve(context.Context) error {
	if err := s.server.Serve(s.listener); err != nil && !errors.Is(err, grpc.ErrServerStopped) {
		return fmt.Errorf("serve gRPC: %w", err)
	}
	return nil
}

// Stop waits for the accepted calls. GracefulStop has no deadline, so at the end
// of ctx a hard stop cancels the calls that are left.
func (s *grpcServer) Stop(ctx context.Context) error {
	s.endStreams()
	done := make(chan struct{})
	go func() {
		s.server.GracefulStop()
		close(done)
	}()
	select {
	case <-done:
		return nil
	case <-ctx.Done():
		s.server.Stop()
		<-done
		return fmt.Errorf("stop gRPC: %w", ctx.Err())
	}
}
