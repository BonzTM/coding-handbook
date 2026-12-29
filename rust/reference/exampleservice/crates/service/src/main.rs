//! Process entry point. Parses configuration and reports the exit status.

use std::process::ExitCode;

use clap::Parser;
use exampleservice::config::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    match exampleservice::run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            #[expect(
                clippy::print_stderr,
                reason = "startup can fail before logging is configured"
            )]
            {
                eprintln!("exampleservice: {error:#}");
            }
            ExitCode::FAILURE
        }
    }
}
