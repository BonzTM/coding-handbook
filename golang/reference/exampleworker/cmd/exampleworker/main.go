// Command exampleworker consumes widget events and keeps a catalog. It has four
// modes:
//
//	exampleworker               consume
//	exampleworker -migrate      apply the migrations, create the stream and exit
//	exampleworker -redrive N    publish up to N dead letters again and exit
//	exampleworker -healthcheck  exit 0 if the local worker is alive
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

	"github.com/example/exampleworker/internal/broker"
	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/db"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/runtime"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	name               = "exampleworker"
	purgeInterval      = time.Hour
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
	migrateMode := flags.Bool("migrate", false, "apply the migrations, create the stream and exit")
	redrive := flags.Int("redrive", 0, "publish up to `N` dead letters again and exit")
	healthMode := flags.Bool("healthcheck", false, "check the local worker and exit")
	if err := flags.Parse(args); err != nil {
		return usageError
	}
	id := telemetry.Identity{
		Service:     cmp.Or(os.Getenv("OTEL_SERVICE_NAME"), name),
		Version:     version,
		Environment: config.Environment(),
	}
	var err error
	switch {
	case *healthMode:
		err = healthcheck(ctx)
	case *migrateMode:
		err = migrate(ctx, stdout, id)
	case *redrive > 0:
		err = redriveDeadLetters(ctx, stdout, id, *redrive)
	default:
		err = consume(ctx, stdout, id)
	}
	if err != nil {
		telemetry.NewLogger(stdout, id, slog.LevelInfo).
			LogAttrs(ctx, slog.LevelError, "process failed", telemetry.ErrorAttrs(err)...)
		return 1
	}
	return 0
}

func migrate(ctx context.Context, stdout io.Writer, id telemetry.Identity) error {
	cfg, err := config.Load(messaging.AttemptTimeout)
	if err != nil {
		return err
	}
	logger := telemetry.NewLogger(stdout, id, cfg.LogLevel)
	pool, err := db.OpenForMigration(ctx, cfg.Database)
	if err != nil {
		return err
	}
	if err = errors.Join(db.Migrate(ctx, pool), pool.Close()); err != nil {
		return err
	}
	queue, err := broker.Connect(cfg.Broker, id.Service, logger)
	if err != nil {
		return err
	}
	if err := errors.Join(queue.Provision(ctx), queue.Close(ctx)); err != nil {
		return err
	}
	logger.LogAttrs(ctx, slog.LevelInfo, "database and stream are ready")
	return nil
}

func redriveDeadLetters(ctx context.Context, stdout io.Writer, id telemetry.Identity, limit int) error {
	cfg, err := config.Load(messaging.AttemptTimeout)
	if err != nil {
		return err
	}
	logger := telemetry.NewLogger(stdout, id, cfg.LogLevel)
	pool, err := db.Open(ctx, cfg.Database, messaging.AttemptTimeout)
	if err != nil {
		return err
	}
	queue, err := broker.Connect(cfg.Broker, id.Service, logger)
	if err != nil {
		return errors.Join(err, pool.Close())
	}
	sent, err := db.NewPostgres(pool, cfg.Broker.Consumer, time.Now).Redrive(ctx, limit, queue.Publish)
	logger.LogAttrs(ctx, slog.LevelInfo, "dead letters published again", slog.Int("count", sent))
	return errors.Join(err, queue.Close(ctx), pool.Close())
}

// healthcheck lets a container without a shell check itself.
func healthcheck(ctx context.Context) error {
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
		return fmt.Errorf("call the worker: %w", err)
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("the worker answered %d", resp.StatusCode)
	}
	return nil
}

func consume(ctx context.Context, stdout io.Writer, id telemetry.Identity) error {
	cfg, err := config.Load(messaging.AttemptTimeout)
	if err != nil {
		return err
	}
	logger := telemetry.NewLogger(stdout, id, cfg.LogLevel)
	logger.LogAttrs(ctx, slog.LevelInfo, "process starts", slog.String("commit", commit))
	signals, err := telemetry.Start(ctx, id, logger)
	if err != nil {
		return err
	}
	pool, err := db.Open(ctx, cfg.Database, messaging.AttemptTimeout)
	if err != nil {
		return err
	}
	check, err := db.OpenCheck(ctx, cfg.Database)
	if err != nil {
		return err
	}
	store := db.NewPostgres(pool, cfg.Broker.Consumer, time.Now)
	queue, err := broker.Connect(cfg.Broker, id.Service, logger)
	if err != nil {
		return err
	}
	if err = errors.Join(queue.Subscribe(ctx), db.ObservePool(signals.Meter, pool), store.ObserveBacklog(signals.Meter), queue.ObserveAge(signals.Meter)); err != nil {
		return err
	}
	relay, err := messaging.NewRelay(store, queue, cfg.RelayInterval, logger, signals.Meter)
	if err != nil {
		return err
	}
	consumer, err := messaging.NewConsumer(messaging.ConsumerDeps{
		Receiver: queue, Inbox: store, DeadLetters: store, Store: check, Workers: cfg.Workers, Logger: logger, Tracer: signals.Tracer, Meter: signals.Meter,
	})
	if err != nil {
		return err
	}
	readiness := telemetry.NewReadiness(check.Ping, queue.Ready, consumer.Ready)
	var sockets net.ListenConfig
	probes, err := sockets.Listen(ctx, "tcp", cfg.ProbeAddr)
	if err != nil {
		return fmt.Errorf("listen for probes: %w", err)
	}
	process := &runtime.Process{
		Budget: cfg.Shutdown, Logger: logger, Readiness: readiness,
		Servers: []runtime.Server{
			consumer,
			runtime.HTTP(&http.Server{Handler: runtime.Probes(readiness), ReadHeaderTimeout: readHeaderTimeout}, probes),
		},
		Tasks: []runtime.Task{
			relay.Run,
			runtime.Every(purgeInterval, "purge the inbox", store.PurgeInbox, logger),
		},
		Closers: []runtime.Closer{
			{Name: "broker", Close: queue.Close},
			{Name: "database", Close: func(context.Context) error { return errors.Join(pool.Close(), check.Close()) }},
			{Name: "telemetry", Close: signals.Shutdown},
		},
	}
	return process.Run(ctx)
}
