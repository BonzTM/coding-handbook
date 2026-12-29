// Command examplegrpc is the gRPC service. It has two modes:
//
//	examplegrpc               serve
//	examplegrpc -healthcheck  exit 0 if the local service is alive
package main

import (
	"cmp"
	"context"
	"flag"
	"fmt"
	"io"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
	"uuid"

	"golang.org/x/net/netutil"

	grpcapi "github.com/example/examplegrpc/internal/api/grpc"
	"github.com/example/examplegrpc/internal/auth"
	"github.com/example/examplegrpc/internal/config"
	"github.com/example/examplegrpc/internal/core"
	"github.com/example/examplegrpc/internal/db"
	"github.com/example/examplegrpc/internal/runtime"
	"github.com/example/examplegrpc/internal/telemetry"
)

const (
	name               = "examplegrpc"
	healthcheckTimeout = 2 * time.Second
	readHeaderTimeout  = 5 * time.Second
	usageError         = 2
)

// The release build sets both: -ldflags "-X main.version=v1.2.3 -X main.commit=...".
var (
	version = "dev"
	commit  = "unknown"
)

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	// After the first signal, restore the default, so a second signal kills the
	// process while it drains.
	context.AfterFunc(ctx, stop)
	os.Exit(run(ctx, os.Args[1:], os.Stdout))
}

// run selects the mode and returns the exit code. It logs the final error once.
func run(ctx context.Context, args []string, stdout io.Writer) int {
	flags := flag.NewFlagSet(name, flag.ContinueOnError)
	healthMode := flags.Bool("healthcheck", false, "check the local service and exit")
	if err := flags.Parse(args); err != nil {
		return usageError
	}
	mode := serve
	if *healthMode {
		mode = healthcheck
	}
	id := telemetry.Identity{
		Service:     cmp.Or(os.Getenv("OTEL_SERVICE_NAME"), name),
		Version:     version,
		Environment: config.Environment(),
	}
	if err := mode(ctx, stdout, id); err != nil {
		telemetry.NewLogger(stdout, id, slog.LevelInfo).
			LogAttrs(ctx, slog.LevelError, "process failed", telemetry.ErrorAttrs(err)...)
		return 1
	}
	return 0
}

// healthcheck lets a container without a shell check itself.
func healthcheck(ctx context.Context, _ io.Writer, _ telemetry.Identity) error {
	ctx, cancel := context.WithTimeout(ctx, healthcheckTimeout)
	defer cancel()
	port, err := config.Port()
	if err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, fmt.Sprintf("http://127.0.0.1:%d/livez", port), http.NoBody)
	if err != nil {
		return fmt.Errorf("build the health request: %w", err)
	}
	resp, err := (&http.Client{}).Do(req)
	if err != nil {
		return fmt.Errorf("call the service: %w", err)
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("the service answered %d", resp.StatusCode)
	}
	return nil
}

func serve(ctx context.Context, stdout io.Writer, id telemetry.Identity) error {
	cfg, err := config.Load()
	if err != nil {
		return err
	}
	logger := telemetry.NewLogger(stdout, id, cfg.LogLevel)
	logger.LogAttrs(ctx, slog.LevelInfo, "process starts", slog.String("commit", commit))
	signals, err := telemetry.Start(ctx, id, logger)
	if err != nil {
		return err
	}
	process := &runtime.Process{
		Budget: cfg.Shutdown, Logger: logger,
		Closers: []runtime.Closer{{Name: "telemetry", Close: signals.Shutdown}},
	}
	deps := grpcapi.Deps{
		Widgets: core.NewService(&db.Memory{}, time.Now, func() string { return uuid.NewV7().String() }),
		Logger:  logger, Audit: telemetry.NewAuditLogger(stdout, id), Tracer: signals.Tracer, Meter: signals.Meter,
	}
	var checks []telemetry.Check
	if cfg.Auth.Enabled {
		verifier := auth.NewVerifier(cfg.Auth, &http.Client{}, time.Now, logger)
		deps.Verifier = verifier
		checks = append(checks, verifier.Ready)
		process.Tasks = append(process.Tasks, verifier.Run)
	} else {
		logger.LogAttrs(ctx, slog.LevelWarn, "authentication is off; every call runs as the development caller")
	}
	process.Readiness = telemetry.NewReadiness(checks...)
	deps.Readiness = process.Readiness
	if err := listen(ctx, cfg, deps, process); err != nil {
		return err
	}
	return process.Run(ctx)
}

// listen opens both ports and adds the servers to the process.
func listen(ctx context.Context, cfg config.Config, deps grpcapi.Deps, process *runtime.Process) error {
	server, health, err := grpcapi.New(cfg.GRPC, deps)
	if err != nil {
		return err
	}
	process.OnDrain = health.Shutdown
	process.Tasks = append(process.Tasks, health.Run)
	var sockets net.ListenConfig
	calls, err := sockets.Listen(ctx, "tcp", cfg.GRPC.Addr)
	if err != nil {
		return fmt.Errorf("listen for gRPC: %w", err)
	}
	probes, err := sockets.Listen(ctx, "tcp", cfg.ProbeAddr)
	if err != nil {
		return fmt.Errorf("listen for probes: %w", err)
	}
	process.Servers = []runtime.Server{
		runtime.GRPC(server, netutil.LimitListener(calls, cfg.GRPC.MaxConnections), health.EndWatches),
		runtime.HTTP(&http.Server{Handler: runtime.Probes(process.Readiness), ReadHeaderTimeout: readHeaderTimeout}, probes),
	}
	return nil
}
