//! Reads widget records stored as JSON lines.
//!
//! Each non-blank line is one JSON object with an `id` and a `name`. Reading is
//! lazy, so memory use does not depend on the size of the input.
//!
//! ```
//! use examplecli::{ReadError, Records};
//!
//! let input = "{\"id\":\"w1\",\"name\":\"One\"}\n{\"id\":\"\"}\n";
//! let mut records = Records::new(input.as_bytes());
//!
//! let first = records.next().transpose()?;
//! assert_eq!(first.as_ref().map(|widget| widget.name()), Some("One"));
//!
//! let second = records.next().expect("the input has two lines");
//! assert!(matches!(second, Err(ReadError::Invalid { line: 2, .. })));
//! # Ok::<(), ReadError>(())
//! ```

use std::io::{self, BufRead, Read};

use serde::{Deserialize, Serialize};

/// A valid widget record. Only [`Records`] creates one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Widget {
    id: String,
    name: String,
}

impl Widget {
    /// Returns the identifier. Never empty, and free of control characters.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the display name. Never empty, and free of control characters.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A record as it is written, before any check.
#[derive(Debug, Deserialize)]
struct RawWidget {
    id: String,
    name: String,
}

/// Failure to read a record.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReadError {
    /// The line is not a valid record. Later lines can still be read.
    #[error("line {line}: {reason}")]
    Invalid {
        /// Line number, counted from 1.
        line: u64,
        /// What is wrong with the line.
        reason: String,
    },
    /// The input could not be read. The iterator ends after this error.
    #[error("cannot read input")]
    Io(#[from] io::Error),
}

/// Iterator over the records of an input.
#[derive(Debug)]
pub struct Records<R> {
    input: R,
    line: u64,
    finished: bool,
}

impl<R: BufRead> Records<R> {
    /// Longest accepted line, in bytes, including the line break.
    pub const MAX_LINE_BYTES: u64 = 64 * 1024;

    /// Reads records from `input`.
    pub fn new(input: R) -> Self {
        Self {
            input,
            line: 0,
            finished: false,
        }
    }

    /// Returns the next line, or `None` at the end of the input.
    fn next_line(&mut self) -> Result<Option<Vec<u8>>, ReadError> {
        let mut line = Vec::new();
        // The limit stops a file without line breaks from filling memory.
        let mut limited = self.input.by_ref().take(Self::MAX_LINE_BYTES);
        let read = limited.read_until(b'\n', &mut line)?;
        if read == 0 {
            return Ok(None);
        }
        self.line += 1;
        if limited.limit() == 0 && !line.ends_with(b"\n") {
            self.input.skip_until(b'\n')?;
            return Err(self.invalid("longer than 65536 bytes"));
        }
        Ok(Some(line))
    }

    fn next_record(&mut self) -> Result<Option<Widget>, ReadError> {
        while let Some(line) = self.next_line()? {
            if !line.trim_ascii().is_empty() {
                return self.parse(&line).map(Some);
            }
        }
        Ok(None)
    }

    fn parse(&self, line: &[u8]) -> Result<Widget, ReadError> {
        let raw: RawWidget =
            serde_json::from_slice(line).map_err(|error| self.invalid(&error.to_string()))?;
        for (field, value) in [("id", &raw.id), ("name", &raw.name)] {
            if value.is_empty() {
                return Err(self.invalid(&format!("{field} is empty")));
            }
            // A tab or a line break would forge columns and rows in the output.
            if value.chars().any(char::is_control) {
                return Err(self.invalid(&format!("{field} has a control character")));
            }
        }
        Ok(Widget {
            id: raw.id,
            name: raw.name,
        })
    }

    fn invalid(&self, reason: &str) -> ReadError {
        ReadError::Invalid {
            line: self.line,
            reason: reason.to_owned(),
        }
    }
}

impl<R: BufRead> Iterator for Records<R> {
    type Item = Result<Widget, ReadError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        let next = self.next_record().transpose();
        self.finished = matches!(next, None | Some(Err(ReadError::Io(_))));
        next
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn read(input: &str) -> Vec<Result<Widget, ReadError>> {
        Records::new(input.as_bytes()).collect()
    }

    #[test]
    fn blank_lines_count_but_are_not_records() {
        let records = read("\n{\"id\":\"a\",\"name\":\"A\"}\n  \nnope");
        let [Ok(widget), Err(ReadError::Invalid { line, .. })] = &records[..] else {
            panic!("expected one record and one error: {records:?}");
        };
        assert_eq!((widget.id(), *line), ("a", 4));
    }

    #[test]
    fn overlong_line_is_rejected_and_skipped() {
        let long = "x".repeat(200_000);
        let records = read(&format!("{long}\n{{\"id\":\"a\",\"name\":\"A\"}}\n"));
        assert!(matches!(
            records[0],
            Err(ReadError::Invalid { line: 1, .. })
        ));
        assert!(records[1].is_ok());
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn control_characters_are_rejected() {
        for name in ["a\\tb", "a\\nb", "\\u001b[31m"] {
            let records = read(&format!("{{\"id\":\"a\",\"name\":\"{name}\"}}"));
            assert!(
                matches!(records[..], [Err(ReadError::Invalid { .. })]),
                "{name}"
            );
        }
    }

    struct BrokenInput;

    impl io::Read for BrokenInput {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("disk removed"))
        }
    }

    #[test]
    fn input_failure_ends_the_iterator() {
        let mut records = Records::new(io::BufReader::new(BrokenInput));
        assert!(matches!(records.next(), Some(Err(ReadError::Io(_)))));
        assert!(records.next().is_none());
    }

    proptest! {
        #[test]
        fn arbitrary_input_never_panics_or_yields_empty_fields(input in ".{0,300}") {
            for widget in read(&input).into_iter().flatten() {
                prop_assert!(!widget.id().is_empty() && !widget.name().is_empty());
            }
        }
    }
}
