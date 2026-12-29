//! Supervision of the long-running parts of the process.

use std::time::Duration;

use anyhow::{Context, ensure};
use tokio::{task::JoinSet, time::timeout};
use tracing::info;

use crate::shutdown::Shutdown;

/// Parts of the process that run until it stops.
#[derive(Debug, Default)]
pub(crate) struct Tasks(JoinSet<anyhow::Result<()>>);

impl Tasks {
    /// Starts a part. It must end only after the stop, or when it fails.
    pub(crate) fn spawn(
        &mut self,
        part: impl Future<Output = anyhow::Result<()>> + Send + 'static,
    ) {
        self.0.spawn(part);
    }

    /// Runs until the stop, and then lets every part finish. What remains after
    /// `grace` is cancelled.
    ///
    /// A part that ends early also stops the process. It must not continue
    /// without that part.
    ///
    /// # Errors
    ///
    /// Fails when a part fails or ends early, or when work remains.
    pub(crate) async fn run(mut self, shutdown: &Shutdown, grace: Duration) -> anyhow::Result<()> {
        let first = self.0.join_next();
        let first = shutdown.stop.run_until_cancelled(first).await.flatten();
        // A part can end between the stop and this line. That is not early.
        let early = !shutdown.stop.is_cancelled();
        shutdown.now();

        info!(?grace, "draining");
        let drained = timeout(grace, finish(self.0)).await;
        first.map_or(Ok(()), settle)?;
        ensure!(!early, "a part of the process ended early");
        drained.context("the grace period ended with work in flight")?
    }
}

async fn finish(mut parts: JoinSet<anyhow::Result<()>>) -> anyhow::Result<()> {
    while let Some(ended) = parts.join_next().await {
        settle(ended)?;
    }
    Ok(())
}

/// The panic hook has logged the place of a panic. The text of this error is
/// not used, because it holds the message.
fn settle(ended: Result<anyhow::Result<()>, tokio::task::JoinError>) -> anyhow::Result<()> {
    ended.ok().context("a part of the process panicked")?
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use anyhow::bail;

    use super::*;

    const GRACE: Duration = Duration::from_secs(15);

    #[tokio::test(start_paused = true)]
    async fn a_part_that_ends_early_stops_the_process() {
        let ended = async { Ok(()) };
        let failed = async { bail!("broken") };
        for (part, expected) in [
            (tokio::spawn(ended), "a part of the process ended early"),
            (tokio::spawn(failed), "broken"),
        ] {
            let (shutdown, mut tasks) = (Shutdown::default(), Tasks::default());
            tasks.spawn(async move { part.await? });
            let stop = shutdown.stop.clone();
            tasks.spawn(async move {
                stop.cancelled().await;
                Ok(())
            });
            let error = tasks.run(&shutdown, GRACE).await.unwrap_err();
            assert_eq!(error.to_string(), expected);
        }
    }

    /// The stop and the end of a part can arrive together.
    #[tokio::test(start_paused = true)]
    async fn a_part_that_ends_with_the_stop_is_not_early() {
        let (shutdown, mut tasks) = (Shutdown::default(), Tasks::default());
        let stop = shutdown.stop.clone();
        tasks.spawn(async move {
            stop.cancel();
            Ok(())
        });
        tasks.run(&shutdown, GRACE).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn work_that_does_not_finish_is_cancelled_after_the_grace_period() {
        let (shutdown, mut tasks) = (Shutdown::default(), Tasks::default());
        tasks.spawn(pending());
        shutdown.now();
        let error = tasks.run(&shutdown, GRACE).await.unwrap_err();
        assert!(error.to_string().contains("work in flight"));
    }
}
