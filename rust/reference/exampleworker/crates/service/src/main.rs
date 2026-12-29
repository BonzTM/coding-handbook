//! Process entry point. Parses configuration and reports the exit status.

use std::process::ExitCode;

use clap::Parser;
use exampleworker::config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    match exampleworker::run(Config::parse()).await {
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
