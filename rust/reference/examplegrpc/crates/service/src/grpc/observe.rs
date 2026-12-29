//! Call identity, tracing, access log, and latency.

use std::{collections::HashSet, sync::Arc, time::Instant};

use anyhow::Context;
use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use examplegrpc_api::DESCRIPTORS;
use opentelemetry::{global, trace::TraceContextExt};
use opentelemetry_http::HeaderExtractor;
use prost::Message;
use prost_types::FileDescriptorSet;
use tonic::{Code, Status};
use tracing::{Instrument, Span, field, info, info_span};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use uuid::Uuid;

use crate::metrics::{CallLabels, Metrics};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const MAX_REQUEST_ID_BYTES: usize = 64;

/// Records calls under the methods that the contract declares.
///
/// Clients can call any path. A label per path would let one client create
/// time series without limit.
#[derive(Debug, Clone)]
pub(super) struct Observer {
    metrics: Metrics,
    methods: Arc<HashSet<String>>,
}

impl Observer {
    pub(super) fn new(metrics: Metrics) -> anyhow::Result<Self> {
        let contract = FileDescriptorSet::decode(DESCRIPTORS).context("decode the descriptors")?;
        Ok(Self {
            metrics,
            methods: Arc::new(declared_methods(&contract)),
        })
    }

    fn label(&self, method: &str) -> String {
        let known = self.methods.get(method);
        known.map_or("unknown", String::as_str).to_owned()
    }
}

/// Lists every method as `package.Service/Method`, the form of a request path.
fn declared_methods(contract: &FileDescriptorSet) -> HashSet<String> {
    let mut methods = HashSet::new();
    for file in &contract.file {
        for service in &file.service {
            let prefix = format!("{}.{}", file.package(), service.name());
            let names = service.method.iter();
            methods.extend(names.map(|method| format!("{prefix}/{}", method.name())));
        }
    }
    methods
}

/// Records one call when it is dropped.
///
/// A call that times out, or whose client goes away, is dropped before it
/// returns. Recording in `Drop` keeps those calls in the log and metrics.
struct CallRecord {
    metrics: Metrics,
    span: Span,
    method: String,
    started: Instant,
    code: Code,
}

impl Drop for CallRecord {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        let code = format!("{:?}", self.code);
        self.span.record("rpc.grpc.status_code", code.as_str());
        self.span.in_scope(|| {
            info!(
                code,
                duration_ms = elapsed.as_secs_f64() * 1000.0,
                "call completed"
            );
        });
        let method = std::mem::take(&mut self.method);
        self.metrics
            .record_call(&CallLabels { method, code }, elapsed);
    }
}

/// Wraps a call in a span and records how it ended.
pub(super) async fn call(
    State(observer): State<Observer>,
    request: Request,
    next: Next,
) -> Response {
    let id = request_id(request.headers());
    let path = request.uri().path();
    let method = observer.label(path.strip_prefix('/').unwrap_or(path));
    let span = call_span(request.headers(), &method, &id);
    let mut record = CallRecord {
        metrics: observer.metrics,
        span: span.clone(),
        method,
        started: Instant::now(),
        code: Code::Cancelled,
    };
    let mut response = next.run(request).instrument(span).await;
    // A failed unary call carries its status in the headers. Success arrives
    // in the trailers, after this point.
    record.code =
        Status::from_header_map(response.headers()).map_or(Code::Ok, |status| status.code());
    response.headers_mut().insert(REQUEST_ID, id);
    response
}

/// Keeps a well-formed id from the caller, otherwise creates one.
fn request_id(headers: &HeaderMap) -> HeaderValue {
    let well_formed = |value: &&HeaderValue| {
        (1..=MAX_REQUEST_ID_BYTES).contains(&value.len())
            && value.as_bytes().iter().all(u8::is_ascii_graphic)
    };
    let id = headers.get(REQUEST_ID).filter(well_formed).cloned();
    id.unwrap_or_else(|| {
        HeaderValue::try_from(Uuid::now_v7().to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("unknown"))
    })
}

fn call_span(headers: &HeaderMap, method: &str, id: &HeaderValue) -> Span {
    let span = info_span!(
        "grpc_call",
        otel.name = method,
        otel.kind = "server",
        rpc.system = "grpc",
        rpc.method = method,
        rpc.grpc.status_code = field::Empty,
        request_id = id.to_str().unwrap_or_default(),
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
