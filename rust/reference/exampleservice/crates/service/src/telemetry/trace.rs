//! W3C trace context at the edges of the process.

use std::collections::HashMap;

use opentelemetry::{global, trace::TraceContextExt};
use tracing::{Span, field};
use tracing_opentelemetry::OpenTelemetrySpanExt;

const TRACEPARENT: &str = "traceparent";

/// Makes the span a child of the caller's trace, and puts the ids of the trace
/// on its log records. The span must declare the fields `trace_id` and `span_id`.
pub(crate) fn continue_trace(span: &Span, traceparent: Option<&str>) {
    if let Some(value) = traceparent {
        let carrier = HashMap::from([(TRACEPARENT.to_owned(), value.to_owned())]);
        let parent = global::get_text_map_propagator(|format| format.extract(&carrier));
        // Fails only when no exporter is configured, and then nothing needs it.
        drop(span.set_parent(parent));
    }
    let context = span.context();
    let ids = context.span().span_context().clone();
    if ids.is_valid() {
        span.record("trace_id", field::display(ids.trace_id()));
        span.record("span_id", field::display(ids.span_id()));
    }
}
