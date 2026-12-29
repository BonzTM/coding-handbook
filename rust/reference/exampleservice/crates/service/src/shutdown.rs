//! Turns process signals into cancellation.

use std::process;

use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

// Shells report 128 + SIGINT when a user interrupts a process.
const FORCED_EXIT: i32 = 130;

/// Returns a token that is cancelled by the first SIGTERM or SIGINT.
///
/// A second signal ends the process at once, so an operator can always stop a
/// drain that hangs.
pub(crate) fn on_signal() -> CancellationToken {
    let stop = CancellationToken::new();
    let trigger = stop.clone();
    tokio::spawn(async move {
        let handlers = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        );
        let (Ok(mut terminate), Ok(mut interrupt)) = handlers else {
            error!("cannot install signal handlers; stopping");
            trigger.cancel();
            return;
        };
        wait(&mut terminate, &mut interrupt).await;
        info!("stop requested");
        trigger.cancel();
        wait(&mut terminate, &mut interrupt).await;
        warn!("second stop signal; exiting without draining");
        process::exit(FORCED_EXIT);
    });
    stop
}

async fn wait(terminate: &mut Signal, interrupt: &mut Signal) {
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
}
