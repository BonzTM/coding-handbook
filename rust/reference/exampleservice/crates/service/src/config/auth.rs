//! Settings that decide who may call the service.

use anyhow::{Context, ensure};
use clap::{ArgAction, Args};
use reqwest::Url;

use super::environment::Environment;

#[derive(Debug, Args)]
pub(super) struct AuthArgs {
    /// Whether requests need a token. `false` accepts every request.
    #[arg(
        long = "auth-enabled",
        env = "AUTH_ENABLED",
        default_value = "true",
        action = ArgAction::Set
    )]
    enabled: bool,
    /// Required token issuer. Its discovery document names the key set.
    #[arg(long = "auth-issuer", env = "AUTH_ISSUER")]
    issuer: Option<String>,
    /// Required token audience.
    #[arg(long = "auth-audience", env = "AUTH_AUDIENCE")]
    audience: Option<String>,
    /// URL of the JSON Web Key Set. Replaces discovery from the issuer.
    #[arg(long = "auth-jwks-url", env = "AUTH_JWKS_URL")]
    jwks_url: Option<Url>,
}

/// How callers are identified.
#[derive(Debug, Clone)]
pub enum AuthConfig {
    /// Every request acts as one fixed local principal.
    Disabled,
    /// Callers present a token signed by the issuer.
    Tokens(TokenConfig),
}

/// Token verification settings.
#[derive(Debug, Clone)]
pub struct TokenConfig {
    /// Required token issuer, compared as text.
    pub issuer: String,
    /// Required token audience.
    pub audience: String,
    /// Where the signing keys come from.
    pub keys: KeySource,
}

/// Location of the issuer's signing keys.
#[derive(Debug, Clone)]
pub enum KeySource {
    /// Discovery document that names the key set.
    Discovery(Url),
    /// The key set itself.
    KeySet(Url),
}

impl AuthArgs {
    pub(super) fn validate(self, app: &Environment) -> anyhow::Result<AuthConfig> {
        if !self.enabled {
            app.allow_unsafe("AUTH_ENABLED=false")?;
            return Ok(AuthConfig::Disabled);
        }
        let audience = self.audience.filter(|text| !text.is_empty());
        let issuer = self.issuer.filter(|text| !text.is_empty());
        let issuer = issuer.context("AUTH_ISSUER is required")?;
        let keys = match self.jwks_url {
            Some(url) => KeySource::KeySet(trusted("AUTH_JWKS_URL", url)?),
            None => KeySource::Discovery(discovery(&issuer)?),
        };
        Ok(AuthConfig::Tokens(TokenConfig {
            issuer,
            audience: audience.context("AUTH_AUDIENCE is required")?,
            keys,
        }))
    }
}

/// Requires TLS, because whoever can change the keys can sign any token.
///
/// # Errors
///
/// Fails for a URL without TLS that leaves this machine.
pub(crate) fn trusted(name: &str, url: Url) -> anyhow::Result<Url> {
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && loopback),
        "{name} must use https"
    );
    Ok(url)
}

/// Keeps the issuer itself as text, because parsing can add a slash to it.
fn discovery(issuer: &str) -> anyhow::Result<Url> {
    let url = Url::parse(issuer).context("AUTH_ISSUER is not a URL")?;
    let mut url = trusted("AUTH_ISSUER", url)?;
    url.path_segments_mut()
        .ok()
        .context("AUTH_ISSUER cannot be a base URL")?
        .pop_if_empty()
        .extend([".well-known", "openid-configuration"]);
    Ok(url)
}
