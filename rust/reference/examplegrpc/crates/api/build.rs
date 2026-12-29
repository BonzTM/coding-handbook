//! Generates the gRPC types from `api/`.
//!
//! `protox` compiles the contract in Rust, so contributors do not install
//! `protoc`. The output is never committed, so it cannot drift.

use std::{env, error::Error, fs, path::PathBuf};

use prost::Message;

const API: &str = "../../api";
const WIDGET: &str = "../../api/widget/v1/widget.proto";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={API}");
    let descriptors = protox::compile([WIDGET], [API])?;
    let output = PathBuf::from(env::var("OUT_DIR")?).join("widget.bin");
    fs::write(output, descriptors.encode_to_vec())?;
    tonic_prost_build::configure()
        .emit_rerun_if_changed(false)
        .compile_fds(descriptors)?;
    Ok(())
}
