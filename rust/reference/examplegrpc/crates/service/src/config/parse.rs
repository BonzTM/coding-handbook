//! Parsers that several groups of settings share.

use std::{str::FromStr, time::Duration};

use jiff::SignedDuration;

/// Reads a positive duration with a unit, such as `15s`.
pub(super) fn duration(raw: &str) -> Result<Duration, String> {
    let parsed = SignedDuration::from_str(raw).map_err(|error| error.to_string())?;
    match Duration::try_from(parsed) {
        Ok(duration) if !duration.is_zero() => Ok(duration),
        _ => Err("must be greater than zero".to_owned()),
    }
}

/// Reads a share from 0 to 1.
pub(super) fn ratio(raw: &str) -> Result<f64, String> {
    match raw.parse() {
        Ok(ratio) if (0.0..=1.0).contains(&ratio) => Ok(ratio),
        _ => Err("must be a number from 0 to 1".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_must_be_positive_and_carry_a_unit() {
        assert_eq!(duration("1m30s"), Ok(Duration::from_secs(90)));
        for raw in ["0s", "-5s", "5", "soon"] {
            assert!(duration(raw).is_err(), "{raw} must be rejected");
        }
    }
}
