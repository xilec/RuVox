//! Spike: resolve RUAccent omographs from a Rust process.
//!
//! Loads the omograph tokenizer and the int8 ONNX model from the component
//! directory (the `nn_omograph` folder of the RUAccent export), feeds the
//! NLI pair (sentence with `<w>word</w>` + a stressed candidate) and prints
//! the model's choice for the homograph cases from the Africa article.
//!
//! Usage: `cargo run --example accent_spike -- <nn_omograph dir>`

use std::time::Instant;

use ort::session::Session;
use ort::value::Tensor;
use tokenizers::Tokenizer;

const CASES: &[(&str, &str, &[&str])] = &[
    (
        "В 1914 году город был столицей.",
        "году",
        &["г+оду", "год+у"],
    ),
    (
        "К 1914 году сложились пять уровней.",
        "году",
        &["г+оду", "год+у"],
    ),
    ("До 1914 года это был посёлок.", "года", &["г+ода", "год+а"]),
    ("На двери висит замок.", "замок", &["з+амок", "зам+ок"]),
    (
        "Старый замок стоял на горе.",
        "замок",
        &["з+амок", "зам+ок"],
    ),
];

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let dir = std::env::args()
        .nth(1)
        .ok_or("pass the nn_omograph directory")?;
    let tokenizer = Tokenizer::from_file(format!("{dir}/tokenizer.json"))?;
    let mut session = Session::builder()?.commit_from_file(format!("{dir}/model.int8.onnx"))?;

    let started = Instant::now();
    for (sentence, target, candidates) in CASES {
        let context = sentence
            .to_lowercase()
            .replace(&format!(" {target}"), &format!(" <w>{target}</w>"));
        let mut best = (f64::NEG_INFINITY, "");
        for candidate in *candidates {
            let encoding = tokenizer.encode((context.as_str(), *candidate), true)?;
            let ids: Vec<i64> = encoding.get_ids().iter().map(|&id| id as i64).collect();
            let mask: Vec<i64> = encoding
                .get_attention_mask()
                .iter()
                .map(|&m| m as i64)
                .collect();
            let length = ids.len();
            let ids = Tensor::from_array((vec![1, length], ids))?;
            let mask = Tensor::from_array((vec![1, length], mask))?;
            let outputs =
                session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask])?;
            let (_, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
            let (a, b) = (logits[0] as f64, logits[1] as f64);
            let max = a.max(b);
            let p1 = (b - max).exp() / ((a - max).exp() + (b - max).exp());
            println!("{sentence} [{target}] {candidate}: logits=({a:.2},{b:.2}) p(entail)={p1:.2}");
            if p1 > best.0 {
                best = (p1, candidate);
            }
        }
        println!("  -> {} {:.2}\n", best.1, best.0);
    }
    println!("elapsed={:?}", started.elapsed());
    Ok(())
}
