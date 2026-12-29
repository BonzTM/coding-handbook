//! Trace context of an outgoing event.

use std::collections::HashMap;

use opentelemetry::global;
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;

/// Returns the `traceparent` of the current span.
pub(crate) fn current_traceparent() -> Option<String> {
    let mut carrier = HashMap::new();
    let context = Span::current().context();
    global::get_text_map_propagator(|format| format.inject_context(&context, &mut carrier));
    carrier.remove("traceparent")
}
