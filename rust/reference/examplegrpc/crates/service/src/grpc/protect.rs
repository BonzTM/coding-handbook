//! The limit of calls in progress, and the deadline of each call.

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{Request, State},
    http::HeaderMap,
    middleware::Next,
    response::Response,
};
use tokio::{sync::Semaphore, time::timeout};
use tonic::{Code, Status};
use tonic_types::{ErrorDetails, StatusExt};

use super::observe::HEALTH;

const RETRY_AFTER: Duration = Duration::from_secs(1);
/// `tonic` ends a call at the deadline of the client too, and reports
/// `CANCELLED`. This layer must end first.
const LEAD: Duration = Duration::from_millis(20);

/// Rejects a call when too many are in progress. A queue would only make each
/// of them slower. Health checks do not count.
pub(super) async fn overload(
    State(slots): State<Arc<Semaphore>>,
    request: Request,
    next: Next,
) -> Response {
    if request.uri().path().starts_with(HEALTH) {
        return next.run(request).await;
    }
    let Ok(_slot) = slots.try_acquire() else {
        let retry = ErrorDetails::with_retry_info(Some(RETRY_AFTER));
        let message = "this instance has too many calls in progress";
        return Status::with_error_details(Code::ResourceExhausted, message, retry).into_http();
    };
    next.run(request).await
}

/// Ends a call at the deadline of the client or at the limit of the server,
/// whichever comes first.
pub(super) async fn deadline(
    State(limit): State<Duration>,
    request: Request,
    next: Next,
) -> Response {
    let client = client_deadline(request.headers());
    let client = client.map(|client| client.saturating_sub(LEAD.min(client / 10)));
    let limit = client.map_or(limit, |client| client.min(limit));
    let answer = timeout(limit, next.run(request)).await;
    let expired = |_| Status::deadline_exceeded("the call took longer than allowed").into_http();
    answer.unwrap_or_else(expired)
}

/// Reads the `grpc-timeout` header: up to eight digits and a unit.
fn client_deadline(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get("grpc-timeout")?.to_str().ok()?;
    let (digits, unit) = value.split_at_checked(value.len().checked_sub(1)?)?;
    if digits.len() > 8 || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let count: u64 = digits.parse().ok()?;
    match unit {
        "H" => Some(Duration::from_hours(count)),
        "M" => Some(Duration::from_mins(count)),
        "S" => Some(Duration::from_secs(count)),
        "m" => Some(Duration::from_millis(count)),
        "u" => Some(Duration::from_micros(count)),
        "n" => Some(Duration::from_nanos(count)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use axum::{Router, body::Body, middleware::from_fn_with_state};
    use tokio::time::Instant;
    use tonic::codegen::Service;

    use super::*;

    /// The clock is paused, so the time is exact. Over a real connection, the
    /// timer of `tonic` can win on a busy machine.
    #[tokio::test(start_paused = true)]
    async fn the_shorter_limit_ends_a_call_with_its_own_status() {
        for (client, expected) in [(None, 10_000), (Some("60S"), 10_000), (Some("1S"), 980)] {
            let limit = from_fn_with_state(Duration::from_secs(10), deadline);
            let mut app = Router::new()
                .fallback(std::future::pending::<()>)
                .layer(limit);
            let mut request = Request::new(Body::empty());
            if let Some(client) = client {
                let value = client.parse().unwrap();
                request.headers_mut().insert("grpc-timeout", value);
            }
            let started = Instant::now();
            let answer = app.call(request).await.unwrap();
            assert_eq!(started.elapsed().as_millis(), expected, "{client:?}");
            let status = Status::from_header_map(answer.headers()).unwrap();
            assert_eq!(status.code(), Code::DeadlineExceeded);
        }
    }

    #[test]
    fn client_deadlines_are_read_in_every_unit() {
        for (value, expected) in [
            ("2H", Some(Duration::from_hours(2))),
            ("99999999M", Some(Duration::from_mins(99_999_999))),
            ("5S", Some(Duration::from_secs(5))),
            ("100m", Some(Duration::from_millis(100))),
            ("7u", Some(Duration::from_micros(7))),
            ("9n", Some(Duration::from_nanos(9))),
            ("", None),
            ("S", None),
            ("5", None),
            ("-1S", None),
            ("123456789S", None),
            ("5s", None),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert("grpc-timeout", value.parse().unwrap());
            assert_eq!(client_deadline(&headers), expected, "{value:?}");
        }
    }
}
