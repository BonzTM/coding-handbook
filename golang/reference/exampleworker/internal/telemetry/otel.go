package telemetry

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"os"

	"go.opentelemetry.io/contrib/instrumentation/runtime"
	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetrichttp"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace/otlptracehttp"
	"go.opentelemetry.io/otel/propagation"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/resource"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	semconv "go.opentelemetry.io/otel/semconv/v1.45.0"
	"golang.org/x/sync/errgroup"
)

// Providers holds the trace and metric pipelines. Pass them to the code that
// records signals.
type Providers struct {
	Tracer *sdktrace.TracerProvider
	Meter  *sdkmetric.MeterProvider
}

// Start builds the pipelines and installs the W3C propagator. The SDK reads the
// standard OTEL_* variables, for example the sampler and the OTLP headers.
//
// Without OTEL_EXPORTER_OTLP_ENDPOINT nothing is exported. The SDK default is an
// endpoint on localhost, which would fail in the background forever.
func Start(ctx context.Context, id Identity, logger *slog.Logger) (*Providers, error) {
	otel.SetTextMapPropagator(propagation.NewCompositeTextMapPropagator(
		propagation.TraceContext{}, propagation.Baggage{},
	))
	otel.SetErrorHandler(otel.ErrorHandlerFunc(func(err error) {
		logger.LogAttrs(context.Background(), slog.LevelWarn, "telemetry export failed", ErrorAttrs(err)...)
	}))

	// WithFromEnv is last, so OTEL_SERVICE_NAME and OTEL_RESOURCE_ATTRIBUTES win.
	res, err := resource.New(ctx,
		resource.WithTelemetrySDK(),
		resource.WithAttributes(
			semconv.ServiceName(id.Service),
			semconv.ServiceVersion(id.Version),
			semconv.DeploymentEnvironmentNameKey.String(id.Environment),
		),
		resource.WithFromEnv(),
	)
	if err != nil {
		return nil, fmt.Errorf("build the telemetry resource: %w", err)
	}

	traces := []sdktrace.TracerProviderOption{sdktrace.WithResource(res)}
	metrics := []sdkmetric.Option{sdkmetric.WithResource(res)}
	if os.Getenv("OTEL_EXPORTER_OTLP_ENDPOINT") == "" {
		traces = append(traces, sdktrace.WithSampler(sdktrace.NeverSample()))
	} else {
		spans, metricReader, err := exporters(ctx)
		if err != nil {
			return nil, err
		}
		traces = append(traces, sdktrace.WithBatcher(WithoutQuery(spans)))
		metrics = append(metrics, sdkmetric.WithReader(metricReader))
	}

	p := &Providers{Tracer: sdktrace.NewTracerProvider(traces...), Meter: sdkmetric.NewMeterProvider(metrics...)}
	if err := runtime.Start(runtime.WithMeterProvider(p.Meter)); err != nil {
		return nil, fmt.Errorf("start the Go runtime metrics: %w", err)
	}
	return p, nil
}

func exporters(ctx context.Context) (sdktrace.SpanExporter, sdkmetric.Reader, error) {
	spans, err := otlptracehttp.New(ctx)
	if err != nil {
		return nil, nil, fmt.Errorf("build the trace exporter: %w", err)
	}
	metrics, err := otlpmetrichttp.New(ctx)
	if err != nil {
		return nil, nil, fmt.Errorf("build the metric exporter: %w", err)
	}
	return spans, sdkmetric.NewPeriodicReader(metrics), nil
}

// Shutdown flushes both pipelines at the same time, so a collector that does
// not answer costs one budget and not two. The deadline of ctx is the budget.
func (p *Providers) Shutdown(ctx context.Context) error {
	var g errgroup.Group
	var traceErr, metricErr error
	g.Go(func() error { traceErr = p.Tracer.Shutdown(ctx); return nil })
	g.Go(func() error { metricErr = p.Meter.Shutdown(ctx); return nil })
	_ = g.Wait() //nolint:errcheck // both functions report through their own variable
	return errors.Join(traceErr, metricErr)
}
