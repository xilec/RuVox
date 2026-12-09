//! The `ttsd` sidecar's engine data.
//!
//! The subprocess driver itself lives in the parent module; this module holds
//! the sidecar's text contract and chunk bound, because the Python engine has
//! no Rust crate to declare them.

pub mod profile;
