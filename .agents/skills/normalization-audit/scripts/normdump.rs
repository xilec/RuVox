//! Normalization-audit probe: **stdout** is the normalized text, **stderr** is
//! the profile header and the span list. The audit orchestrator redirects the
//! two streams into separate files, so keep that split stable.
//!
//! `norm-audit.sh` copies this file into `src-tauri/src/bin/normdump.rs`,
//! runs it for each engine profile and removes it afterwards. CLI:
//!
//! ```text
//! cargo run -q -p ruvox-tauri --bin normdump -- <engine> [auto|native|narrated] < text
//! ```
//!
//! `<engine>` is one of `teratts`, `silero_native`, `silero`, `piper`,
//! `gigaedge`.

use std::io::Read;

use tts_normalize::EngineKind;
use tts_normalize::pipeline::{EnglishReading, TTSPipeline};
use ruvox_tauri_lib::tts::profiles::profile_for;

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
