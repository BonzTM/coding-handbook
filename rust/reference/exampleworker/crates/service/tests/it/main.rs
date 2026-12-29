//! Delivery guarantees of the worker.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "test helpers fail the test by panicking"
)]

mod consumer;
mod fakes;
mod outage;
mod postgres;
mod relay;
mod worker;
