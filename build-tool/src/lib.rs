//! Utilities shared by the native build scripts and native control plugins.
mod contracts;
pub use contracts::{generate_controls, Contract};

/// Location of the framework matching the build tool's pinned Git revision.
pub fn framework_root() -> &'static std::path::Path {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
}
