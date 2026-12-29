//! Logs, audit records, traces, and metrics.

mod json;
mod trace;

use std::{backtrace::Backtrace, panic, thread, time::Duration};

use anyhow::Context;
use opentelemetry::{
    KeyValue, global,
    metrics::{Meter, MeterProvider, NoopMeterProvider},
    trace::TracerProvider,
};
use opentelemetry_otlp::{MetricExporter, SpanExporter, WithExportConfig};
use opentelemetry_sdk::{
    Resource,
    metrics::SdkMeterProvider,
    propagation::TraceContextPropagator,
    trace::{Sampler, SdkTracerProvider},
};
use tokio::{sync::oneshot, time::timeout};
use tracing::{Level, Subscriber, error, level_filters::LevelFilter};
use tracing_subscriber::{
    EnvFilter, Layer, Registry,
    filter::{FilterExt, filter_fn},
    fmt,
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
};
use url::Url;

use self::json::JsonLines;
pub(crate) use self::trace::continue_trace;
use crate::config::{Environment, LogFormat, TelemetryConfig};

/// Target of audit records. They bypass the log level, so lowering it never
/// drops evidence.
pub(crate) const AUDIT_TARGET: &str = "audit";

const NOTICES_OFF: &str = "sqlx::postgres::notice=off";

/// Limit of one export, and of the last flush.
const EXPORT_LIMIT: Duration = Duration::from_secs(3);

/// Handle that flushes traces and metrics when the process stops.
#[derive(Debug)]
#[must_use = "call shutdown to flush what is buffered"]
pub(crate) struct Telemetry {
    traces: Option<SdkTracerProvider>,
    metrics: Option<SdkMeterProvider>,
}

/// Installs the process-wide subscriber and the panic hook.
///
/// # Errors
///
/// Fails when an exporter cannot be built or a subscriber is already installed.
pub(crate) fn init(
    config: &TelemetryConfig,
    environment: &Environment,
) -> anyhow::Result<Telemetry> {
    let resource = resource(config, environment);
    let traces = tracer_provider(config, resource.clone())?;
    let spans = traces.as_ref().map(|provider| {
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer(env!("CARGO_PKG_NAME")))
            // Log records do not belong in a trace. They can hold more than a
            // trace store may see.
            .with_filter(filter_fn(|metadata| {
                metadata.is_span() && *metadata.level() <= Level::INFO
            }))
    });
    subscriber(config, environment)?
        .with(spans)
        .try_init()
        .context("install the tracing subscriber")?;
    global::set_text_map_propagator(TraceContextPropagator::new());
    panic::set_hook(Box::new(log_panic));
    let metrics = meter_provider(config, resource)?;
    Ok(Telemetry { traces, metrics })
}

impl Telemetry {
    /// Returns the source of this service's instruments. Without a collector,
    /// they record nothing. The SDK would log an error for some of them.
    pub(crate) fn meter(&self) -> Meter {
        let name = env!("CARGO_PKG_NAME");
        match &self.metrics {
            Some(metrics) => metrics.meter(name),
            None => NoopMeterProvider::new().meter(name),
        }
    }

    /// Flushes what is buffered. Call this last, after all other work stops.
    ///
    /// A collector that is down must not hold up the end of the process.
    pub(crate) async fn shutdown(self) {
        let (metrics, traces) = (self.metrics, self.traces);
        let metrics = flush(move || metrics.is_none_or(|metrics| metrics.shutdown().is_ok()));
        let traces = flush(move || traces.is_none_or(|traces| traces.shutdown().is_ok()));
        let (metrics, traces) = tokio::join!(metrics, traces);
        if !(metrics && traces) {
            error!(error_type = "export", "telemetry was not flushed in time");
        }
    }
}

/// Runs a flush that blocks its thread, and returns whether it succeeded in
/// time.
async fn flush(work: impl FnOnce() -> bool + Send + 'static) -> bool {
    let (done, flushed) = oneshot::channel();
    // The runtime waits for `spawn_blocking` when it stops, and the end of the
    // process does not wait for this thread.
    thread::spawn(move || done.send(work()));
    let flushed = timeout(EXPORT_LIMIT, flushed).await;
    matches!(flushed, Ok(Ok(true)))
}

/// Logs where a panic happened. A formatted message can hold any value, so only
/// a literal one is logged.
fn log_panic(info: &panic::PanicHookInfo<'_>) {
    let literal = info.payload().downcast_ref::<&'static str>();
    error!(
        error_type = "panic",
        error_message = literal.unwrap_or(&"the message is withheld"),
        location = info.location().map(tracing::field::display),
        error_stack = %Backtrace::capture(),
        "panic"
    );
}

/// Writes logs and audit records to standard output.
fn subscriber(
    config: &TelemetryConfig,
    environment: &Environment,
) -> anyhow::Result<impl Subscriber + for<'a> LookupSpan<'a> + Send + Sync> {
    let output: Box<dyn Layer<Registry> + Send + Sync> = match config.log_format {
        LogFormat::Json => Box::new(JsonLines::new(
            std::io::stdout,
            &config.service_name,
            crate::VERSION,
            environment.as_str(),
        )),
        LogFormat::Text => Box::new(fmt::layer()),
    };
    // The text of a server notice can quote data.
    let level = EnvFilter::clone(&config.log_level).add_directive(NOTICES_OFF.parse()?);
    // Spans carry the request id, which every record needs.
    let always = filter_fn(|metadata| metadata.is_span() || metadata.target() == AUDIT_TARGET);
    let filter = level.or(always.with_max_level_hint(LevelFilter::INFO));
    Ok(tracing_subscriber::registry().with(output.with_filter(filter)))
}

fn resource(config: &TelemetryConfig, environment: &Environment) -> Resource {
    Resource::builder()
        .with_service_name(config.service_name.clone())
        .with_attributes([
            KeyValue::new("service.version", crate::VERSION),
            KeyValue::new(
                "deployment.environment.name",
                environment.as_str().to_owned(),
            ),
        ])
        .build()
}

fn tracer_provider(
    config: &TelemetryConfig,
    resource: Resource,
) -> anyhow::Result<Option<SdkTracerProvider>> {
    let Some(endpoint) = &config.otlp_endpoint else {
        return Ok(None);
    };
    let exporter = SpanExporter::builder()
        .with_http()
        .with_endpoint(signal_url(endpoint, "traces")?)
        .with_timeout(EXPORT_LIMIT)
        .build()
        .context("build the trace exporter")?;
    let sampler = Sampler::TraceIdRatioBased(config.sample_ratio);
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_sampler(Sampler::ParentBased(Box::new(sampler)))
        .with_resource(resource)
        .build();
    Ok(Some(provider))
}

fn meter_provider(
    config: &TelemetryConfig,
    resource: Resource,
) -> anyhow::Result<Option<SdkMeterProvider>> {
    let Some(endpoint) = &config.otlp_endpoint else {
        return Ok(None);
    };
    let exporter = MetricExporter::builder()
        .with_http()
        .with_endpoint(signal_url(endpoint, "metrics")?)
        .with_timeout(EXPORT_LIMIT)
        .build()
        .context("build the metric exporter")?;
    let provider = SdkMeterProvider::builder()
        .with_periodic_exporter(exporter)
        .with_resource(resource)
        .build();
    Ok(Some(provider))
}

/// Appends the signal path to the base URL, as the OTLP specification requires.
/// `with_endpoint` does not do it.
fn signal_url(base: &Url, signal: &str) -> anyhow::Result<String> {
    let mut url = base.clone();
    url.path_segments_mut()
        .ok()
        .context("OTEL_EXPORTER_OTLP_ENDPOINT cannot be a base URL")?
        .pop_if_empty()
        .extend(["v1", signal]);
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signal_path_is_appended_to_the_base_path() {
        for (base, expected) in [
            ("http://c:4318", "http://c:4318/v1/traces"),
            ("https://c/otlp", "https://c/otlp/v1/traces"),
            ("https://c/otlp/", "https://c/otlp/v1/traces"),
        ] {
            let url = signal_url(&base.parse().unwrap(), "traces").unwrap();
            assert_eq!(url, expected);
        }
    }
}
