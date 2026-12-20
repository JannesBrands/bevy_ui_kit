//! Interactive WASM widget samples for `bevy_ui_kit`.
//!
//! The sample runtime is compiled once per design-system family
//! (`family-foundation`, `family-material`, `family-cupertino`) and selects a
//! sample at runtime through the `?sample=<id>` query parameter.

#![allow(
    missing_docs,
    dead_code,
    unused_imports,
    unused_mut,
    unused_variables,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    clippy::restriction
)]

pub mod runtime;
pub mod samples;
pub mod ui;
