// Command exampleservice is the HTTP service. It has three modes:
//
//	exampleservice               serve
//	exampleservice -migrate      apply the migrations and exit
//	exampleservice -healthcheck  exit 0 if the local service is alive
package main

import (
	"cmp"
	"context"
	"errors"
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

	httpapi "github.com/example/exampleservice/internal/api/http"
	"github.com/example/exampleservice/internal/auth"
	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/runtime"
	"github.com/example/exampleservice/internal/telemetry"
)

const (
	name               = "exampleservice"
	purgeInterval      = time.Hour
	healthcheckTimeout = 2 * time.Second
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
	migrateMode := flags.Bool("migrate", false, "apply the migrations and exit")
	healthMode := flags.Bool("healthcheck", false, "check the local service and exit")
	if err := flags.Parse(args); err != nil {
		return usageError
	}

	mode := serve
	switch {
	case *healthMode:
		mode = healthcheck
	case *migrateMode:
		mode = migrate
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

func migrate(ctx context.Context, stdout io.Writer, id telemetry.Identity) error {
	cfg, err := config.LoadMigration()
	if err != nil {
		return err
	}
	pool, err := db.OpenForMigration(ctx, cfg.Database)
	if err != nil {
		return err
	}
	defer func() { _ = pool.Close() }()
	if err := db.Migrate(ctx, pool); err != nil {
		return err
	}
	telemetry.NewLogger(stdout, id, cfg.LogLevel).LogAttrs(ctx, slog.LevelInfo, "migrations applied")
	return nil
}

// healthcheck lets a container without a shell check itself.
func healthcheck(ctx context.Context, _ io.Writer, _ telemetry.Identity) error {
	ctx, cancel := context.WithTimeout(ctx, healthcheckTimeout)
	defer cancel()
	port, err := config.Port()
	if err != nil {
		return err
	}
	url := fmt.Sprintf("http://127.0.0.1:%d/livez", port)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, http.NoBody)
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

// app collects the parts of the service while serve wires them.
type app struct {
	cfg     config.Config
	logger  *slog.Logger
	signals *telemetry.Providers
	process runtime.Process
	deps    httpapi.Deps
	checks  []telemetry.Check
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
	a := &app{cfg: cfg, logger: logger, signals: signals}
	a.process = runtime.Process{Budget: cfg.Shutdown, Logger: logger}
	a.deps = httpapi.Deps{
		Logger: logger, Audit: telemetry.NewAuditLogger(stdout, id), Tracer: signals.Tracer, Meter: signals.Meter,
	}
	if err := a.addStore(ctx); err != nil {
		return err
	}
	a.addAuth(ctx)
	a.process.Closers = append(a.process.Closers, runtime.Closer{Name: "telemetry", Close: signals.Shutdown})
	if err := a.listen(ctx); err != nil {
		return err
	}
	return a.process.Run(ctx)
}

// addStore connects PostgreSQL. Without DATABASE_URL, which config allows only
// in development and test, it uses the memory store.
func (a *app) addStore(ctx context.Context) error {
	if a.cfg.Database.URL == "" {
		memory := db.NewMemory(time.Now)
		a.useStore(memory, memory)
		a.logger.LogAttrs(ctx, slog.LevelWarn, "DATABASE_URL is not set; data stays in memory")
		return nil
	}
	pool, err := db.Open(ctx, a.cfg.Database, a.cfg.HTTP.RequestTimeout)
	if err != nil {
		return err
	}
	check, err := db.OpenCheck(ctx, a.cfg.Database)
	if err != nil {
		return errors.Join(err, pool.Close())
	}
	if err := db.ObservePool(a.signals.Meter, pool); err != nil {
		return errors.Join(err, pool.Close(), check.Close())
	}
	postgres := db.NewPostgres(pool)
	a.useStore(postgres, postgres)
	a.checks = append(a.checks, check.Ping)
	a.process.Tasks = append(a.process.Tasks,
		runtime.Every(purgeInterval, "purge idempotency records", postgres.PurgeExpired, a.logger))
	a.process.Closers = append(a.process.Closers,
		runtime.Closer{Name: "database", Close: func(context.Context) error { return errors.Join(pool.Close(), check.Close()) }})
	return nil
}

func (a *app) useStore(reader core.Reader, writes core.IdempotentWrites) {
	a.deps.Widgets = core.NewService(reader, time.Now, func() string { return uuid.NewV7().String() })
	a.deps.Writes = writes
}

func (a *app) addAuth(ctx context.Context) {
	if !a.cfg.Auth.Enabled {
		a.logger.LogAttrs(ctx, slog.LevelWarn, "authentication is off; every request runs as the development caller")
		return
	}
	verifier := auth.NewVerifier(a.cfg.Auth, &http.Client{}, time.Now, a.logger)
	a.deps.Verifier = verifier
	a.checks = append(a.checks, verifier.Ready)
	a.process.Tasks = append(a.process.Tasks, verifier.Run)
}

func (a *app) listen(ctx context.Context) error {
	readiness := telemetry.NewReadiness(a.checks...)
	a.deps.Readiness, a.process.Readiness = readiness, readiness
	server, err := httpapi.New(a.cfg.HTTP, a.deps)
	if err != nil {
		return err
	}
	var listen net.ListenConfig
	listener, err := listen.Listen(ctx, "tcp", a.cfg.HTTP.Addr())
	if err != nil {
		return fmt.Errorf("listen: %w", err)
	}
	a.process.Servers = []runtime.Server{runtime.HTTP(server, listener)}
	return nil
}
