//! Process entry point. Parses configuration and reports the exit status.

use std::process::ExitCode;

use clap::Parser;
use examplegrpc::config::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    match examplegrpc::run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            #[expect(
                clippy::print_stderr,
                reason = "startup can fail before logging is configured"
            )]
            {
                eprintln!("examplegrpc: {error:#}");
            }
            ExitCode::FAILURE
        }
    }
}
