//! Request identity, tracing, access log, and latency.

use std::{
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Instant,
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use ipnet::IpNet;
use tracing::{Instrument, Span, field, info, info_span};
use uuid::Uuid;

use crate::{metrics::Metrics, source::client_address, telemetry};

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const MAX_REQUEST_ID_BYTES: usize = 64;
// No response was sent. nginx logs the same status for this case.
const CLIENT_CLOSED_REQUEST: u16 = 499;

/// Address of the peer of a connection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Peer(pub(crate) IpAddr);

/// Address of the client, for audit records.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Client(pub(crate) IpAddr);

/// Correlation id of one request.
#[derive(Debug, Clone)]
pub(crate) struct RequestId(HeaderValue);

impl RequestId {
    /// Keeps a well-formed id from the caller, otherwise creates one.
    fn from_headers(headers: &HeaderMap) -> Self {
        let allowed = |byte: &u8| byte.is_ascii_alphanumeric() || b"._-".contains(byte);
        let well_formed = |value: &&HeaderValue| {
            (1..=MAX_REQUEST_ID_BYTES).contains(&value.len())
                && value.as_bytes().iter().all(allowed)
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

/// What [`request`] needs.
#[derive(Debug, Clone)]
pub(crate) struct Observer {
    pub(crate) metrics: Metrics,
    /// Networks whose `X-Forwarded-For` is used.
    pub(crate) trusted_proxies: Arc<[IpNet]>,
}

/// Records one request when it is dropped.
///
/// A client that disconnects drops the request before it returns. Recording in
/// `Drop` keeps that request in the log and metrics.
struct RequestRecord {
    metrics: Metrics,
    span: Span,
    method: &'static str,
    route: Option<String>,
    started: Instant,
    status: u16,
}

impl Drop for RequestRecord {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        self.span.record("http.response.status_code", self.status);
        if self.status >= 500 {
            self.span.record("error.type", self.status.to_string());
            self.span.record("otel.status_code", "ERROR");
        }
        let route = self.route.as_deref();
        let closed = self.status == CLIENT_CLOSED_REQUEST;
        self.span.in_scope(|| {
            info!(
                code = closed.then_some("client_closed_request"),
                http_method = self.method,
                http_route = route.unwrap_or("unmatched"),
                http_status = self.status,
                duration_ms = elapsed.as_secs_f64() * 1000.0,
                "request completed"
            );
        });
        self.metrics
            .record_request(self.method, route, self.status, elapsed);
    }
}

/// Wraps a request in a span and records how it ended.
pub(crate) async fn request(
    State(observer): State<Observer>,
    mut request: Request,
    next: Next,
) -> Response {
    let id = RequestId::from_headers(request.headers());
    let method = method_label(request.method());
    let route = request.extensions().get::<MatchedPath>();
    let route = route.map(|route| route.as_str().to_owned());
    let span = request_span(request.headers(), method, route.as_deref(), &id);
    let client = client(&request, &observer.trusted_proxies);
    request.extensions_mut().insert(client);
    request.extensions_mut().insert(id.clone());
    let mut record = RequestRecord {
        metrics: observer.metrics,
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

fn client(request: &Request, trusted: &[IpNet]) -> Client {
    // Only a test calls the router without a connection.
    let unknown = Peer(Ipv4Addr::UNSPECIFIED.into());
    let Peer(peer) = request.extensions().get().copied().unwrap_or(unknown);
    Client(client_address(peer, request.headers(), trusted))
}

/// The fields with a dot go to the trace, and the others to the log.
fn request_span(headers: &HeaderMap, method: &str, route: Option<&str>, id: &RequestId) -> Span {
    let span = info_span!(
        "http_request",
        otel.name = format!("{method} {}", route.unwrap_or_default()).trim_end(),
        otel.kind = "server",
        otel.status_code = field::Empty,
        http.request.method = method,
        http.route = route,
        http.response.status_code = field::Empty,
        error.type = field::Empty,
        request_id = id.as_str(),
        trace_id = field::Empty,
        span_id = field::Empty,
    );
    let parent = headers.get("traceparent");
    telemetry::continue_trace(&span, parent.and_then(|value| value.to_str().ok()));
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
        _ => "_OTHER",
    }
}

#[cfg(test)]
mod tests {
    use std::{fmt::Debug, sync::Mutex};

    use opentelemetry::metrics::{MeterProvider, noop::NoopMeterProvider};
    use tracing::{
        Subscriber,
        field::{Field, Visit},
        span,
    };
    use tracing_subscriber::{Layer, layer::Context, prelude::*};

    use super::*;

    /// Keeps each attribute that a span records after it started. The `Debug`
    /// form has quotes around a string.
    #[derive(Clone, Default)]
    struct Attributes(Arc<Mutex<Vec<(&'static str, String)>>>);

    impl Visit for Attributes {
        fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
            let attribute = (field.name(), format!("{value:?}"));
            self.0.lock().unwrap().push(attribute);
        }
    }

    impl<S: Subscriber> Layer<S> for Attributes {
        fn on_record(&self, _: &span::Id, values: &span::Record<'_>, _: Context<'_, S>) {
            values.record(&mut self.clone());
        }
    }

    /// The types are those of the semantic conventions. A router test cannot
    /// check this, because a parallel test without a subscriber can disable the
    /// span for all threads.
    #[test]
    fn a_failed_request_marks_its_span() {
        let attributes = Attributes::default();
        let subscriber = tracing_subscriber::registry().with(attributes.clone());
        tracing::subscriber::with_default(subscriber, || {
            let headers = HeaderMap::new();
            let id = RequestId::from_headers(&headers);
            drop(RequestRecord {
                metrics: Metrics::new(&NoopMeterProvider::new().meter("test")),
                span: request_span(&headers, "GET", None, &id),
                method: "GET",
                route: None,
                started: Instant::now(),
                status: 503,
            });
        });
        let attributes = attributes.0.lock().unwrap();
        for (name, value) in [
            ("http.response.status_code", "503"),
            ("error.type", "\"503\""),
            ("otel.status_code", "\"ERROR\""),
        ] {
            assert!(
                attributes.contains(&(name, value.to_owned())),
                "{attributes:?}"
            );
        }
    }
}
