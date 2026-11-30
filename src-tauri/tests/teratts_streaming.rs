//! Bundle-gated smoke test for the TeraTTS streaming synthesis pipeline.
//!
//! The adapter encodes the synthesized stream into a single Ogg-Opus part
//! while the model is still producing audio; this test checks that the part
//! is complete, decodable and accompanied by word timestamps.
//!
//! ```sh
//! nix develop -c env TERATTS_STREAM_PROBE=1 TERATTS_BUNDLE=$PWD/tmp/xdg-data/ruvox/voices/teratts \\
//!   cargo test --manifest-path src-tauri/Cargo.toml --test teratts_streaming
//! ```

use std::path::PathBuf;

use ruvox_tauri_lib::tts::TtsEngine;

/// The app adapter encodes while it synthesizes: a completed run leaves a
/// full Ogg-Opus part that decodes back to audio, plus the staged WAV used as
/// the fallback. Bundle-gated like the crate's streaming parity tests.
#[tokio::test]
async fn teratts_streaming_returns_a_decodable_opus_part() {
    if std::env::var("TERATTS_STREAM_PROBE").as_deref() != Ok("1") {
        return;
    }
    let bundle = std::env::var("TERATTS_BUNDLE").expect("TERATTS_BUNDLE must point at the bundle");
    let dir = tempfile::tempdir().expect("tempdir");
    let staged = dir.path().join("probe.next.wav");
    let expected_part = dir.path().join("probe.opus.part");

    let emitter: ruvox_tauri_lib::tts::supervisor::Emitter =
        std::sync::Arc::new(|_event, _payload| {});
    let engine = ruvox_tauri_lib::tts::TeraTtsEngine::new(PathBuf::from(bundle), emitter);
    let result = engine
        .synthesize(
            "Это тест потокового кодирования. Второй фрагмент для паузы.".to_string(),
            "ru_m5".to_string(),
            44_100,
            staged.display().to_string(),
            None,
        )
        .await
        .expect("streaming synthesis");

    match &result.audio {
        ruvox_tauri_lib::tts::AudioOutcome::Encoded(part) => {
            assert_eq!(part.as_path(), expected_part.as_path())
        }
        other => panic!("expected an encoded Opus part, got {other:?}"),
    }
    assert!(staged.exists(), "the staged WAV fallback is still written");
    assert!(expected_part.exists(), "the Opus part was completed");

    let decoded = dir.path().join("decoded.wav");
    ruvox_tauri_lib::audio::decode_opus_to_wav(&expected_part, &decoded)
        .expect("the streamed Opus part must decode");
    let decoded_bytes = std::fs::metadata(&decoded).expect("decoded wav").len();
    assert!(
        decoded_bytes > 44,
        "decoded audio carries samples: {decoded_bytes} bytes"
    );
    assert!(
        !result.timestamps.is_empty(),
        "timestamps survive streaming"
    );
}
