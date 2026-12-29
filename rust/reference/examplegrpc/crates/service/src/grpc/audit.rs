//! Audit records for security-relevant calls.

use axum::{extract::Request, middleware::Next, response::Response};
use examplegrpc_core::Principal;
use tonic::{Code, Status};
use tracing::info;

use super::{contract::Method, observe::Client};
use crate::telemetry::AUDIT_TARGET;

/// Resource that a call has changed. A handler adds it to its response, because
/// the path of a call does not name it.
#[derive(Debug, Clone)]
pub(super) struct Changed(pub(super) String);

/// Writes one audit record when it is dropped.
///
/// A timeout or a disconnect drops a call before it returns. The write may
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
        let method = extensions.get::<Method>();
        Self {
            audited: method.is_some_and(|method| !method.reads),
            source: client.map_or_else(String::new, |client| client.0.to_string()),
            actor: caller.map_or_else(String::new, |caller| caller.subject.clone()),
            tenant: caller.map_or_else(String::new, |caller| caller.tenant.as_str().to_owned()),
            action: method.map_or_else(String::new, |method| method.name.clone()),
            resource: String::new(),
            result: "unknown",
        }
    }

    fn finish(&mut self, response: &Response) {
        let status = Status::from_header_map(response.headers());
        let code = status.map_or(Code::Ok, |status| status.code());
        self.result = match code {
            Code::Ok => "success",
            Code::PermissionDenied => "denied",
            // The call was cut off, and its write may still have happened.
            Code::Cancelled | Code::DeadlineExceeded => "unknown",
            _ => "failure",
        };
        self.audited |= code == Code::PermissionDenied;
        if let Some(Changed(resource)) = response.extensions().get() {
            resource.clone_into(&mut self.resource);
        }
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        if self.audited {
            // The span of the call adds the request id.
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

/// Records every denied call, and every call that the contract does not mark
/// with `NO_SIDE_EFFECTS`. A new method is therefore audited by default.
pub(super) async fn record(request: Request, next: Next) -> Response {
    let mut record = Record::of(&request);
    let response = next.run(request).await;
    record.finish(&response);
    response
}

/// Records a call that had no valid token. It has no actor, so the source is
/// the only lead.
pub(super) fn unauthenticated(request: &Request) {
    let mut record = Record::of(request);
    record.audited = true;
    record.result = "failure";
}
