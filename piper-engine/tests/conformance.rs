//! Conformance suite against a real Piper voice bundle.
//!
//! The suite skips when `PIPER_BUNDLE` is unset, like the other bundle-gated
//! engine suites; point it at a voice directory carrying a verified
//! `manifest.json` to run the twelve contract rules against the engine.

tts_engine::conformance::suite!(piper_engine::PiperEngine, "PIPER_BUNDLE");
