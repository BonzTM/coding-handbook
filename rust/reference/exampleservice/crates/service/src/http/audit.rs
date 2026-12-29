//! Audit records for security-relevant requests.

use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderMap, StatusCode, header::LOCATION},
    middleware::Next,
    response::Response,
};
use exampleservice_core::Principal;
use tracing::info;

use super::observe::Client;
use crate::telemetry::AUDIT_TARGET;

/// Writes one audit record when it is dropped.
///
/// A timeout or a disconnect drops a request before it returns. The write may
/// already have happened, so that case is recorded with result `unknown`.
struct Record {
    audited: bool,
    source: String,
    actor: String,
    tenant: String,
    action: String,
    resource: String,
    result: &'static str,
}

impl Record {
    fn of(request: &Request) -> Self {
        let extensions = request.extensions();
        let caller = extensions.get::<Principal>();
        let client = extensions.get::<Client>();
        let route = extensions.get::<MatchedPath>();
        let route = route.map_or("", MatchedPath::as_str);
        Self {
            audited: !request.method().is_safe(),
            source: client.map_or_else(String::new, |client| client.0.to_string()),
            actor: caller.map_or_else(String::new, |caller| caller.subject.clone()),
            tenant: caller.map_or_else(String::new, |caller| caller.tenant.as_str().to_owned()),
            action: format!("{} {route}", request.method()),
            resource: request.uri().path().to_owned(),
            result: "unknown",
        }
    }

    fn finish(&mut self, response: &Response) {
        self.result = match response.status() {
            StatusCode::FORBIDDEN => "denied",
            status if status.is_success() => "success",
            _ => "failure",
        };
        self.audited |= response.status() == StatusCode::FORBIDDEN;
        if let Some(created) = created_resource(response.headers()) {
            created.clone_into(&mut self.resource);
        }
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        if self.audited {
            // The span of the request adds its id.
            info!(
                target: AUDIT_TARGET,
                source = self.source,
                actor = self.actor,
                tenant = self.tenant,
                action = self.action,
                resource = self.resource,
                result = self.result,
                "audit event"
            );
        }
    }
}

/// Records every denied request and every write.
///
/// The record is derived from the response, so a new route is audited without
/// code in its handler. It names the resource and never includes the body.
pub(crate) async fn record(request: Request, next: Next) -> Response {
    let mut record = Record::of(&request);
    let response = next.run(request).await;
    record.finish(&response);
    response
}

/// Records a request that had no valid token. It has no actor, so the source is
/// the only lead.
pub(crate) fn unauthenticated(request: &Request) {
    let mut record = Record::of(request);
    record.audited = true;
    record.result = "failure";
}

fn created_resource(headers: &HeaderMap) -> Option<&str> {
    headers.get(LOCATION)?.to_str().ok()
}
