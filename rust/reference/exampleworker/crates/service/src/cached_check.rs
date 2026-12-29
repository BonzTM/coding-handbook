//! A dependency check whose answer is shared for a short time.

use std::time::Duration;

use tokio::{
    sync::Mutex,
    time::{Instant, timeout},
};

const CHECK_LIMIT: Duration = Duration::from_secs(1);
/// Probes can come from many places, and the dependency answers only one.
const CACHE_TIME: Duration = Duration::from_secs(1);

/// Last answer of a dependency to a readiness probe.
#[derive(Debug, Default)]
pub struct CachedCheck(Mutex<Option<(Instant, bool)>>);

impl CachedCheck {
    pub(crate) async fn answer(&self, check: impl Future<Output = bool>) -> bool {
        let mut last = self.0.lock().await;
        if let Some((at, answer)) = *last
            && at.elapsed() < CACHE_TIME
        {
            return answer;
        }
        let answer = timeout(CHECK_LIMIT, check).await.unwrap_or(false);
        *last = Some((Instant::now(), answer));
        answer
    }
}
