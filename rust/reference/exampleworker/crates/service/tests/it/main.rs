//! Delivery guarantees of the worker.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

mod consumer;
mod process;
mod relay;
mod support;
