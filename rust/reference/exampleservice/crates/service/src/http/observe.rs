//! Request identity, tracing, access log, and latency.

use std::time::Instant;

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use opentelemetry::{global, trace::TraceContextExt};
use opentelemetry_http::HeaderExtractor;
use tracing::{Instrument, Span, field, info, info_span};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use uuid::Uuid;

use crate::metrics::{Metrics, RequestLabels};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const MAX_REQUEST_ID_BYTES: usize = 64;
// No response was sent. nginx logs the same status for this case.
const CLIENT_CLOSED_REQUEST: u16 = 499;

/// Correlation id of one request.
#[derive(Debug, Clone)]
pub(crate) struct RequestId(HeaderValue);

impl RequestId {
    /// Keeps a well-formed id from the caller, otherwise creates one.
    fn from_headers(headers: &HeaderMap) -> Self {
        let well_formed = |value: &&HeaderValue| {
            (1..=MAX_REQUEST_ID_BYTES).contains(&value.len())
                && value.as_bytes().iter().all(u8::is_ascii_graphic)
        };
        let id = headers.get(REQUEST_ID).filter(well_formed).cloned();
        Self(id.unwrap_or_else(|| {
            HeaderValue::try_from(Uuid::now_v7().to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("unknown"))
        }))
    }

    pub(crate) fn as_str(&self) -> &str {
        self.0.to_str().unwrap_or_default()
    }
}

/// Records one request when it is dropped.
///
/// A client that disconnects drops the request before it returns. Recording in
/// `Drop` keeps that request in the log and metrics.
struct RequestRecord {
    metrics: Metrics,
    span: Span,
    method: &'static str,
    route: String,
    started: Instant,
    status: u16,
}

impl Drop for RequestRecord {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        self.span.record("http.response.status_code", self.status);
        self.span.in_scope(|| {
            info!(
                status = self.status,
                duration_ms = elapsed.as_secs_f64() * 1000.0,
                "request completed"
            );
        });
        let labels = RequestLabels {
            method: self.method,
            route: std::mem::take(&mut self.route),
            status: self.status,
        };
        self.metrics.record_request(&labels, elapsed);
    }
}

/// Wraps a request in a span and records how it ended.
pub(crate) async fn request(
    State(metrics): State<Metrics>,
    mut request: Request,
    next: Next,
) -> Response {
    let id = RequestId::from_headers(request.headers());
    let method = method_label(request.method());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let span = request_span(request.headers(), method, &route, &id);
    request.extensions_mut().insert(id.clone());
    let mut record = RequestRecord {
        metrics,
        span: span.clone(),
        method,
        route,
        started: Instant::now(),
        status: CLIENT_CLOSED_REQUEST,
    };

    let mut response = next.run(request).instrument(span).await;
    record.status = response.status().as_u16();
    response.headers_mut().insert(REQUEST_ID, id.0);
    response
}

fn request_span(headers: &HeaderMap, method: &str, route: &str, id: &RequestId) -> Span {
    let span = info_span!(
        "http_request",
        otel.name = format!("{method} {route}"),
        otel.kind = "server",
        http.request.method = method,
        http.route = route,
        http.response.status_code = field::Empty,
        request_id = id.as_str(),
        trace_id = field::Empty,
    );
    let parent =
        global::get_text_map_propagator(|propagator| propagator.extract(&HeaderExtractor(headers)));
    // Fails only when no exporter is configured, and then nothing needs it.
    if span.set_parent(parent).is_ok() {
        let trace_id = span.context().span().span_context().trace_id();
        span.record("trace_id", field::display(trace_id));
    }
    span
}

/// Clients can send any method token, so unknown ones share a label.
fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        _ => "OTHER",
    }
}
