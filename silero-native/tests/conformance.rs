//! Conformance suite against a real Silero v5 bundle.
//!
//! The suite skips when `SILERO_NATIVE_BUNDLE` is unset, like the other
//! bundle-gated engine suites; point it at a verified bundle to run the twelve
//! contract rules against the engine.

tts_engine::conformance::suite!(silero_native::SileroNative, "SILERO_NATIVE_BUNDLE");
