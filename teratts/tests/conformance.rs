//! Conformance suite against a real TeraTTSv2 bundle.
//!
//! The suite skips when `TERATTS_BUNDLE` is unset, like the other bundle-gated
//! engine suites; point it at a verified bundle to run the twelve contract
//! rules against the engine.

tts_engine::conformance::suite!(teratts::Engine, "TERATTS_BUNDLE");
tts_engine::conformance::timed_suite!(teratts::Engine, "TERATTS_BUNDLE");
