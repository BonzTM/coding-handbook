use std::time::Duration;

/// Exponential backoff with full jitter.
///
/// Full jitter spreads retries over the whole window, so clients that failed
/// together do not retry together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    base: Duration,
    factor: u32,
    max: Duration,
}

impl Backoff {
    /// Builds a policy whose ceiling starts at `base`, grows by `factor`, and
    /// ends at `max`.
    #[must_use]
    pub const fn new(base: Duration, factor: u32, max: Duration) -> Self {
        Self { base, factor, max }
    }

    /// Returns the longest wait after failed attempt number `attempt`,
    /// counted from 1.
    #[must_use]
    pub fn ceiling(&self, attempt: u32) -> Duration {
        let growth = self.factor.saturating_pow(attempt.saturating_sub(1));
        self.base.saturating_mul(growth).min(self.max)
    }

    /// Returns the wait for a random draw between 0 and 1.
    ///
    /// The caller supplies the randomness, so tests need no seed.
    #[must_use]
    pub fn delay(&self, attempt: u32, draw: f64) -> Duration {
        self.ceiling(attempt).mul_f64(draw.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const POLICY: Backoff = Backoff::new(Duration::from_secs(1), 4, Duration::from_mins(1));

    #[test]
    fn ceiling_grows_until_the_maximum() {
        let ceilings: Vec<_> = (1..=5).map(|n| POLICY.ceiling(n).as_secs()).collect();
        assert_eq!(ceilings, [1, 4, 16, 60, 60]);
    }

    proptest! {
        #[test]
        fn delay_never_exceeds_the_ceiling(attempt: u32, draw: f64) {
            prop_assume!(!draw.is_nan());
            prop_assert!(POLICY.delay(attempt, draw) <= POLICY.ceiling(attempt));
        }
    }
}
