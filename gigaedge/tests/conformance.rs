//! Conformance suite against a real GigaEdge bundle.
//!
//! The suite skips when `GIGAEDGE_BUNDLE` is unset, like the other
//! bundle-gated engine suites; point it at a verified bundle to run the twelve
//! contract rules against the engine.

tts_engine::conformance::suite!(gigaedge::Engine, "GIGAEDGE_BUNDLE");
tts_engine::conformance::timed_suite!(gigaedge::Engine, "GIGAEDGE_BUNDLE");
