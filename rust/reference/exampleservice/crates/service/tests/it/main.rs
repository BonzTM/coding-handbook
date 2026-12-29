//! Tests of the service through its public surface.

#![expect(
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

mod auth;
mod cli;
mod contract;
mod issuer;
mod meters;
mod postgres;
mod process;
mod server;
mod support;
mod widgets;
