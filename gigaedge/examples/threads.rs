//! Measure synthesis time for 1..=16 ONNX intra-op thread counts.
//!
//! `GIGAEDGE_BUNDLE=/path cargo run --release --example threads -- <voice> <text>`

use std::path::Path;
use std::time::Instant;

use gigaedge::acoustic::AcousticParams;
use gigaedge::{Engine, EngineParams};

fn main() {
    let bundle = std::env::var("GIGAEDGE_BUNDLE").expect("GIGAEDGE_BUNDLE");
    let mut args = std::env::args().skip(1);
    let voice = args.next().unwrap_or_else(|| "voice_2".to_string());
    let text = args.next().expect("text");
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3);
    let mut order: Vec<usize> = std::env::var("THREADS")
        .map(|value| {
            value
                .split(',')
                .map(|item| item.trim().parse().expect("thread count"))
                .collect()
        })
        .unwrap_or_else(|_| (1..=16).collect());
    if std::env::var("REVERSE").is_ok() {
        order.reverse();
    }

    for threads in order {
        let load_started = Instant::now();
        let params = EngineParams {
            acoustic: AcousticParams { threads },
        };
        let mut engine = Engine::load_with(Path::new(&bundle), &params).expect("load bundle");
        let load = load_started.elapsed();
        engine
            .synthesize("Привет, мир.", &voice, &|| false)
            .expect("warmup");

        let mut times = Vec::with_capacity(runs);
        let mut audio = 0.0;
        for _ in 0..runs {
            let started = Instant::now();
            let synthesis = engine
                .synthesize(&text, &voice, &|| false)
                .expect("synthesize");
            times.push(started.elapsed());
            audio = synthesis.samples.len() as f64 / f64::from(synthesis.sample_rate);
        }
        times.sort();
        let median = times[times.len() / 2];
        println!(
            "threads={threads:>2} load={:>6.2}s synth={:>6.2}s audio={audio:>5.2}s rtf={:.3}",
            load.as_secs_f64(),
            median.as_secs_f64(),
            median.as_secs_f64() / audio,
        );
    }
}
