//! Time budgets of a stop.

use std::time::Duration;

use clap::Args;

use super::parse::duration;

/// Time budgets of a stop. Together with the time to close resources, they must
/// stay below the termination grace period of the platform.
#[derive(Debug, Clone, Args)]
pub struct ShutdownConfig {
    /// Time to serve new requests after a stop signal, while load balancers
    /// remove this instance.
    #[arg(
        long = "shutdown-drain-delay",
        env = "SHUTDOWN_DRAIN_DELAY",
        default_value = "5s",
        value_parser = duration
    )]
    pub drain_delay: Duration,
    /// Time for accepted work to finish after that.
    #[arg(
        long = "shutdown-grace",
        env = "SHUTDOWN_GRACE",
        default_value = "15s",
        value_parser = duration
    )]
    pub grace: Duration,
}
