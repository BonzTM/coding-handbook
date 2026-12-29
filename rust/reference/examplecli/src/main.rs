//! Command line for widget records.
//!
//! Results go to standard output and diagnostics to standard error. The exit
//! status is 0 on success, 1 when a record that was read is invalid, and 2 on
//! failure.

use std::{
    fmt,
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, ErrorKind, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};
use examplecli::{ReadError, Records};
use serde::Serialize;

const INVALID_RECORDS: u8 = 1;
// Clap uses the same status for usage errors.
const FAILURE: u8 = 2;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Report invalid records and count valid ones.
    Check {
        /// Output format.
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
        /// File to read. Reads standard input when omitted or `-`.
        file: Option<PathBuf>,
    },
    /// Print one `id<TAB>name` line for each valid record.
    List {
        /// File to read. Reads standard input when omitted or `-`.
        file: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Debug, Default, Serialize)]
struct Summary {
    valid: u64,
    invalid: u64,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut out = BufWriter::new(io::stdout().lock());
    let mut diagnostics = io::stderr().lock();
    let result = run(cli.command, &mut out, &mut diagnostics).and_then(|summary| {
        still_open(out.flush())?;
        Ok(summary)
    });
    match result {
        Ok(Summary { invalid: 0, .. }) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(INVALID_RECORDS),
        Err(error) => {
            diagnose(&mut diagnostics, format_args!("examplecli: {error:#}"));
            ExitCode::from(FAILURE)
        }
    }
}

fn run(
    command: Command,
    out: &mut impl Write,
    diagnostics: &mut impl Write,
) -> anyhow::Result<Summary> {
    match command {
        Command::Check { format, file } => check(open(file.as_deref())?, format, out, diagnostics),
        Command::List { file } => list(open(file.as_deref())?, out, diagnostics),
    }
}

fn check(
    input: impl BufRead,
    format: Format,
    out: &mut impl Write,
    diagnostics: &mut impl Write,
) -> anyhow::Result<Summary> {
    let mut summary = Summary::default();
    for record in Records::new(input) {
        match record {
            Ok(_) => summary.valid += 1,
            Err(error) => report(error, &mut summary, diagnostics)?,
        }
    }
    match format {
        Format::Text => {
            still_open(writeln!(
                out,
                "{} valid, {} invalid",
                summary.valid, summary.invalid
            ))?;
        }
        Format::Json => {
            still_open(writeln!(out, "{}", serde_json::to_string(&summary)?))?;
        }
    }
    Ok(summary)
}

fn list(
    input: impl BufRead,
    out: &mut impl Write,
    diagnostics: &mut impl Write,
) -> anyhow::Result<Summary> {
    let mut summary = Summary::default();
    for record in Records::new(input) {
        match record {
            Ok(widget) => {
                summary.valid += 1;
                if !still_open(writeln!(out, "{}\t{}", widget.id(), widget.name()))? {
                    break;
                }
            }
            Err(error) => report(error, &mut summary, diagnostics)?,
        }
    }
    Ok(summary)
}

/// Counts and prints an invalid record. Any other error stops the command.
fn report(
    error: ReadError,
    summary: &mut Summary,
    diagnostics: &mut impl Write,
) -> anyhow::Result<()> {
    if !matches!(error, ReadError::Invalid { .. }) {
        return Err(error.into());
    }
    summary.invalid += 1;
    diagnose(diagnostics, format_args!("{error}"));
    Ok(())
}

/// Prints one line for a person. The exit status carries the result, so a
/// closed or full standard error must not change it.
fn diagnose(diagnostics: &mut impl Write, line: fmt::Arguments<'_>) {
    drop(writeln!(diagnostics, "{line}"));
}

/// Returns `false` when the reader closed the pipe. `head` does that on
/// purpose, so it ends the output and is not a failure.
fn still_open(written: io::Result<()>) -> io::Result<bool> {
    match written {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(error),
    }
}

fn open(path: Option<&Path>) -> anyhow::Result<Box<dyn BufRead>> {
    match path {
        None => Ok(Box::new(io::stdin().lock())),
        Some(path) if path == Path::new("-") => Ok(Box::new(io::stdin().lock())),
        Some(path) => {
            let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
            Ok(Box::new(BufReader::new(file)))
        }
    }
}
