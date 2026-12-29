//! Secrets, which have no command line flag.

use secrecy::SecretString;

/// Reads one environment variable. The parameter lets a test supply a secret.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Reads the environment of the process.
#[must_use]
pub fn from_process(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Reads a secret. An empty variable is a common deployment mistake, so it
/// counts as missing.
///
/// # Errors
///
/// Names the variable when it is missing.
pub(super) fn secret(environment: Lookup<'_>, name: &str) -> anyhow::Result<SecretString> {
    let value = environment(name).filter(|value| !value.is_empty());
    value
        .map(SecretString::from)
        .ok_or_else(|| anyhow::anyhow!("{name} is required"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_secret_counts_as_missing() {
        assert!(secret(&|_| Some("s".to_owned()), "KEY").is_ok());
        for value in [None, Some(String::new())] {
            let error = secret(&|_| value.clone(), "KEY").unwrap_err();
            assert_eq!(error.to_string(), "KEY is required");
        }
    }
}
