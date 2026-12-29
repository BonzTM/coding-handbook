//! Health check for a container that has no shell and no HTTP client.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

use anyhow::{Context, ensure};

const LIMIT: Duration = Duration::from_secs(2);

/// Asks the process in this container whether it is alive.
///
/// # Errors
///
/// Fails when nothing answers in time, or with another status than 200.
pub(crate) fn check(port: u16) -> anyhow::Result<()> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, LIMIT).context("connect")?;
    stream.set_read_timeout(Some(LIMIT))?;
    stream.write_all(b"GET /livez HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")?;
    let mut status = [0; b"HTTP/1.1 200".len()];
    stream.read_exact(&mut status).context("read the status")?;
    ensure!(&status == b"HTTP/1.1 200", "the service is not alive");
    Ok(())
}
