//! Logs, audit records, and trace export.

use std::{backtrace::Backtrace, panic, time::Duration};

use anyhow::Context;
use opentelemetry::{global, trace::TracerProvider};
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{
    Resource,
    propagation::TraceContextPropagator,
    trace::{Sampler, SdkTracerProvider},
};
use reqwest::Url;
use tracing::{Metadata, Subscriber, error};
use tracing_subscriber::{
    Layer, Registry,
    filter::{FilterExt, LevelFilter, filter_fn},
    fmt,
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
};

use crate::config::{LogFormat, TelemetryConfig};

/// Target of audit records. They bypass the log filter and use their own
/// stream, so lowering log verbosity never drops evidence.
pub(crate) const AUDIT_TARGET: &str = "audit";

const EXPORT_TIMEOUT: Duration = Duration::from_secs(5);

/// Handle that flushes spans when the process stops.
#[derive(Debug)]
#[must_use = "call shutdown to flush buffered spans"]
pub(crate) struct Telemetry {
    traces: Option<SdkTracerProvider>,
}

/// Installs the process-wide subscriber and panic hook.
///
/// # Errors
///
/// Fails when the exporter cannot be built or a subscriber is already
/// installed.
pub(crate) fn init(config: &TelemetryConfig) -> anyhow::Result<Telemetry> {
    let traces = trace_provider(config)?;
    let export = traces.as_ref().map(|provider| {
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer("exampleservice"))
            .with_filter(LevelFilter::INFO)
    });
    subscriber(config)
        .with(export)
        .try_init()
        .context("install the tracing subscriber")?;
    global::set_text_map_propagator(TraceContextPropagator::new());
    panic::set_hook(Box::new(|info| {
        error!(panic = %info, backtrace = %Backtrace::capture(), "panic");
    }));
    Ok(Telemetry { traces })
}

impl Telemetry {
    /// Flushes buffered spans. Call this last, after all other work stops.
    pub(crate) async fn shutdown(self) {
        let Some(traces) = self.traces else { return };
        // The exporter blocks its thread, so keep it off the async workers.
        let flushed =
            tokio::task::spawn_blocking(move || traces.shutdown_with_timeout(EXPORT_TIMEOUT)).await;
        if !matches!(flushed, Ok(Ok(()))) {
            error!("trace export did not finish before the timeout");
        }
    }
}

/// Writes logs to stdout and audit records to stderr.
fn subscriber(config: &TelemetryConfig) -> impl Subscriber + for<'a> LookupSpan<'a> + Send + Sync {
    let filter = config.log_level.clone();
    let logs: Box<dyn Layer<Registry> + Send + Sync> = match config.log_format {
        LogFormat::Json => Box::new(
            fmt::layer()
                .json()
                .flatten_event(true)
                .with_span_list(false),
        ),
        LogFormat::Text => Box::new(fmt::layer()),
    };
    let audit = fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(false)
        .with_writer(std::io::stderr);
    tracing_subscriber::registry()
        .with(logs.with_filter(filter.and(filter_fn(|metadata| !is_audit(metadata)))))
        .with(audit.with_filter(filter_fn(is_audit)))
}

fn is_audit(metadata: &Metadata<'_>) -> bool {
    metadata.target() == AUDIT_TARGET
}

fn trace_provider(config: &TelemetryConfig) -> anyhow::Result<Option<SdkTracerProvider>> {
    let Some(endpoint) = &config.otlp_endpoint else {
        return Ok(None);
    };
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(traces_url(endpoint)?)
        .with_timeout(EXPORT_TIMEOUT)
        .build()
        .context("build the OTLP exporter")?;
    let sampler = Sampler::TraceIdRatioBased(config.sample_ratio);
    Ok(Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_sampler(Sampler::ParentBased(Box::new(sampler)))
            .with_resource(
                Resource::builder()
                    .with_service_name(config.service_name.clone())
                    .build(),
            )
            .build(),
    ))
}

/// Appends the signal path to the base URL, as the OTLP specification requires.
fn traces_url(base: &Url) -> anyhow::Result<String> {
    let mut url = base.clone();
    url.path_segments_mut()
        .ok()
        .context("OTEL_EXPORTER_OTLP_ENDPOINT cannot be a base URL")?
        .pop_if_empty()
        .extend(["v1", "traces"]);
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_path_is_appended_to_the_base_path() {
        for (base, expected) in [
            ("http://c:4318", "http://c:4318/v1/traces"),
            ("https://c/otlp", "https://c/otlp/v1/traces"),
            ("https://c/otlp/", "https://c/otlp/v1/traces"),
        ] {
            assert_eq!(traces_url(&base.parse().unwrap()).unwrap(), expected);
        }
    }
}
