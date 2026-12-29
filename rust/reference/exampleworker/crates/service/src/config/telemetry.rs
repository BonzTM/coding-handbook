//! Settings of logs, traces, and metrics.

use std::str::FromStr;

use clap::{Args, ValueEnum};
use tracing_subscriber::EnvFilter;
use url::Url;

use super::parse::ratio;

/// Log output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    /// One JSON object per line.
    Json,
    /// Text for a terminal.
    Text,
}

/// Log and trace settings.
#[derive(Debug, Clone, Args)]
pub struct TelemetryConfig {
    /// Lowest level to log. Accepts `tracing` directives, such as `info,hyper=warn`.
    // Without a parser, clap uses `From`, which drops directives it cannot read.
    #[arg(long, env = "LOG_LEVEL", default_value = "info", value_parser = EnvFilter::from_str)]
    pub log_level: EnvFilter,
    /// Log output format.
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value = "json")]
    pub log_format: LogFormat,
    /// Name of this service in logs, traces, and metrics.
    #[arg(long = "otel-service-name", env = "OTEL_SERVICE_NAME", default_value = env!("CARGO_PKG_NAME"))]
    pub service_name: String,
    /// OTLP/HTTP collector base URL. Nothing is exported when unset.
    #[arg(
        long = "otel-exporter-otlp-endpoint",
        env = "OTEL_EXPORTER_OTLP_ENDPOINT"
    )]
    pub otlp_endpoint: Option<Url>,
    /// Share of new traces to record, from 0 to 1.
    #[arg(
        long = "otel-traces-sampler-arg",
        env = "OTEL_TRACES_SAMPLER_ARG",
        default_value = "1.0",
        value_parser = ratio
    )]
    pub sample_ratio: f64,
}
