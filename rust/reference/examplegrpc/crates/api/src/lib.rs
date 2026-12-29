//! Types generated from `api/widget/v1/widget.proto`.

/// Version 1 of the widget contract.
pub mod widget_v1 {
    tonic::include_proto!("widget.v1");
}

/// Encoded descriptors of every contract, for the reflection API.
pub const DESCRIPTORS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/widget.bin"));
