//! RUAccent neural accentuation for Russian text.
//!
//! A port of the homograph-aware pipeline of [RUAccent] as packaged by the
//! [`stressonnx`] project (`stressonnx/backends/ruaccent.py`, MIT).  The module
//! is self-contained: it does not touch the engine, the text frontend or the
//! chunker.
//!
//! # Pipeline
//!
//! 1. **stress usage** — a BERT-family token classifier marks every word as
//!    `STRESS` / `NO_STRESS` from its sentence context.
//! 2. **yo homographs** — a DistilBERT token classifier resolves е→ё
//!    substitutions, then the `yo_words`/`yo_homographs` dictionaries supply
//!    the spelling.
//! 3. **omographs** — an NLI model scores each dictionary candidate of a
//!    context-dependent homograph (за́мок / замо́к, му́ка / мука́) against the
//!    sentence.
//! 4. **accent** — words the usage model marked and the dictionary does not
//!    cover get their stress from a char-level RoFormer model; the rest comes
//!    from the dictionary.  Hyphen clitics and `по-` adverbs are special-cased.
//!
//! Output uses the `+`-before-vowel notation (`прив+ет`), the notation the
//! TeraTTSv2 frontend consumes.  Internally the pipeline works in the
//! combining-acute notation of the Python original and converts at the end,
//! exactly as `stressonnx` does with `notation="plus"`.
//!
//! # Models
//!
//! [`NeuralAccentizer::load`] expects the RUAccent component directory with
//! five subdirectories: `nn_omograph`, `nn_stress_usage`, `nn_yo_homograph`,
//! `nn_accent` and `dictionary`.  [`Variant::Int8`] loads `model.int8.onnx`
//! for the omograph and stress-usage models; the yo and accent models are
//! small and ship in fp32 only.  [`Variant::Fp32`] loads
//! `model.onnx` everywhere.
//!
//! ONNX Runtime is dlopened at runtime, so the process needs `ORT_DYLIB_PATH`.
//!
//! # Attribution
//!
//! Derived from RUAccent by Den4ikAI (<https://github.com/Den4ikAI/ruaccent>),
//! MIT, and from the `stressonnx` port of it
//! (<https://github.com/TigreGotico/stressonnx>), MIT.  Models come from
//! `ruaccent/accentuator` on HuggingFace, mirrored to
//! `TigreGotico/stressonnx-models` under `ru_ruaccent/`.
//!
//! [RUAccent]: https://github.com/Den4ikAI/ruaccent
//! [`stressonnx`]: https://github.com/TigreGotico/stressonnx

mod nn;
mod prep;

use std::path::Path;

use crate::error::Result;

/// Weight precision of the two large models.
///
/// The int8 files are the fp32 graphs with MatMul weights and embeddings
/// dynamically quantized by onnxruntime.  The yo-homograph and accent models
/// are small and ship in fp32 only, so both variants load them as fp32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// `model.int8.onnx` where it exists (omograph, stress usage).
    Int8,
    /// `model.onnx` everywhere.
    Fp32,
}

impl Variant {
    /// File name the variant selects inside a model directory.
    fn model_file(self) -> &'static str {
        match self {
            Variant::Int8 => "model.int8.onnx",
            Variant::Fp32 => "model.onnx",
        }
    }
}

/// Homograph-aware neural accentizer backed by the RUAccent ONNX models.
///
/// [`NeuralAccentizer::load`] reads every model and dictionary up front;
/// [`NeuralAccentizer::accentize`] then runs the four-model pipeline on one
/// text at a time.
pub struct NeuralAccentizer {
    pipeline: nn::Pipeline,
}

impl NeuralAccentizer {
    /// Load the five components from *dir* (the directory holding the
    /// `nn_omograph`, `nn_stress_usage`, `nn_yo_homograph`, `nn_accent` and
    /// `dictionary` subdirectories).
    ///
    /// Model files that cannot be opened, malformed tokenizer files and
    /// unreadable dictionaries surface as [`crate::Error::Synthesis`].
    pub fn load(dir: &Path, variant: Variant) -> Result<Self> {
        Ok(Self {
            pipeline: nn::Pipeline::load(dir, variant)?,
        })
    }

    /// Stress *text* with `+` before every stressed vowel.
    ///
    /// Existing `+` marks are left alone (they are not part of the model
    /// alphabet and so never reach the models); combining acute marks already
    /// in the input are dropped and derived again, except where the acute is
    /// part of a consonant letter.
    pub fn accentize(&mut self, text: &str) -> Result<String> {
        self.pipeline.accentize(text)
    }
}

#[cfg(test)]
mod tests {
    //! Parity with the Python reference implementation.
    //!
    //! The corpus is the 14 phrases of `tmp/ruaccent-spike/spike2.py` plus
    //! seven phrases that cover the char-level accent model, hyphen clitics,
    //! по- adverbs and an input stress mark.  The three year-form phrases
    //! requested for this port («В 1914 году …», «До 1914 года …», «К 1914
    //! году …») are the first three entries of the spike corpus, so they are
    //! covered without being repeated.  Expected strings were generated with
    //! the Python venv, `stressonnx.backends.ruaccent.RuAccentStressor` plus
    //! `to_plus_notation`, once for `precision="int8"` and once for
    //! `precision="fp32"`.
    //!
    //! The tests need the real models: set `RUACCENT_NN_DIR` to the RUAccent
    //! component directory (the one holding the five subdirectories) and
    //! `ORT_DYLIB_PATH` to the onnxruntime shared library.  Without
    //! `RUACCENT_NN_DIR` they report a skip and pass.

    use std::path::PathBuf;

    use super::{NeuralAccentizer, Variant};

    const PHRASES: [&str; 21] = [
        "В 1914 году город был столицей.",
        "До 1914 года это был посёлок.",
        "К 1914 году сложились пять уровней.",
        "В 2020-х годах метро стало нормой.",
        "На двери висит замок.",
        "Он закрыл замок ключом.",
        "Старый замок стоял на горе.",
        "Мука была свежей.",
        "Это была мука.",
        "Стрелки часов показывали полдень.",
        "Стрелки вышли на позицию.",
        "Все елки зеленые.",
        "Все люди пришли.",
        "Мы все устали.",
        // Extra phrases covering the char-level accent model, hyphen
        // clitics, по- adverbs and an input stress mark.
        "По-моему, это кто-то сделал.",
        "Это было по-твоему интересно.",
        "Он по-своему решил задачу.",
        "Застеклопакетированный квазиблок.",
        "Фыркалзование продолжалось.",
        "Кто-нибудь придёт.",
        "Приве́т мир.",
    ];

    /// `stressonnx` `ruaccent-int8` reference output.
    const INT8: [&str; 21] = [
        "В 1914 год+у г+ород был стол+ицей.",
        "До 1914 г+ода +это был пос+ёлок.",
        "К 1914 г+оду слож+ились пять +уровней.",
        "В 2020-х год+ах метр+о ст+ало н+ормой.",
        "На двер+и вис+ит зам+ок.",
        "Он закр+ыл зам+ок ключ+ом.",
        "Ст+арый з+амок сто+ял на гор+е.",
        "Мук+а был+а св+ежей.",
        "+Это был+а мук+а.",
        "Стр+елки час+ов пок+азывали п+олдень.",
        "Стрелк+и в+ышли на поз+ицию.",
        "Все +ёлки зел+ёные.",
        "Все л+юди пришл+и.",
        "Мы всё уст+али.",
        "По-м+оему, +это кто-то сд+елал.",
        "+Это б+ыло по-тв+оему интер+есно.",
        "Он по-св+оему реш+ил зад+ачу.",
        "Застеклопакет+ированный квазиблок.",
        "Фыркалзов+ание продолж+алось.",
        "Кто-нибудь прид+ёт.",
        "Прив+ет мир.",
    ];

    /// `stressonnx` `ruaccent` (fp32) reference output.  Only one phrase
    /// differs from int8 — the quantization flips «мука» in «Это была мука.»
    /// from му́ка (torment) to мука́ (flour).
    const FP32: [&str; 21] = [
        "В 1914 год+у г+ород был стол+ицей.",
        "До 1914 г+ода +это был пос+ёлок.",
        "К 1914 г+оду слож+ились пять +уровней.",
        "В 2020-х год+ах метр+о ст+ало н+ормой.",
        "На двер+и вис+ит зам+ок.",
        "Он закр+ыл зам+ок ключ+ом.",
        "Ст+арый з+амок сто+ял на гор+е.",
        "Мук+а был+а св+ежей.",
        "+Это был+а м+ука.",
        "Стр+елки час+ов пок+азывали п+олдень.",
        "Стрелк+и в+ышли на поз+ицию.",
        "Все +ёлки зел+ёные.",
        "Все л+юди пришл+и.",
        "Мы всё уст+али.",
        "По-м+оему, +это кто-то сд+елал.",
        "+Это б+ыло по-тв+оему интер+есно.",
        "Он по-св+оему реш+ил зад+ачу.",
        "Застеклопакет+ированный квазиблок.",
        "Фыркалзов+ание продолж+алось.",
        "Кто-нибудь прид+ёт.",
        "Прив+ет мир.",
    ];

    fn component_dir() -> Option<PathBuf> {
        std::env::var_os("RUACCENT_NN_DIR").map(PathBuf::from)
    }

    #[test]
    fn neural_pipeline_matches_python_reference() {
        let Some(dir) = component_dir() else {
            eprintln!("skipping: RUACCENT_NN_DIR is not set");
            return;
        };
        for (variant, expected) in [(Variant::Int8, INT8), (Variant::Fp32, FP32)] {
            let mut accentizer =
                NeuralAccentizer::load(&dir, variant).expect("load RUAccent models");
            for (phrase, expected) in PHRASES.iter().zip(expected) {
                let actual = accentizer.accentize(phrase).expect("accentize");
                assert_eq!(actual, expected, "{variant:?}: {phrase}");
            }
        }
    }

    /// Multi-sentence input: without the optional `razdel` sentence splitter
    /// the port labels the whole text as one sentence, which still matches the
    /// per-sentence Python output on these phrases.
    #[test]
    fn multi_sentence_input_matches_python() {
        let Some(dir) = component_dir() else {
            eprintln!("skipping: RUACCENT_NN_DIR is not set");
            return;
        };
        const TEXTS: [&str; 2] = [
            "На двери висит замок. Он закрыл замок ключом.",
            "Первое предложение.\nВторое предложение.",
        ];
        const EXPECTED: [&str; 2] = [
            "На двер+и вис+ит зам+ок. Он закр+ыл зам+ок ключ+ом.",
            "П+ервое предлож+ение.\nВтор+ое предлож+ение.",
        ];
        let mut accentizer =
            NeuralAccentizer::load(&dir, Variant::Int8).expect("load RUAccent models");
        for (text, expected) in TEXTS.iter().zip(EXPECTED) {
            let actual = accentizer.accentize(text).expect("accentize");
            assert_eq!(actual, expected);
        }
    }

    /// A text past the models' position limit is split in half at spaces
    /// instead of being truncated, so the tail keeps its labels.
    #[test]
    fn long_text_is_split_instead_of_truncated() {
        let Some(dir) = component_dir() else {
            eprintln!("skipping: RUACCENT_NN_DIR is not set");
            return;
        };
        let phrase = "Мы все устали и город был столицей";
        let expected_phrase = "Мы все уст+али и г+ород был стол+ицей";
        let text = vec![phrase; 80].join(", ") + ".";
        let expected = vec![expected_phrase; 80].join(", ") + ".";
        let mut accentizer =
            NeuralAccentizer::load(&dir, Variant::Int8).expect("load RUAccent models");
        let actual = accentizer.accentize(&text).expect("accentize");
        assert_eq!(actual, expected);
    }
}
