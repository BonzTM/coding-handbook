//! The deployment environment and what it allows.

use std::str::FromStr;

use anyhow::ensure;

/// Name of the deployment environment, such as `production` or `staging`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment(String);

impl Environment {
    /// Returns the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Accepts an unsafe setting in `development` and `test` only.
    ///
    /// Every other name has the rules of production, so a misspelled name
    /// cannot open a service.
    ///
    /// # Errors
    ///
    /// Names the setting when the environment does not allow it.
    pub fn allow_unsafe(&self, setting: &str) -> anyhow::Result<()> {
        ensure!(
            matches!(self.as_str(), "development" | "test"),
            "{setting} is allowed only when APP_ENV is development or test, not {}",
            self.0
        );
        Ok(())
    }
}

impl FromStr for Environment {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, String> {
        let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        if raw.is_empty() || !raw.bytes().all(allowed) {
            return Err("must be a lower-case name".to_owned());
        }
        Ok(Self(raw.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_development_and_test_allow_unsafe_settings() {
        for (name, allowed) in [
            ("development", true),
            ("test", true),
            ("production", false),
            ("staging", false),
            ("dev", false),
        ] {
            let environment: Environment = name.parse().unwrap();
            assert_eq!(environment.allow_unsafe("X").is_ok(), allowed, "{name}");
        }
        for bad in ["", "Development", "a b"] {
            assert!(bad.parse::<Environment>().is_err(), "{bad:?}");
        }
    }
}
