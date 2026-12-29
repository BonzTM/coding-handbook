//! Call identity, tracing, access log, and latency.

use std::{
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Instant,
};

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use ipnet::IpNet;
use tonic::{
    Code, Status,
    transport::server::{TcpConnectInfo, TlsConnectInfo},
};
use tracing::{Instrument, Span, field, info, info_span};
use uuid::Uuid;

use super::contract::{Contract, Method};
use crate::{metrics::Metrics, source::client_address, telemetry};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const MAX_REQUEST_ID_BYTES: usize = 64;
pub(super) const HEALTH: &str = "/grpc.health.v1.Health/";

/// Address of the client, for audit records.
#[derive(Debug, Clone, Copy)]
pub(super) struct Client(pub(super) IpAddr);

/// What [`call`] needs.
#[derive(Debug, Clone)]
pub(super) struct Observer {
    pub(super) metrics: Metrics,
    pub(super) contract: Arc<Contract>,
    /// Networks whose `X-Forwarded-For` is used.
    pub(super) trusted_proxies: Arc<[IpNet]>,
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
        let status = status_name(self.code);
        self.span.record("rpc.status_code", status);
        if matches!(
            self.code,
            Code::Unknown
                | Code::DeadlineExceeded
                | Code::Internal
                | Code::Unavailable
                | Code::DataLoss
        ) {
            self.span.record("error.type", status);
            self.span.record("otel.status_code", "ERROR");
        }
        self.span.in_scope(|| {
            info!(
                rpc_method = self.method,
                rpc_status = status,
                duration_ms = elapsed.as_secs_f64() * 1000.0,
                "call completed"
            );
        });
        self.metrics.record_call(&self.method, status, elapsed);
    }
}

/// Wraps a call in a span and records how it ended. Health checks are not
/// recorded, like the probes over HTTP.
pub(super) async fn call(
    State(observer): State<Observer>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if path.starts_with(HEALTH) {
        return next.run(request).await;
    }
    let method = observer.contract.find(path);
    let id = request_id(request.headers());
    let span = call_span(request.headers(), &method, &id);
    let client = client(&request, &observer.trusted_proxies);
    let mut record = CallRecord {
        metrics: observer.metrics,
        span: span.clone(),
        method: method.name.clone(),
        started: Instant::now(),
        code: Code::Cancelled,
    };
    request.extensions_mut().insert(client);
    request.extensions_mut().insert(method);
    let mut response = next.run(request).instrument(span).await;
    // A failed unary call carries its status in the headers. Success arrives
    // in the trailers, after this point.
    let status = Status::from_header_map(response.headers());
    record.code = status.map_or(Code::Ok, |status| status.code());
    response.headers_mut().insert(REQUEST_ID, id);
    response
}

fn client(request: &Request, trusted: &[IpNet]) -> Client {
    let extensions = request.extensions();
    let plain = extensions.get::<TcpConnectInfo>();
    let encrypted = extensions.get::<TlsConnectInfo<TcpConnectInfo>>();
    let connection = plain.or(encrypted.map(TlsConnectInfo::get_ref));
    let peer = connection.and_then(TcpConnectInfo::remote_addr);
    let peer = peer.map_or(Ipv4Addr::UNSPECIFIED.into(), |peer| peer.ip());
    Client(client_address(peer, request.headers(), trusted))
}

/// Keeps a well-formed id from the caller, otherwise creates one.
fn request_id(headers: &HeaderMap) -> HeaderValue {
    let allowed = |byte: &u8| byte.is_ascii_alphanumeric() || b"._-".contains(byte);
    let well_formed = |value: &&HeaderValue| {
        (1..=MAX_REQUEST_ID_BYTES).contains(&value.len()) && value.as_bytes().iter().all(allowed)
    };
    let id = headers.get(REQUEST_ID).filter(well_formed).cloned();
    id.unwrap_or_else(|| {
        HeaderValue::try_from(Uuid::now_v7().to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("unknown"))
    })
}

/// The fields with a dot go to the trace, and the others to the log.
fn call_span(headers: &HeaderMap, method: &Method, id: &HeaderValue) -> Span {
    let span = info_span!(
        "grpc_call",
        otel.name = method.name,
        otel.kind = "server",
        otel.status_code = field::Empty,
        rpc.system.name = "grpc",
        rpc.method = method.name,
        rpc.status_code = field::Empty,
        error.type = field::Empty,
        request_id = id.to_str().unwrap_or_default(),
        trace_id = field::Empty,
        span_id = field::Empty,
    );
    let parent = headers.get("traceparent");
    telemetry::continue_trace(&span, parent.and_then(|value| value.to_str().ok()));
    span
}

/// Returns the name that the gRPC specification gives a status.
fn status_name(code: Code) -> &'static str {
    match code {
        Code::Ok => "OK",
        Code::Cancelled => "CANCELLED",
        Code::Unknown => "UNKNOWN",
        Code::InvalidArgument => "INVALID_ARGUMENT",
        Code::DeadlineExceeded => "DEADLINE_EXCEEDED",
        Code::NotFound => "NOT_FOUND",
        Code::AlreadyExists => "ALREADY_EXISTS",
        Code::PermissionDenied => "PERMISSION_DENIED",
        Code::ResourceExhausted => "RESOURCE_EXHAUSTED",
        Code::FailedPrecondition => "FAILED_PRECONDITION",
        Code::Aborted => "ABORTED",
        Code::OutOfRange => "OUT_OF_RANGE",
        Code::Unimplemented => "UNIMPLEMENTED",
        Code::Internal => "INTERNAL",
        Code::Unavailable => "UNAVAILABLE",
        Code::DataLoss => "DATA_LOSS",
        Code::Unauthenticated => "UNAUTHENTICATED",
    }
}
