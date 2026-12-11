//! The application registry of per-engine text profiles.
//!
//! Every engine declares its profile next to its text code — the engine crates,
//! and the adapter modules here for the engines without one — and this module
//! maps [`EngineKind`] to it. `tts-normalize` keeps only the strict reference
//! profile behind its compatibility entry points.
//!
//! [`NATIVE_EN_PROFILE`] is deliberately outside the registry: no shipping
//! engine uses it, but tests and the golden harness need a contract that reads
//! everything natively.

use tts_contract::{Charset, Digits, Reading, Route, SingleQuote, Stress, TextProfile, Units};

use crate::tts::EngineKind;

pub use crate::tts::piper::profile::PROFILE as PIPER_PROFILE;
pub use crate::tts::silero::profile::PROFILE as SILERO_PROFILE;
pub use gigaedge::profile::PROFILE as GIGAEDGE_PROFILE;
pub use silero_native::profile::PROFILE as SILERO_NATIVE_PROFILE;
pub use teratts::profile::PROFILE as TERATTS_PROFILE;

/// A profile for an engine that reads Latin, digits, units and code blocks
/// natively.
///
/// Deliberately absent from [`profile_for`]: no engine ships with it. It exists
/// so tests and the golden harness can exercise every gated path — a profile is
/// data, so proving a gated block works needs no engine to implement it. It also
/// declares [`Stress::Manual`] so the explicit-only stress path is covered.
#[doc(hidden)]
pub static NATIVE_EN_PROFILE: TextProfile = TextProfile {
    languages: &["ru", "en"],
    reads_latin_natively: true,
    route: Route {
        identifier: Reading::Native,
        code_block: Reading::Native,
    },
    digits: Digits::Native,
    units: Units::Native,
    stress: Stress::Manual,
    charset: Charset::Any,
    single_quote: SingleQuote::Keep,
};

/// The profile of an engine kind.
///
/// Total over [`EngineKind::ALL`]: the registry test asserts that every variant
/// resolves; the exhaustive match turns a missing profile into a compile error
/// instead of a silent fallback.
pub fn profile_for(kind: EngineKind) -> &'static TextProfile {
    match kind {
        EngineKind::Silero => &SILERO_PROFILE,
        EngineKind::Piper => &PIPER_PROFILE,
        EngineKind::SileroNative => &SILERO_NATIVE_PROFILE,
        EngineKind::TeraTts => &TERATTS_PROFILE,
        EngineKind::GigaEdge => &GIGAEDGE_PROFILE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_en_profile_satisfies_its_invariants() {
        assert_eq!(NATIVE_EN_PROFILE.validate(), Ok(()));
    }

    #[test]
    fn native_en_profile_is_not_reachable_from_the_registry() {
        for kind in EngineKind::ALL {
            assert_ne!(
                profile_for(*kind),
                &NATIVE_EN_PROFILE,
                "no shipping engine may use the test-only profile"
            );
        }
    }

    #[test]
    fn every_engine_kind_has_a_profile() {
        for kind in EngineKind::ALL {
            let profile = profile_for(*kind);
            assert_eq!(
                profile.validate(),
                Ok(()),
                "profile of {kind:?} violates its invariants"
            );
        }
    }

    #[test]
    fn the_two_silero_profiles_differ_only_in_stress() {
        // Stress is the only intended difference between the two Silero
        // profiles: everything else (route, digits, units, charset) stays in
        // lockstep, so a silent drift in one of them fails here rather than in a
        // fixture nobody reads.
        assert_eq!(
            TextProfile {
                stress: Stress::Auto,
                ..SILERO_PROFILE
            },
            SILERO_NATIVE_PROFILE,
            "the two Silero engines differ only in stress"
        );
        assert_eq!(
            SILERO_NATIVE_PROFILE.stress,
            Stress::Auto,
            "the native accentor honours an explicit mark, so the dictionary mark reaches it"
        );
        assert_eq!(
            SILERO_PROFILE.stress,
            Stress::None,
            "the sidecar's handling of an explicit mark is unverified (#311)"
        );
        assert_eq!(
            PIPER_PROFILE.stress,
            Stress::None,
            "eSpeak reads '+' as 'plus', so the mark must be stripped"
        );
        assert_eq!(
            NATIVE_EN_PROFILE.stress,
            Stress::Manual,
            "the test profile covers the explicit-only path"
        );
    }

    #[test]
    fn routes_follow_the_probe_verdicts() {
        // #311: TeraTTS reads prose, identifiers and code natively; Piper reads
        // only code natively; the Silero model family reads none of them.
        for kind in EngineKind::ALL {
            let profile = profile_for(*kind);
            match kind {
                EngineKind::TeraTts => {
                    assert!(profile.reads_latin_natively);
                    assert_eq!(profile.route.identifier, Reading::Native);
                    assert_eq!(profile.route.code_block, Reading::Native);
                    assert!(profile.languages.contains(&"en"));
                }
                EngineKind::Piper => {
                    assert!(
                        !profile.reads_latin_natively,
                        "the probe rejected English prose on the Russian voice"
                    );
                    assert_eq!(profile.route.identifier, Reading::Narrate);
                    assert_eq!(profile.route.code_block, Reading::Native);
                    assert!(profile.languages.contains(&"en"));
                }
                EngineKind::Silero | EngineKind::SileroNative => {
                    assert!(
                        !profile.reads_latin_natively,
                        "{kind:?} cannot read English prose"
                    );
                    assert!(
                        !profile.route.any_native(),
                        "{kind:?} cannot read Latin or code, so it must not route either Native"
                    );
                }
                EngineKind::GigaEdge => {
                    assert!(
                        !profile.reads_latin_natively,
                        "GigaEdge has no English frontend"
                    );
                    assert_eq!(profile.route.identifier, Reading::Narrate);
                    assert_eq!(profile.route.code_block, Reading::Narrate);
                }
            }
        }
    }

    #[test]
    fn silero_chunk_bounds_match_their_engines() {
        // The native crate owns the number and the chunking constant; the
        // sidecar splits at the same bound so the two Silero paths stay in
        // lockstep.
        let expected = silero_native::chunking::MAX_CHUNK_SIZE;
        assert_eq!(
            silero_native::profile::CHUNK.char_limit(),
            Some(expected),
            "the native profile must match the crate's chunking constant"
        );
        assert_eq!(
            crate::tts::silero::profile::CHUNK.char_limit(),
            Some(expected),
            "the sidecar profile must match the engine's chunk bound"
        );
        assert_ne!(
            crate::tts::piper::profile::CHUNK.char_limit(),
            crate::tts::silero::profile::CHUNK.char_limit(),
            "Piper and Silero split at different bounds"
        );
        assert_eq!(PIPER_PROFILE.charset, Charset::Any);
        assert_eq!(SILERO_PROFILE.charset, Charset::ModelAlphabet);
    }
}
