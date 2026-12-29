//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default.

use std::{net::SocketAddr, num::NonZeroUsize, str::FromStr, time::Duration};

use clap::{Args, Parser, ValueEnum};
use jiff::SignedDuration;
use tracing_subscriber::EnvFilter;
use url::Url;

/// Command line of the worker.
#[derive(Debug, Parser)]
#[command(name = "exampleworker", version = crate::VERSION, about)]
pub struct Config {
    /// Listen address of the probe and metrics endpoints.
    #[arg(long, env = "PROBE_ADDR", default_value = "0.0.0.0:8080")]
    pub probe_addr: SocketAddr,
    /// Longest wait after the first failed attempt. Doubles each time.
    #[arg(long, env = "CONSUMER_BASE_BACKOFF", default_value = "100ms", value_parser = duration)]
    pub base_backoff: Duration,
    /// Limit on the wait between attempts.
    #[arg(long, env = "CONSUMER_MAX_BACKOFF", default_value = "5s", value_parser = duration)]
    pub max_backoff: Duration,
    /// Time between scans of the outbox.
    #[arg(long, env = "OUTBOX_INTERVAL", default_value = "1s", value_parser = duration)]
    pub outbox_interval: Duration,
    /// Largest number of records published per scan.
    #[arg(long, env = "OUTBOX_BATCH", default_value = "100")]
    pub outbox_batch: NonZeroUsize,
    /// Log and trace settings.
    #[command(flatten)]
    pub telemetry: TelemetryConfig,
    /// Time allowed for running work after a stop signal.
    #[arg(long, env = "SHUTDOWN_GRACE", default_value = "15s", value_parser = duration)]
    pub shutdown_grace: Duration,
}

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
    /// Log filter in `tracing` directive syntax.
    // Without a parser, clap uses `From`, which drops directives it cannot read.
    #[arg(long, env = "RUST_LOG", default_value = "info", value_parser = EnvFilter::from_str)]
    pub log_filter: EnvFilter,
    /// Log output format.
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value = "json")]
    pub log_format: LogFormat,
    /// OTLP/HTTP collector base URL. Traces are not exported when unset.
    #[arg(long, env = "OTEL_EXPORTER_OTLP_ENDPOINT")]
    pub otlp_endpoint: Option<Url>,
    /// Share of new traces to record, from 0 to 1.
    #[arg(long, env = "TRACE_SAMPLE_RATIO", default_value = "1.0", value_parser = ratio)]
    pub trace_sample_ratio: f64,
}

fn duration(raw: &str) -> Result<Duration, String> {
    let parsed = SignedDuration::from_str(raw).map_err(|error| error.to_string())?;
    match Duration::try_from(parsed) {
        Ok(duration) if !duration.is_zero() => Ok(duration),
        _ => Err("must be greater than zero".to_owned()),
    }
}

fn ratio(raw: &str) -> Result<f64, String> {
    match raw.parse() {
        Ok(ratio) if (0.0..=1.0).contains(&ratio) => Ok(ratio),
        _ => Err("must be a number from 0 to 1".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_filter_with_a_typo_is_rejected() {
        assert!(Config::try_parse_from(["exampleworker", "--log-filter=app=debug"]).is_ok());
        assert!(Config::try_parse_from(["exampleworker", "--log-filter=app=loud"]).is_err());
    }
}
