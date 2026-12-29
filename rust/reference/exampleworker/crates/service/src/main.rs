//! Process entry point. Parses configuration and reports the exit status.

use std::process::ExitCode;

use clap::Parser;
use exampleworker::config::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    // The future of a whole process is too large for the stack.
    match Box::pin(exampleworker::run(Cli::parse())).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            #[expect(
                clippy::print_stderr,
                reason = "startup can fail before logging is configured"
            )]
            {
                eprintln!("exampleworker: {error:#}");
            }
            ExitCode::FAILURE
        }
    }
}
