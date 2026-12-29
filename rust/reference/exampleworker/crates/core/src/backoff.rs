use std::time::Duration;

/// Exponential backoff with full jitter.
///
/// Full jitter spreads retries over the whole window, so clients that failed
/// together do not retry together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    base: Duration,
    max: Duration,
}

impl Backoff {
    /// Builds a policy. A `max` below `base` is raised to `base`.
    #[must_use]
    pub fn new(base: Duration, max: Duration) -> Self {
        Self {
            base,
            max: max.max(base),
        }
    }

    /// Returns the longest wait after failed attempt number `attempt`,
    /// counted from 1.
    #[must_use]
    pub fn ceiling(&self, attempt: u32) -> Duration {
        let factor = 2_u32.saturating_pow(attempt.saturating_sub(1));
        self.base.saturating_mul(factor).min(self.max)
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

    const POLICY: Backoff = Backoff {
        base: Duration::from_millis(100),
        max: Duration::from_secs(1),
    };

    #[test]
    fn ceiling_doubles_until_the_maximum() {
        let ceilings: Vec<_> = (1..=6).map(|n| POLICY.ceiling(n).as_millis()).collect();
        assert_eq!(ceilings, [100, 200, 400, 800, 1000, 1000]);
    }

    proptest! {
        #[test]
        fn delay_never_exceeds_the_ceiling(attempt: u32, draw: f64) {
            prop_assume!(!draw.is_nan());
            prop_assert!(POLICY.delay(attempt, draw) <= POLICY.ceiling(attempt));
        }
    }
}
