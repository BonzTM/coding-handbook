//! Metrics of a test, read from memory.

use opentelemetry::{
    KeyValue,
    metrics::{Meter, MeterProvider},
};
use opentelemetry_sdk::metrics::{
    InMemoryMetricExporter, SdkMeterProvider,
    data::{AggregatedMetrics, Metric, MetricData, ScopeMetrics},
};

#[derive(Debug, Clone)]
pub(crate) struct Meters {
    provider: SdkMeterProvider,
    exported: InMemoryMetricExporter,
}

impl Default for Meters {
    fn default() -> Self {
        let exported = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder();
        let provider = provider.with_periodic_exporter(exported.clone()).build();
        Self { provider, exported }
    }
}

impl Meters {
    pub(crate) fn meter(&self) -> Meter {
        self.provider.meter("test")
    }

    /// Returns one line for each series, with the values of the given
    /// attributes, such as `GET /widgets/{id} 404: 1`. A histogram counts.
    pub(crate) fn read(&self, metric: &str, attributes: &[&str]) -> Vec<String> {
        self.provider.force_flush().unwrap();
        let exports = self.exported.get_finished_metrics().unwrap();
        let scopes = exports.last().unwrap().scope_metrics();
        let mut metrics = scopes.flat_map(ScopeMetrics::metrics);
        let Some(found) = metrics.find(|found| found.name() == metric) else {
            return Vec::new();
        };
        let mut lines = series(found, attributes);
        lines.sort();
        lines
    }
}

fn series(metric: &Metric, names: &[&str]) -> Vec<String> {
    macro_rules! lines {
        ($points:expr, $value:ident) => {
            $points
                .map(|point| line(point.attributes(), names, &point.$value()))
                .collect()
        };
    }
    match metric.data() {
        AggregatedMetrics::F64(MetricData::Histogram(data)) => lines!(data.data_points(), count),
        AggregatedMetrics::F64(MetricData::Gauge(data)) => lines!(data.data_points(), value),
        AggregatedMetrics::I64(MetricData::Sum(data)) => lines!(data.data_points(), value),
        AggregatedMetrics::U64(MetricData::Gauge(data)) => lines!(data.data_points(), value),
        AggregatedMetrics::U64(MetricData::Sum(data)) => lines!(data.data_points(), value),
        other => panic!("add a case for {other:?}"),
    }
}

fn line<'a>(
    attributes: impl Iterator<Item = &'a KeyValue>,
    names: &[&str],
    value: &dyn std::fmt::Display,
) -> String {
    let attributes: Vec<_> = attributes.collect();
    let values = names.iter().map(|name| {
        let mut known = attributes.iter();
        let found = known.find(|attribute| attribute.key.as_str() == *name);
        found.map_or("-".to_owned(), |attribute| attribute.value.to_string())
    });
    format!("{}: {value}", values.collect::<Vec<_>>().join(" "))
}
