//! Settings of transport security.

use std::{path::PathBuf, time::Duration};

use anyhow::Context;
use clap::{Args, ValueEnum};

use super::parse::duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum TlsMode {
    Mtls,
    Tls,
    Plaintext,
}

#[derive(Debug, Args)]
pub(super) struct TlsArgs {
    /// Transport security. Use `plaintext` only behind a mesh or locally.
    #[arg(
        long = "tls-mode",
        env = "TLS_MODE",
        value_enum,
        default_value = "mtls"
    )]
    mode: TlsMode,
    /// PEM certificate chain of the server.
    #[arg(long = "tls-cert-file", env = "TLS_CERT_FILE")]
    cert_file: Option<PathBuf>,
    /// PEM private key of the server.
    #[arg(long = "tls-key-file", env = "TLS_KEY_FILE")]
    key_file: Option<PathBuf>,
    /// PEM bundle of the authorities that sign client certificates.
    #[arg(long = "tls-client-ca-file", env = "TLS_CLIENT_CA_FILE")]
    client_ca_file: Option<PathBuf>,
    /// Time allowed for a TLS handshake.
    #[arg(long = "tls-handshake-timeout", env = "TLS_HANDSHAKE_TIMEOUT", default_value = "5s", value_parser = duration)]
    handshake_timeout: Duration,
}

/// The server's TLS material and limits.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// PEM certificate chain.
    pub cert_file: PathBuf,
    /// PEM private key.
    pub key_file: PathBuf,
    /// PEM client authorities. Present when clients must show a certificate.
    pub client_ca_file: Option<PathBuf>,
    /// Time allowed for a handshake.
    pub handshake_timeout: Duration,
}

impl TlsArgs {
    pub(super) fn validate(self) -> anyhow::Result<Option<TlsConfig>> {
        if self.mode == TlsMode::Plaintext {
            return Ok(None);
        }
        let client_ca_file = match self.mode {
            TlsMode::Mtls => Some(
                self.client_ca_file
                    .context("TLS_CLIENT_CA_FILE is required when TLS_MODE=mtls")?,
            ),
            TlsMode::Tls | TlsMode::Plaintext => None,
        };
        Ok(Some(TlsConfig {
            cert_file: self
                .cert_file
                .context("TLS_CERT_FILE is required unless TLS_MODE=plaintext")?,
            key_file: self
                .key_file
                .context("TLS_KEY_FILE is required unless TLS_MODE=plaintext")?,
            client_ca_file,
            handshake_timeout: self.handshake_timeout,
        }))
    }
}
