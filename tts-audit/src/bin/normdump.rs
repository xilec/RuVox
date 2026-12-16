//! Normalization-audit probe: **stdout** is the normalized text, **stderr** is
//! the profile header and the span list. `norm-audit.sh` redirects the two
//! streams into separate files, so keep that split stable.
//!
//! CLI:
//!
//! ```text
//! cargo run -q -p tts-audit --bin normdump -- <engine> [auto|native|narrated] < text
//! ```
//!
//! `<engine>` is one of `teratts`, `silero_native`, `silero`, `piper`,
//! `gigaedge`.

use std::io::Read;

use tts_contract::TextProfile;
use tts_normalize::EngineKind;
use tts_normalize::pipeline::{EnglishReading, TTSPipeline};

fn profile_for(kind: EngineKind) -> &'static TextProfile {
    match kind {
        EngineKind::TeraTts => &teratts::profile::PROFILE,
        EngineKind::SileroNative => &silero_native::profile::PROFILE,
        EngineKind::GigaEdge => &gigaedge::profile::PROFILE,
        // The application's Silero profile holds the same value as the
        // pipeline reference (pinned by a test in `src-tauri`); Piper is the
        // legacy id that borrows it.
        EngineKind::Silero | EngineKind::Piper => &tts_normalize::REFERENCE_PROFILE,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let engine = args.next().unwrap_or_else(|| "teratts".to_string());
    let reading = args.next().unwrap_or_else(|| "auto".to_string());

    let kind = match engine.as_str() {
        "teratts" => EngineKind::TeraTts,
        "silero_native" => EngineKind::SileroNative,
        "silero" => EngineKind::Silero,
        "piper" => EngineKind::Piper,
        "gigaedge" => EngineKind::GigaEdge,
        other => panic!("unknown engine {other}"),
    };
    let reading = match reading.as_str() {
        "auto" => EnglishReading::Auto,
        "native" => EnglishReading::Native,
        "narrated" => EnglishReading::Narrated,
        other => panic!("unknown english reading {other}"),
    };

    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();

    let mut pipeline = TTSPipeline::new();
    pipeline.set_english_reading(reading);
    let processed = pipeline.process_for_engine(&input, profile_for(kind));

    eprintln!("=== {engine} / {} ===", reading.as_config_str());
    eprintln!("--- spans ---");
    for span in &processed.spans {
        let fragment: String = processed
            .text
            .chars()
            .skip(span.start)
            .take(span.end - span.start)
            .collect();
        eprintln!(
            "{:?} lang={:?} {}..{} {:?}",
            span.kind, span.lang, span.start, span.end, fragment
        );
    }

    // No trailing newline: the text file is compared byte-exactly.
    print!("{}", processed.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tts_contract::Reading;

    #[test]
    fn every_engine_kind_resolves_to_a_valid_profile() {
        for kind in EngineKind::ALL {
            assert_eq!(
                profile_for(*kind).validate(),
                Ok(()),
                "profile of {kind:?} violates its invariants"
            );
        }
    }

    #[test]
    fn each_engine_uses_its_declared_route() {
        assert!(profile_for(EngineKind::TeraTts).reads_latin_natively);
        assert_eq!(
            profile_for(EngineKind::GigaEdge).route.identifier,
            Reading::Narrate
        );
        for kind in [
            EngineKind::Silero,
            EngineKind::SileroNative,
            EngineKind::Piper,
        ] {
            let profile = profile_for(kind);
            assert!(!profile.reads_latin_natively, "{kind:?}");
            assert!(!profile.route.any_native(), "{kind:?}");
        }
    }
}
