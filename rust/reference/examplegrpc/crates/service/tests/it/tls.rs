//! Transport security with certificates generated for each test.

use std::{fs, path::Path, time::Duration};

use examplegrpc_api::widget_v1::{ListWidgetsRequest, widget_service_client::WidgetServiceClient};
use examplegrpc_core::MemoryStore;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use tokio::{io::AsyncReadExt, net::TcpStream, time::timeout};
use tonic::transport::{Certificate, ClientTlsConfig, Endpoint, Identity};

use crate::support::{Running, start};

struct Authority(CertifiedIssuer<'static, KeyPair>);

impl Authority {
    fn new() -> Self {
        let mut params = CertificateParams::new(Vec::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        Self(CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap())
    }

    fn pem(&self) -> String {
        self.0.pem()
    }

    /// Returns a certificate and its key, both as PEM.
    fn issue(&self) -> (String, String) {
        let key = KeyPair::generate().unwrap();
        let params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        let certificate = params.signed_by(&key, &self.0).unwrap();
        (certificate.pem(), key.serialize_pem())
    }
}

async fn start_mtls(authority: &Authority, folder: &Path) -> Running {
    let (cert, key) = authority.issue();
    let write = |name: &str, content: &str| {
        let path = folder.join(name);
        fs::write(&path, content).unwrap();
        path.display().to_string()
    };
    let flags = [
        format!("--tls-cert-file={}", write("server.pem", &cert)),
        format!("--tls-key-file={}", write("server.key", &key)),
        format!("--tls-client-ca-file={}", write("ca.pem", &authority.pem())),
        "--app-env=test".to_owned(),
        "--auth-mode=local-dev".to_owned(),
        "--tls-handshake-timeout=100ms".to_owned(),
    ];
    let flags: Vec<_> = flags.iter().map(String::as_str).collect();
    start(MemoryStore::default(), &flags).await.unwrap()
}

async fn call(server: &Running, tls: ClientTlsConfig) -> Result<(), String> {
    let endpoint = Endpoint::from_shared(format!("https://localhost:{}", server.addr.port()));
    let endpoint = endpoint.unwrap().tls_config(tls).unwrap();
    let channel = endpoint
        .connect()
        .await
        .map_err(|error| format!("{error:?}"))?;
    WidgetServiceClient::new(channel)
        .list_widgets(ListWidgetsRequest::default())
        .await
        .map(|_| ())
        .map_err(|status| format!("{status:?}"))
}

#[tokio::test]
async fn only_clients_with_a_trusted_certificate_connect() {
    let folder = tempfile::tempdir().unwrap();
    let (trusted, other) = (Authority::new(), Authority::new());
    let server = start_mtls(&trusted, folder.path()).await;
    let base = ClientTlsConfig::new().ca_certificate(Certificate::from_pem(trusted.pem()));
    let identity = |(cert, key)| Identity::from_pem(cert, key);

    let accepted = base.clone().identity(identity(trusted.issue()));
    assert_eq!(call(&server, accepted).await, Ok(()));
    let foreign = base.clone().identity(identity(other.issue()));
    assert!(call(&server, foreign).await.is_err());
    assert!(call(&server, base).await.is_err());
}

#[tokio::test]
async fn clients_that_never_start_the_handshake_are_disconnected() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_mtls(&Authority::new(), folder.path()).await;
    let mut silent = TcpStream::connect(server.addr).await.unwrap();
    let mut received = Vec::new();
    // Returns only when the server closes the connection.
    let closed = silent.read_to_end(&mut received);
    timeout(Duration::from_secs(10), closed).await.unwrap().ok();
}

#[tokio::test]
async fn unreadable_key_material_stops_startup() {
    let flags = [
        "--tls-mode=tls",
        "--tls-cert-file=/nonexistent/server.pem",
        "--tls-key-file=/nonexistent/server.key",
        "--app-env=test",
        "--auth-mode=local-dev",
    ];
    let Err(error) = start(MemoryStore::default(), &flags).await else {
        panic!("the server must not fall back to plaintext");
    };
    assert!(format!("{error:#}").contains("TLS_CERT_FILE"));
}

#[tokio::test]
async fn defaults_demand_tls_and_a_token() {
    for (flags, key) in [
        (
            &["--app-env=test", "--auth-mode=local-dev"][..],
            "TLS_CLIENT_CA_FILE",
        ),
        // Production is the default environment, and it needs a caller.
        (
            &["--tls-mode=plaintext", "--auth-mode=local-dev"][..],
            "APP_ENV",
        ),
        (&["--tls-mode=plaintext"][..], "AUTH_TOKEN"),
        (&["--tls-mode=plaintext", "--auth-token="][..], "AUTH_TOKEN"),
        (
            &["--tls-mode=plaintext", "--auth-token=hunter2"][..],
            "AUTH_TOKEN",
        ),
    ] {
        let Err(error) = start(MemoryStore::default(), flags).await else {
            panic!("{key} must be required");
        };
        let message = format!("{error:#}");
        assert!(message.contains(key));
        assert!(!message.contains("hunter2"));
    }
}
