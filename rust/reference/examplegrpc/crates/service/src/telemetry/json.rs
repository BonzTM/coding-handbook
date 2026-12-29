//! Log records as one flat JSON object per line.
//!
//! The formatter of `tracing-subscriber` nests the fields of a span and writes
//! the level in upper case. The platform needs one shape for every language.

use std::{error::Error, fmt, io::Write};

use jiff::Timestamp;
use serde_json::{Map, Value, json};
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};
use tracing_subscriber::{Layer, fmt::MakeWriter, layer::Context, registry::LookupSpan};

use super::AUDIT_TARGET;

/// Layer that writes each event with the fields of its spans.
pub(super) struct JsonLines<W> {
    output: W,
    /// Members of every record.
    identity: Fields,
}

impl<W> JsonLines<W> {
    pub(super) fn new(output: W, service: &str, version: &str, environment: &str) -> Self {
        let mut identity = Fields::default();
        identity.set("service", json!(service));
        identity.set("version", json!(version));
        identity.set("environment", json!(environment));
        Self { output, identity }
    }
}

/// Collected fields. Also stored with each span.
#[derive(Debug, Clone, Default)]
struct Fields(Map<String, Value>);

impl Fields {
    fn set(&mut self, name: &str, value: Value) {
        // A name with a dot is an OpenTelemetry attribute. It belongs to the
        // trace, and the log has its own name for the same value.
        if !name.contains('.') {
            self.0.insert(name.to_owned(), value);
        }
    }
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.set(field.name(), json!(value));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.set(field.name(), json!(value));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.set(field.name(), json!(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.set(field.name(), json!(value));
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.set(field.name(), json!(value));
    }

    fn record_error(&mut self, _: &Field, error: &(dyn Error + 'static)) {
        let mut text = error.to_string();
        let mut source = error.source();
        while let Some(cause) = source {
            text = format!("{text}: {cause}");
            source = cause.source();
        }
        self.set("error_message", json!(text));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.set(field.name(), json!(format!("{value:?}")));
    }
}

impl<S, W> Layer<S> for JsonLines<W>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> MakeWriter<'w> + 'static,
{
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let mut fields = Fields::default();
        attributes.record(&mut fields);
        if let Some(span) = context.span(id) {
            span.extensions_mut().insert(fields);
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, context: Context<'_, S>) {
        let Some(span) = context.span(id) else { return };
        if let Some(fields) = span.extensions_mut().get_mut::<Fields>() {
            values.record(fields);
        }
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        let mut record = self.identity.clone();
        for span in context
            .event_scope(event)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .iter()
            .rev()
        {
            if let Some(Fields(fields)) = span.extensions().get() {
                record.0.extend(fields.clone());
            }
        }
        event.record(&mut record);
        let level = event.metadata().level().as_str().to_ascii_lowercase();
        record.set("level", json!(level));
        record.set("timestamp", json!(Timestamp::now().to_string()));
        if event.metadata().target() == AUDIT_TARGET {
            record.set("stream", json!("audit"));
        }
        let line = format!("{}\n", Value::Object(record.0));
        // There is no other place to report that the log cannot be written.
        drop(self.output.make_writer().write_all(line.as_bytes()));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tracing::{Level, error, info, info_span, span};
    use tracing_subscriber::layer::SubscriberExt;

    use super::*;

    #[derive(Clone, Default)]
    struct Output(Arc<Mutex<Vec<u8>>>);

    impl Write for Output {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Runs code with the layer and returns what it wrote.
    fn capture(work: impl FnOnce()) -> Vec<Value> {
        let output = Output::default();
        let writer = output.clone();
        let layer = JsonLines::new(move || writer.clone(), "orders", "1.4.0", "production");
        let subscriber = tracing_subscriber::registry().with(layer);
        tracing::subscriber::with_default(subscriber, work);
        let text = String::from_utf8(output.0.lock().unwrap().clone()).unwrap();
        let lines = text.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn fields_of_spans_and_events_are_flat() {
        let records = capture(|| {
            let outer = info_span!(
                "request",
                request_id = "r1",
                http.route = "/x",
                trace_id = tracing::field::Empty
            );
            let _entered = outer.enter();
            outer.record("trace_id", "4bf9");
            let inner = span!(Level::INFO, "inner", step = 2);
            inner.in_scope(|| info!(ok = true, "done"));
        });
        let mut record = records[0].clone();
        let time = record.as_object_mut().unwrap().remove("timestamp").unwrap();
        assert!(time.as_str().unwrap().ends_with('Z'));
        assert_eq!(
            record,
            json!({
                "level": "info",
                "message": "done",
                "service": "orders",
                "version": "1.4.0",
                "environment": "production",
                "request_id": "r1",
                "trace_id": "4bf9",
                "step": 2,
                "ok": true,
            })
        );
    }

    #[test]
    fn errors_have_their_sources_and_audit_records_their_stream() {
        let records = capture(|| {
            let error = anyhow::anyhow!("refused").context("connect");
            let error: &dyn Error = error.as_ref();
            error!(error_type = "network", error, "call failed");
            info!(target: AUDIT_TARGET, actor = "a", "audit");
        });
        assert_eq!(records[0]["error_message"], "connect: refused");
        assert_eq!(records[0]["error_type"], "network");
        assert_eq!(records[0].get("stream"), None);
        assert_eq!(records[1]["stream"], "audit");
    }
}
