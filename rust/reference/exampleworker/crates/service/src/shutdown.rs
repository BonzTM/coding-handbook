//! Turns process signals into an ordered stop.

use std::{io, process, time::Duration};

use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

// Shells report 128 + SIGINT when a user interrupts a process.
const FORCED_EXIT: i32 = 130;

/// The two steps of a stop.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shutdown {
    /// Cancelled by the first signal. The process reports "not ready" and still
    /// accepts work, because a load balancer needs time to notice.
    pub(crate) draining: CancellationToken,
    /// Cancelled after the drain delay. The process accepts no more work.
    pub(crate) stop: CancellationToken,
}

impl Shutdown {
    /// Listens for SIGTERM and SIGINT.
    ///
    /// Call this before any other work. Process 1 of a container ignores a
    /// signal that has no handler.
    ///
    /// A second signal ends the process at once, so an operator can always stop
    /// a drain that hangs.
    ///
    /// # Errors
    ///
    /// Fails when a handler cannot be installed.
    pub(crate) fn on_signal(delay: Duration) -> io::Result<Self> {
        let mut terminate = signal(SignalKind::terminate())?;
        let mut interrupt = signal(SignalKind::interrupt())?;
        let shutdown = Self::default();
        let trigger = shutdown.clone();
        tokio::spawn(async move {
            wait(&mut terminate, &mut interrupt).await;
            info!(?delay, "stop requested");
            trigger.draining.cancel();
            tokio::select! {
                () = tokio::time::sleep(delay) => trigger.stop.cancel(),
                () = wait(&mut terminate, &mut interrupt) => force(),
            }
            wait(&mut terminate, &mut interrupt).await;
            force();
        });
        Ok(shutdown)
    }

    /// Stops without a drain delay, because a part of the process has failed.
    pub(crate) fn now(&self) {
        self.draining.cancel();
        self.stop.cancel();
    }
}

fn force() {
    warn!("second stop signal; exiting without draining");
    process::exit(FORCED_EXIT);
}

async fn wait(terminate: &mut Signal, interrupt: &mut Signal) {
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
}
