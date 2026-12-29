//! Process entry point. Parses configuration and reports the exit status.

use std::{error::Error, process::ExitCode};

use clap::Parser;
use exampleservice::config::Cli;
use tracing::{dispatcher, error};

#[tokio::main]
async fn main() -> ExitCode {
    // The future of a whole process is too large for the stack.
    let Err(failure) = Box::pin(exampleservice::run(Cli::parse())).await else {
        return ExitCode::SUCCESS;
    };
    if dispatcher::has_been_set() {
        let error: &(dyn Error + 'static) = failure.as_ref();
        error!(error_type = "process", error, "process failed");
    } else {
        #[expect(
            clippy::print_stderr,
            reason = "startup can fail before logging is configured"
        )]
        {
            eprintln!("exampleservice: {failure:#}");
        }
    }
    ExitCode::FAILURE
}
