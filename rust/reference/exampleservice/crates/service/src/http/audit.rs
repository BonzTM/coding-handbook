//! Audit records for security-relevant requests.

use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderMap, StatusCode, header::LOCATION},
    middleware::Next,
    response::Response,
};
use exampleservice_core::Principal;
use tracing::info;

use super::observe::RequestId;
use crate::telemetry::AUDIT_TARGET;

/// Writes one audit record when it is dropped.
///
/// A timeout or a disconnect drops a request before it returns. The write may
/// already have happened, so that case is recorded with outcome `unknown`.
struct Record {
    audited: bool,
    actor: String,
    tenant: String,
    action: String,
    resource: String,
    outcome: &'static str,
    request_id: String,
}

impl Record {
    fn of(request: &Request) -> Self {
        let extensions = request.extensions();
        let caller = extensions.get::<Principal>();
        let route = extensions
            .get::<MatchedPath>()
            .map_or("", MatchedPath::as_str);
        Self {
            audited: !request.method().is_safe(),
            actor: caller.map_or_else(String::new, |caller| caller.subject.clone()),
            tenant: caller.map_or_else(String::new, |caller| caller.tenant.as_str().to_owned()),
            action: format!("{} {route}", request.method()),
            resource: request.uri().path().to_owned(),
            outcome: "unknown",
            request_id: extensions
                .get::<RequestId>()
                .map_or_else(String::new, |id| id.as_str().to_owned()),
        }
    }

    fn finish(&mut self, response: &Response) {
        self.outcome = match response.status() {
            StatusCode::FORBIDDEN => "denied",
            status if status.is_success() => "succeeded",
            _ => "failed",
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
            info!(
                target: AUDIT_TARGET,
                actor = self.actor,
                tenant = self.tenant,
                action = self.action,
                resource = self.resource,
                outcome = self.outcome,
                request_id = self.request_id,
                "audit"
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

/// Records a request that had no valid token.
pub(crate) fn unauthenticated(request: &Request) {
    let mut record = Record::of(request);
    record.audited = true;
    record.outcome = "unauthenticated";
}

fn created_resource(headers: &HeaderMap) -> Option<&str> {
    headers.get(LOCATION)?.to_str().ok()
}
