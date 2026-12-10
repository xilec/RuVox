//! Compiles the conformance suite macro against a stub engine.
//!
//! The environment variable is unset in every normal run, so the twelve
//! generated tests print a skip line and pass: this file proves the macro
//! expands and type-checks before an engine opts in.

mod common;

tts_engine::conformance::suite!(crate::common::Stub, "TTS_ENGINE_CONFORMANCE_STUB_BUNDLE");
tts_engine::conformance::timed_suite!(crate::common::Stub, "TTS_ENGINE_CONFORMANCE_STUB_BUNDLE");
