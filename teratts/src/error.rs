//! Typed engine errors.
//!
//! The shared engine contract owns the enum: every in-process engine reports
//! the same seven variants with the same developer-facing messages, so the
//! application adapter maps one type. This module only re-exports it under the
//! crate's public name.

pub use tts_engine::Error;

/// Crate result alias.
pub type Result<T> = std::result::Result<T, Error>;
