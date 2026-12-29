//! Tests of the server through a real client and socket.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

mod calls;
mod issuer;
mod meters;
mod process;
mod support;
mod tls;
