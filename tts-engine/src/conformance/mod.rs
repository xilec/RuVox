//! The conformance suite: guarantees G1–G12 as named tests.
//!
//! # Host use cases
//!
//! The scenarios are chosen against the list of host use cases below, not
//! against a line-coverage number: cold load, missing or corrupt bundle, voice
//! discovery, unknown voice, short text, long progressive text, paragraph
//! pauses, spans, empty text, cancel before and mid-stream, reuse after cancel,
//! sequential calls, `Send`, adversarial UTF-8 and a self-cancelling sink. The
//! suite must exercise at least 80% of the list (it currently covers all of it);
//! a use case added to the list needs a scenario in the matching rule.
//!
//! # Opting in
//!
//! ```ignore
//! tts_engine::conformance::suite!(gigaedge::Engine, "GIGAEDGE_BUNDLE");
//! ```
//!
//! The macro expands to a module `conformance` with one `#[test]` per rule. The
//! bundle is loaded once per test binary; the environment variable names the
//! bundle directory and the tests print a skip line and pass when it is unset.
//! A failure names the rule it broke:
//!
//! ```text
//! failures:
//!     conformance::g4_progressive_emission
//!     conformance::g5_cancellation
//! ```

mod report;
mod rules;
mod support;
mod timed;

pub use report::Report;
pub use rules::{
    g1_output_format_and_rate, g2_accounting_and_completeness, g3_engine_owned_processing,
    g4_progressive_emission, g5_cancellation, g6_validation_order, g7_voices, g8_input_contract,
    g9_sink_contract, g10_threading, g11_bundle_integrity, g12_no_panics,
};

pub use timed::{
    t1_word_shape_and_codepoints, t2_audio_parity, t3_cancellation, t4_progress_accounting,
};

/// Declares the twelve conformance tests for one engine.
///
/// ```ignore
/// tts_engine::conformance::suite!(gigaedge::Engine, "GIGAEDGE_BUNDLE");
/// ```
///
/// The first argument is the engine type, the second the environment variable
/// that points at a verified bundle. The engine is loaded lazily, once for the
/// whole test binary, and every test prints a skip line instead of failing when
/// the variable is unset.
#[macro_export]
macro_rules! suite {
    ($engine:ty, $env:literal) => {
        mod conformance {
            static ENGINE: ::std::sync::OnceLock<
                ::std::result::Result<::std::sync::Mutex<$engine>, ::std::string::String>,
            > = ::std::sync::OnceLock::new();

            fn run(
                id: &'static str,
                rule: fn(&mut $engine) -> ::std::result::Result<(), $crate::conformance::Report>,
            ) {
                let path = match ::std::env::var_os($env) {
                    ::std::option::Option::Some(path) => ::std::path::PathBuf::from(path),
                    ::std::option::Option::None => {
                        eprintln!("skipping [{id}]: {} is not set", $env);
                        return;
                    }
                };
                let loaded = ENGINE.get_or_init(|| {
                    <$engine as $crate::StreamingEngine>::load(&path)
                        .map(::std::sync::Mutex::new)
                        .map_err(|error| error.to_string())
                });
                let engine = match loaded {
                    ::std::result::Result::Err(message) => {
                        panic!("[{id}] the engine failed to load: {message}")
                    }
                    ::std::result::Result::Ok(engine) => engine,
                };
                let mut engine = engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let ::std::result::Result::Err(report) = rule(&mut engine) {
                    panic!("\n{}", report.render());
                }
            }

            #[test]
            fn g1_output_format_and_rate() {
                run(
                    "G1",
                    $crate::conformance::g1_output_format_and_rate::<$engine>,
                );
            }

            #[test]
            fn g2_accounting_and_completeness() {
                run(
                    "G2",
                    $crate::conformance::g2_accounting_and_completeness::<$engine>,
                );
            }

            #[test]
            fn g3_engine_owned_processing() {
                run(
                    "G3",
                    $crate::conformance::g3_engine_owned_processing::<$engine>,
                );
            }

            #[test]
            fn g4_progressive_emission() {
                run(
                    "G4",
                    $crate::conformance::g4_progressive_emission::<$engine>,
                );
            }

            #[test]
            fn g5_cancellation() {
                run("G5", $crate::conformance::g5_cancellation::<$engine>);
            }

            #[test]
            fn g6_validation_order() {
                run("G6", $crate::conformance::g6_validation_order::<$engine>);
            }

            #[test]
            fn g7_voices() {
                run("G7", $crate::conformance::g7_voices::<$engine>);
            }

            #[test]
            fn g8_input_contract() {
                run("G8", $crate::conformance::g8_input_contract::<$engine>);
            }

            #[test]
            fn g9_sink_contract() {
                run("G9", $crate::conformance::g9_sink_contract::<$engine>);
            }

            #[test]
            fn g10_threading() {
                run("G10", $crate::conformance::g10_threading::<$engine>);
            }

            #[test]
            fn g11_bundle_integrity() {
                run("G11", $crate::conformance::g11_bundle_integrity::<$engine>);
            }

            #[test]
            fn g12_no_panics() {
                run("G12", $crate::conformance::g12_no_panics::<$engine>);
            }
        }
    };
}

/// Declares the four timed conformance tests for one engine.
///
/// The engine must implement both [`$crate::StreamingEngine`] and
/// [`$crate::TimedEngine`]. The bundle is loaded once per test binary and an
/// unset environment variable skips every test with a printed line.
#[macro_export]
macro_rules! timed_suite {
    ($engine:ty, $env:literal) => {
        mod timed_conformance {
            static ENGINE: ::std::sync::OnceLock<
                ::std::result::Result<::std::sync::Mutex<$engine>, ::std::string::String>,
            > = ::std::sync::OnceLock::new();

            fn run(
                id: &'static str,
                rule: fn(&mut $engine) -> ::std::result::Result<(), $crate::conformance::Report>,
            ) {
                let path = match ::std::env::var_os($env) {
                    ::std::option::Option::Some(path) => ::std::path::PathBuf::from(path),
                    ::std::option::Option::None => {
                        eprintln!("skipping [{id}]: {} is not set", $env);
                        return;
                    }
                };
                let loaded = ENGINE.get_or_init(|| {
                    <$engine as $crate::StreamingEngine>::load(&path)
                        .map(::std::sync::Mutex::new)
                        .map_err(|error| error.to_string())
                });
                let engine = match loaded {
                    ::std::result::Result::Err(message) => {
                        panic!("[{id}] the engine failed to load: {message}")
                    }
                    ::std::result::Result::Ok(engine) => engine,
                };
                let mut engine = engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let ::std::result::Result::Err(report) = rule(&mut engine) {
                    panic!("\n{}", report.render());
                }
            }

            #[test]
            fn t1_word_shape_and_codepoints() {
                run(
                    "T1",
                    $crate::conformance::t1_word_shape_and_codepoints::<$engine>,
                );
            }

            #[test]
            fn t2_audio_parity() {
                run("T2", $crate::conformance::t2_audio_parity::<$engine>);
            }

            #[test]
            fn t3_cancellation() {
                run("T3", $crate::conformance::t3_cancellation::<$engine>);
            }

            #[test]
            fn t4_progress_accounting() {
                run("T4", $crate::conformance::t4_progress_accounting::<$engine>);
            }
        }
    };
}

pub use crate::{suite, timed_suite};
