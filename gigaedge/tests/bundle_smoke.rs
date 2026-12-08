//! Bundle-gated smoke test: verifies a real bundle and its voice configuration.
//!
//! Skipped unless `GIGAEDGE_BUNDLE` points at an assembled bundle directory.

use std::path::Path;

#[test]
fn real_bundle_verifies() {
    let Some(dir) = std::env::var_os("GIGAEDGE_BUNDLE") else {
        eprintln!("skipping: GIGAEDGE_BUNDLE is not set");
        return;
    };
    let bundle = gigaedge::Bundle::load(Path::new(&dir)).expect("bundle verifies");
    assert_eq!(bundle.manifest().model_id, "tts.oss.1.0.0");
    assert_eq!(bundle.manifest().voice_ids(), ["voice_1", "voice_2"]);
    assert_eq!(bundle.manifest().sample_rate, 24_000);

    let voice = gigaedge::VoiceConfig::load(&bundle.dir().join("models/voice.json"))
        .expect("voice.json parses");
    assert_eq!(voice.model_sample_rate, 24_000);
    assert_eq!(voice.speaker_count(), 2);
    assert!(voice.accepts('ё'));
    assert!(voice.accepts('^'));
    assert!(!voice.accepts('a'));
}
