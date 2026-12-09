//! Synthesize one text with a verified bundle into a WAV file.
//!
//! `cargo run --example synthesize -- <bundle> <out.wav> <voice> <text>`

use std::path::Path;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let bundle = args.next().expect("bundle directory");
    let out = args.next().expect("output WAV");
    let voice = args.next().unwrap_or_else(|| "voice_2".to_string());
    let text = args.next().expect("text");

    let mut engine = gigaedge::Engine::load(Path::new(&bundle)).expect("load bundle");
    let started = Instant::now();
    let synthesis = engine
        .synthesize(&text, &voice, &|| false)
        .expect("synthesize");
    let elapsed = started.elapsed();
    let seconds = synthesis.samples.len() as f64 / f64::from(synthesis.sample_rate);
    println!(
        "{} samples at {} Hz = {:.3} s, RTF {:.2}, {} words, {} ms",
        synthesis.samples.len(),
        synthesis.sample_rate,
        seconds,
        elapsed.as_secs_f64() / seconds.max(f64::EPSILON),
        synthesis.words.len(),
        elapsed.as_millis()
    );
    for word in &synthesis.words {
        println!(
            "{:>6.2}..{:>6.2} {:?}",
            word.start_ms as f64 / 1000.0,
            word.end_ms as f64 / 1000.0,
            word.text
        );
    }

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: synthesis.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&out, spec).expect("create WAV");
    for sample in &synthesis.samples {
        writer
            .write_sample((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16)
            .expect("write sample");
    }
    writer.finalize().expect("finalize WAV");
}
