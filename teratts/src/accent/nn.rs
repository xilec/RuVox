//! RUAccent ONNX pipeline: tokenizers, word labels, homographs, accent model.
//!
//! The decomposition follows `stressonnx/backends/ruaccent.py` one to one:
//! `Tok` and `WordPieceTok` stand in for the Python `_Tokenizer` wrapper,
//! [`predict_word_labels`] for `_predict_word_labels`, [`Pipeline::process_yo`]
//! for `_process_yo`, [`Pipeline::process_omographs`] /
//! [`Pipeline::omograph_feed`] for `_process_omographs` / `_omograph_feed`,
//! [`Pipeline::process_accent`] / [`Pipeline::put_accent`] for
//! `_process_accent` / `_put_accent`, and [`Pipeline::process_sentence`] /
//! [`Pipeline::accentize`] for `_process_sentence` / `__call__`.
//!
//! Every offset here is a Unicode scalar index, as in the Python original.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use ort::session::Session;
use ort::value::Tensor;
use regex::Regex;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokenizers::Tokenizer;

use super::Variant;
use super::prep::{self, COUNTED_VOWELS, RU_VOWELS, STRESS_TOKEN, char_spans};
use crate::error::{Error, Result};

/// Position limit of the BERT-family models.
const MAX_TOKENS: usize = 512;

/// Words on each side of a homograph that the omograph model sees.
const OMOGRAPH_CONTEXT_WORDS: usize = 64;

/// Special tokens of the char-level accent model (`[bos]`, `[eos]`, `[unk]`).
const ACCENT_BOS: i64 = 2;
const ACCENT_EOS: i64 = 3;
const ACCENT_UNK: i64 = 1;

/// Minimum probability for a char-level stress label to be trusted.
const ACCENT_CONFIDENCE: f32 = 0.55;

/// A `tokenizer.json` loaded with truncation off.
///
/// The bundled tokenizers configure a 512-token truncation policy; Python's
/// `_Tokenizer` disables it and splits long input itself, so the port does the
/// same.
struct Tok {
    tokenizer: Tokenizer,
}

impl Tok {
    fn open(path: &Path) -> Result<Self> {
        let mut tokenizer = Tokenizer::from_file(path).map_err(|e| read_error(path, e))?;
        tokenizer
            .with_truncation(None)
            .map_err(|e| read_error(path, e))?;
        Ok(Self { tokenizer })
    }

    /// Token ids and attention mask of one sequence.
    fn encode(&self, text: &str) -> Result<(Vec<i64>, Vec<i64>)> {
        let encoding = self.tokenizer.encode(text, true).map_err(encode_error)?;
        Ok((
            to_i64(encoding.get_ids()),
            to_i64(encoding.get_attention_mask()),
        ))
    }

    /// Token ids, attention mask and segment ids of the pair (*text*, *pair*).
    fn encode_pair(&self, text: &str, pair: &str) -> Result<(Vec<i64>, Vec<i64>, Vec<i64>)> {
        let encoding = self
            .tokenizer
            .encode((text, pair), true)
            .map_err(encode_error)?;
        Ok((
            to_i64(encoding.get_ids()),
            to_i64(encoding.get_attention_mask()),
            to_i64(encoding.get_type_ids()),
        ))
    }
}

/// A WordPiece tokenizer with the metadata the Python wrapper reads from the
/// `tokenizer.json` file itself (tokenizers 1.x dropped `word_ids` and refuses
/// NUL vocab keys, so `_Tokenizer` re-implements both).
struct WordPieceTok {
    tok: Tok,
    /// Ids of pieces carrying the continuation prefix (`##`).
    continuation: HashSet<i64>,
    /// Number of special tokens before and after the encoded sequence.
    lead: usize,
    trail: usize,
    /// BERT pre-tokenizer equivalent: added tokens, `\w+`, one symbol.
    pretoken_re: Regex,
}

impl WordPieceTok {
    fn open(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|e| read_error(path, e))?;
        let spec: Value = serde_json::from_str(&text).map_err(|e| read_error(path, e))?;
        let model = spec
            .get("model")
            .ok_or_else(|| format_error(path, "no model section"))?;
        if model.get("type").and_then(Value::as_str) != Some("WordPiece") {
            return Err(format_error(path, "expected a WordPiece tokenizer"));
        }
        let prefix = model
            .get("continuing_subword_prefix")
            .and_then(Value::as_str)
            .unwrap_or("##");
        let mut continuation = HashSet::new();
        if let Some(vocab) = model.get("vocab").and_then(Value::as_object) {
            for (piece, id) in vocab {
                if piece.starts_with(prefix) {
                    if let Some(id) = id.as_i64() {
                        continuation.insert(id);
                    }
                }
            }
        }

        let template = spec
            .pointer("/post_processor/single")
            .and_then(Value::as_array)
            .ok_or_else(|| format_error(path, "no single post-processor template"))?;
        // `[next(iter(item)) for item in spec["post_processor"]["single"]]`
        let kinds: Vec<&str> = template
            .iter()
            .filter_map(|item| {
                item.as_object()
                    .and_then(|object| object.keys().next())
                    .map(String::as_str)
            })
            .collect();
        let lead = kinds
            .iter()
            .position(|kind| *kind == "Sequence")
            .ok_or_else(|| format_error(path, "post-processor has no Sequence"))?;
        let trail = kinds.len() - lead - 1;

        // Added tokens (longest first), then words, then single symbols —
        // the Python wrapper rebuilds the BERT pre-tokenizer this way.
        let mut added: Vec<String> = spec
            .get("added_tokens")
            .and_then(Value::as_array)
            .map(|tokens| {
                tokens
                    .iter()
                    .filter_map(|token| token.get("content").and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        added.sort_by_key(|token| std::cmp::Reverse(token.chars().count()));
        let mut alternatives: Vec<String> =
            added.iter().map(|token| regex::escape(token)).collect();
        alternatives.push(r"\w+".to_string());
        alternatives.push(r"[^\w\s]".to_string());
        let pretoken_re = Regex::new(&alternatives.join("|")).map_err(|e| read_error(path, e))?;

        Ok(Self {
            tok: Tok::open(path)?,
            continuation,
            lead,
            trail,
            pretoken_re,
        })
    }

    /// `(start, end)` of each word the pre-tokenizer cuts *text* into.
    fn pretoken_spans(&self, text: &str) -> Vec<(usize, usize)> {
        char_spans(&self.pretoken_re, text)
    }

    /// Word index of each token, `None` for added specials (`word_ids`).
    ///
    /// A WordPiece token starts a new word unless it carries the continuation
    /// prefix.
    fn word_ids(&self, ids: &[i64]) -> Vec<Option<usize>> {
        let mut word_ids = vec![None; ids.len()];
        let end = ids.len().saturating_sub(self.trail);
        let mut word: isize = -1;
        for index in self.lead.min(end)..end {
            if !self.continuation.contains(&ids[index]) {
                word += 1;
            }
            // The first piece of a sequence always starts a word, so the -1
            // sentinel of the Python wrapper cannot reach this check.
            if word >= 0 {
                word_ids[index] = Some(word as usize);
            }
        }
        word_ids
    }
}

/// The loaded ONNX graphs, tokenizers, label maps and dictionaries.
pub(super) struct Pipeline {
    omograph: Session,
    omograph_tok: Tok,
    omograph_has_tti: bool,
    stress_usage: Session,
    stress_usage_tok: WordPieceTok,
    stress_labels: Vec<String>,
    yo: Session,
    yo_tok: WordPieceTok,
    yo_labels: Vec<String>,
    accent: Session,
    accent_labels: Vec<String>,
    char_vocab: HashMap<char, i64>,
    omographs: HashMap<String, Vec<String>>,
    yo_words: HashMap<String, String>,
    yo_homographs: HashMap<String, String>,
    accents: HashMap<String, String>,
}

/// Model inputs for one omograph hypothesis (`_omograph_feed`).
struct OmographFeed {
    input_ids: Vec<i64>,
    attention_mask: Vec<i64>,
    token_type_ids: Option<Vec<i64>>,
}

impl Pipeline {
    /// Load every component from the RUAccent component directory *dir*.
    pub(super) fn load(dir: &Path, variant: Variant) -> Result<Self> {
        let omograph_dir = dir.join("nn_omograph");
        let stress_dir = dir.join("nn_stress_usage");
        let yo_dir = dir.join("nn_yo_homograph");
        let accent_dir = dir.join("nn_accent");

        let omograph = open_session(&omograph_dir.join(variant.model_file()))?;
        // The BERT omograph model reads the segment of each token; the
        // RoBERTa one has no segments.
        let omograph_has_tti = omograph
            .inputs()
            .iter()
            .any(|input| input.name() == "token_type_ids");
        let stress_usage = open_session(&stress_dir.join(variant.model_file()))?;
        // The yo and accent models are small and ship in fp32 only.
        let yo = open_session(&yo_dir.join("model.onnx"))?;
        let accent = open_session(&accent_dir.join("model.onnx"))?;

        let stress_labels = read_id2label(&stress_dir.join("config.json"))?;
        let yo_labels = read_id2label(&yo_dir.join("config.json"))?;
        let accent_labels = read_id2label(&accent_dir.join("config.json"))?;

        let char_vocab = read_char_vocab(&accent_dir.join("vocab.txt"))?;

        let dictionary = dir.join("dictionary");
        let mut omographs: HashMap<String, Vec<String>> =
            load_json_gz(&dictionary.join("omographs.json.gz"))?;
        // Extra entry matching RUAccent's hardcoded update.
        omographs.insert(
            "коса".to_string(),
            vec!["к+оса".to_string(), "кос+а".to_string()],
        );
        let yo_words: HashMap<String, String> = load_json_gz(&dictionary.join("yo_words.json.gz"))?;
        let yo_homographs: HashMap<String, String> =
            load_json_gz(&dictionary.join("yo_homographs.json.gz"))?;
        let mut accents: HashMap<String, String> =
            load_json_gz(&dictionary.join("accents_nn.json.gz"))?;
        // Single-vowel mappings from RUAccent.
        accents.insert("о".to_string(), "+о".to_string());
        accents.insert("О".to_string(), "+О".to_string());

        Ok(Self {
            omograph,
            omograph_tok: Tok::open(&omograph_dir.join("tokenizer.json"))?,
            omograph_has_tti,
            stress_usage,
            stress_usage_tok: WordPieceTok::open(&stress_dir.join("tokenizer.json"))?,
            stress_labels,
            yo,
            yo_tok: WordPieceTok::open(&yo_dir.join("tokenizer.json"))?,
            yo_labels,
            accent,
            accent_labels,
            char_vocab,
            omographs,
            yo_words,
            yo_homographs,
            accents,
        })
    }

    /// Stress *text*; every character except input stress marks comes back.
    ///
    /// The models read *text* the way upstream RUAccent feeds them: composed
    /// (so NFD й and ё survive), without the characters outside the
    /// allow-list.  Marks found there map back onto the full text.  Stress
    /// marks already in the input are dropped and derived again.  A U+0301 on
    /// a consonant is part of that letter and comes back unchanged.
    pub(super) fn accentize(&mut self, text: &str) -> Result<String> {
        let base: Vec<char> = without_input_marks(text);
        let translated: String = base
            .iter()
            .copied()
            .map(prep::translate_deleted_whitespace)
            .collect();
        let kept: Vec<usize> = base
            .iter()
            .enumerate()
            .filter(|(_, ch)| prep::is_allowed(**ch))
            .map(|(index, _)| index)
            .collect();
        let norm = prep::ruaccent_norm(&translated);
        let mut marks = Vec::new();
        let mut yo = Vec::new();
        let mut start = 0;
        for sentence in prep::split_by_sentences(&norm) {
            let (sentence_marks, sentence_yo) = self.process_sentence(&sentence)?;
            marks.extend(sentence_marks.iter().map(|offset| start + offset));
            yo.extend(sentence_yo.iter().map(|offset| start + offset));
            start += sentence.chars().count();
        }
        let whole = prep::whole_words(&base, &kept, &norm);
        let marks: Vec<usize> = marks
            .into_iter()
            .filter(|offset| whole.contains(offset))
            .map(|offset| kept[offset])
            .collect();
        let yo: Vec<usize> = yo
            .into_iter()
            .filter(|offset| whole.contains(offset))
            .map(|offset| kept[offset])
            .collect();
        let rendered = prep::render_marks(&base, &marks, &yo);
        Ok(prep::to_plus_notation(&prep::in_form_of(text, &rendered)))
    }

    /// Offsets into *sentence* of stressed vowels and е→ё substitutions
    /// (`_process_sentence`).
    fn process_sentence(&mut self, sentence: &str) -> Result<(Vec<usize>, Vec<usize>)> {
        let (words, remaining) = prep::split_by_words(sentence);
        if words.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        let labels = predict_word_labels(
            &mut self.stress_usage,
            &self.stress_usage_tok,
            &self.stress_labels,
            sentence,
            true,
        )?;
        // The usage model leaves a word written with ё unmarked but marks the
        // same word written with е, whose ё the yo step then restores.  ё
        // carries the stress, so a word written with ё is always marked.
        let usages: Vec<Option<String>> = words
            .iter()
            .zip(labels)
            .map(|(word, label)| {
                if word.to_lowercase().contains('ё') {
                    Some("STRESS".to_string())
                } else {
                    label
                }
            })
            .collect();

        let original = words.clone();
        let mut words = words;
        self.process_yo(&mut words, sentence)?;
        self.process_omographs(&mut words)?;
        self.process_accent(&mut words, &usages)?;

        let sentence_chars: Vec<char> = sentence.chars().collect();
        let mut marks = Vec::new();
        let mut yo = Vec::new();
        let mut position = 0;
        for ((gap, word), result) in remaining.iter().zip(&original).zip(&words) {
            position += gap.chars().count();
            // Every step keeps the letters of a word and may only turn е into
            // ё; a word that comes back otherwise contributes nothing.
            if result.chars().filter(|&ch| ch != STRESS_TOKEN).count() == word.chars().count() {
                let mut index = position;
                for ch in result.chars() {
                    if ch == STRESS_TOKEN {
                        if index > 0 {
                            marks.push(index - 1);
                        }
                        continue;
                    }
                    if matches!(ch, 'ё' | 'Ё')
                        && matches!(sentence_chars.get(index), Some('е' | 'Е'))
                    {
                        yo.push(index);
                    }
                    index += 1;
                }
            }
            position += word.chars().count();
        }
        Ok((marks, yo))
    }

    /// Resolve yo-homographs (е→ё disambiguation) (`_process_yo`).
    fn process_yo(&mut self, words: &mut [String], sentence: &str) -> Result<()> {
        let lower = sentence.to_lowercase();
        let predictions = if lower.contains('е') {
            Some(predict_word_labels(
                &mut self.yo,
                &self.yo_tok,
                &self.yo_labels,
                &lower,
                false,
            )?)
        } else {
            None
        };
        for (index, word) in words.iter_mut().enumerate() {
            let original = word.clone();
            let lower_word = original.to_lowercase();
            let predicted_yo = predictions
                .as_ref()
                .and_then(|list| list.get(index))
                .and_then(Option::as_deref)
                == Some("YO");
            // The YO branch replaces the word a second time, always from the
            // original spelling — mirroring the two assignments in Python.
            let replacement = if predicted_yo {
                self.yo_homographs
                    .get(&lower_word)
                    .map(String::as_str)
                    .unwrap_or(&original)
            } else {
                self.yo_words
                    .get(&lower_word)
                    .map(String::as_str)
                    .unwrap_or(&original)
            };
            *word = prep::fix_capital(&original, replacement);
        }
        Ok(())
    }

    /// Resolve homographs using the NLI model (`_process_omographs`).
    ///
    /// Each omograph is scored against the *original* (pre-modification)
    /// context to avoid leaking prior stress decisions into subsequent
    /// classifications.
    fn process_omographs(&mut self, words: &mut [String]) -> Result<()> {
        // Snapshot original words so every omograph sees the same context.
        // Lookup and context are lowercase: the dictionary keys are, and the
        // model reads a capitalized context word differently.
        let original: Vec<String> = words.to_vec();
        let context: Vec<String> = original.iter().map(|word| word.to_lowercase()).collect();
        let found: Vec<(usize, Vec<String>)> = context
            .iter()
            .enumerate()
            .filter_map(|(index, word)| {
                self.omographs
                    .get(word)
                    .map(|variants| (index, variants.clone()))
            })
            .collect();
        for (position, variants) in found {
            if variants.is_empty() {
                continue;
            }
            let mut probabilities = Vec::with_capacity(variants.len());
            for hypothesis in &variants {
                let logits =
                    self.omograph_run(self.omograph_feed(&context, position, hypothesis)?)?;
                let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let exps: Vec<f32> = logits.iter().map(|value| (value - max).exp()).collect();
                let sum: f32 = exps.iter().sum();
                probabilities.push(exps.get(1).copied().unwrap_or(0.0) / sum);
            }
            let best = argmax(&probabilities);
            words[position] = prep::match_case(
                &original[position],
                &prep::plus_to_diacritic(&variants[best]),
            );
        }
        Ok(())
    }

    /// Model inputs for the homograph at *position* in its context, with
    /// hypothesis *hypothesis* (`_omograph_feed`).
    ///
    /// The context is a window of words around the homograph, halved until the
    /// pair fits the model's position limit.
    fn omograph_feed(
        &self,
        words: &[String],
        position: usize,
        hypothesis: &str,
    ) -> Result<OmographFeed> {
        let mut span = OMOGRAPH_CONTEXT_WORDS;
        let (input_ids, attention_mask, token_type_ids) = loop {
            let size = 2 * span + 1;
            // Python: max(0, min(pos - span, len(words) - size)).
            let lower_bound =
                (position as isize - span as isize).min(words.len() as isize - size as isize);
            let lo = lower_bound.max(0) as usize;
            let end = (lo + size).min(words.len());
            let mut window: Vec<String> = words[lo..end].to_vec();
            // The homograph is wrapped in the markers the NLI model expects.
            window[position - lo] = format!(" <w>{}</w> ", window[position - lo]);
            let text = prep::delete_spaces_before_punc(&window.join(" "));
            let (ids, mask, type_ids) = self.omograph_tok.encode_pair(&text, hypothesis)?;
            let token_type_ids = self.omograph_has_tti.then_some(type_ids);
            if ids.len() <= MAX_TOKENS || span == 0 {
                break (ids, mask, token_type_ids);
            }
            span /= 2;
        };
        Ok(OmographFeed {
            input_ids,
            attention_mask,
            token_type_ids,
        })
    }

    /// Run the omograph model on one prepared hypothesis.
    fn omograph_run(&mut self, feed: OmographFeed) -> Result<Vec<f32>> {
        let length = feed.input_ids.len();
        let input_ids =
            Tensor::from_array((vec![1, length], feed.input_ids)).map_err(tensor_error)?;
        let attention_mask =
            Tensor::from_array((vec![1, length], feed.attention_mask)).map_err(tensor_error)?;
        let outputs = if let Some(token_type_ids) = feed.token_type_ids {
            let token_type_ids =
                Tensor::from_array((vec![1, length], token_type_ids)).map_err(tensor_error)?;
            self.omograph
                .run(ort::inputs![
                    "input_ids" => input_ids,
                    "attention_mask" => attention_mask,
                    "token_type_ids" => token_type_ids
                ])
                .map_err(run_error)?
        } else {
            self.omograph
                .run(ort::inputs![
                    "input_ids" => input_ids,
                    "attention_mask" => attention_mask
                ])
                .map_err(run_error)?
        };
        let (_, logits) = outputs
            .get("logits")
            .ok_or_else(logits_missing)?
            .try_extract_tensor::<f32>()
            .map_err(logits_error)?;
        Ok(logits.to_vec())
    }

    /// Accentuate every word the usage model marked (`_process_accent`).
    fn process_accent(&mut self, words: &mut [String], usages: &[Option<String>]) -> Result<()> {
        for index in 0..words.len() {
            let word = words[index].clone();
            if word.contains(STRESS_TOKEN) {
                continue;
            }
            let lower = word.to_lowercase();
            if index > 1 && words[index - 1] == "-" && words[index - 2].to_lowercase() == "по" {
                if let Some(stressed) = prep::po_adverb(&lower) {
                    words[index] = prep::match_case(&word, &prep::plus_to_diacritic(stressed));
                    continue;
                }
            }
            // кто́-то, что́-либо, пришёл-таки: the post-hyphen enclitic particle
            // never carries word stress.
            if index > 0 && words[index - 1] == "-" && prep::is_unstressed_clitic(&lower) {
                continue;
            }
            if usages.get(index).and_then(Option::as_deref) != Some("STRESS") {
                continue;
            }
            let stressed = self
                .accents
                .get(&lower)
                .map(String::as_str)
                .unwrap_or(&lower);
            if stressed == lower && !has_punct(&lower) && count_vowels(&lower) > 1 {
                words[index] = self.put_accent(&word)?;
            } else {
                words[index] = apply_dict_stress(&word, stressed);
            }
        }
        Ok(())
    }

    /// Accentuate a single word with the char-level RoFormer model
    /// (`_put_accent`).
    fn put_accent(&mut self, word: &str) -> Result<String> {
        let lower = word.to_lowercase();
        let chars: Vec<char> = lower.chars().collect();
        let mut ids = Vec::with_capacity(chars.len() + 2);
        ids.push(ACCENT_BOS);
        ids.extend(
            chars
                .iter()
                .map(|ch| self.char_vocab.get(ch).copied().unwrap_or(ACCENT_UNK)),
        );
        ids.push(ACCENT_EOS);
        let length = ids.len();
        let input_ids = Tensor::from_array((vec![1, length], ids)).map_err(tensor_error)?;
        let attention_mask =
            Tensor::from_array((vec![1, length], vec![1i64; length])).map_err(tensor_error)?;
        let token_type_ids =
            Tensor::from_array((vec![1, length], vec![0i64; length])).map_err(tensor_error)?;
        let outputs = self
            .accent
            .run(ort::inputs![
                "input_ids" => input_ids,
                "attention_mask" => attention_mask,
                "token_type_ids" => token_type_ids
            ])
            .map_err(run_error)?;
        let (shape, logits) = outputs
            .get("logits")
            .ok_or_else(logits_missing)?
            .try_extract_tensor::<f32>()
            .map_err(logits_error)?;
        let shape = shape.to_vec();
        let classes = shape.last().copied().unwrap_or(0) as usize;
        if classes == 0
            || shape.first().copied() != Some(1)
            || shape.get(1).copied() != Some(length as i64)
        {
            return Err(synthesis_error(format!(
                "unexpected accent logits shape {shape:?} for {length} tokens"
            )));
        }
        // The model labels each character on its own, so several vowels of one
        // word can carry STRESS_PRIMARY (да́рья́).  A word has one primary
        // stress: keep the vowel the model is most sure of.  Position 0 and
        // len(lower) + 1 are BOS and EOS, which is why the loop starts at 1.
        let mut best: Option<(usize, f32)> = None;
        for position in 1..=chars.len() {
            let row = &logits[position * classes..(position + 1) * classes];
            let probabilities = softmax(row);
            let label = argmax(row);
            let confidence = probabilities[label];
            if self.accent_labels.get(label).map(String::as_str) == Some("STRESS_PRIMARY")
                && confidence >= ACCENT_CONFIDENCE
                && RU_VOWELS.contains(chars[position - 1])
            {
                // `max()` keeps the first of equal keys; a strict comparison
                // does the same here.
                if best.is_none_or(|(_, previous)| confidence > previous) {
                    best = Some((position, confidence));
                }
            }
        }
        let Some((at, _)) = best else {
            return Ok(word.to_string());
        };
        let word_chars: Vec<char> = word.chars().collect();
        let at = at.min(word_chars.len());
        let mut out = String::with_capacity(word.len() + STRESS_TOKEN.len_utf8());
        out.extend(&word_chars[..at]);
        out.push(STRESS_TOKEN);
        out.extend(&word_chars[at..]);
        Ok(out)
    }
}

/// Run a token-classification model and give one label per word of *text*
/// (`_predict_word_labels`).
///
/// The words are those of [`prep::split_by_words`], so the list is
/// index-aligned with the pipeline's word list.  A word's label is the argmax
/// of the mean probabilities of its tokens.  A punctuation run is one word,
/// although the BERT pre-tokenizer cuts it into one word per character.  A word
/// with no token gets `None`.
///
/// A text past the model's position limit is split in half at a space and each
/// half is labelled on its own, so no word loses its label to truncation.
fn predict_word_labels(
    session: &mut Session,
    tok: &WordPieceTok,
    labels: &[String],
    text: &str,
    has_tti: bool,
) -> Result<Vec<Option<String>>> {
    let (mut ids, mut attention_mask) = tok.tok.encode(text)?;
    if ids.len() > MAX_TOKENS {
        let words: Vec<&str> = text.split(' ').collect();
        let half = words.len() / 2;
        if half > 0 {
            let left = words[..half].join(" ");
            let right = words[half..].join(" ");
            let mut result = predict_word_labels(session, tok, labels, &left, has_tti)?;
            result.extend(predict_word_labels(session, tok, labels, &right, has_tti)?);
            return Ok(result);
        }
        // One run without spaces: keep its head and the closing [SEP].
        let last_id = *ids.last().expect("encodings always carry specials");
        let last_mask = *attention_mask
            .last()
            .expect("encodings always carry specials");
        ids.truncate(MAX_TOKENS - 1);
        attention_mask.truncate(MAX_TOKENS - 1);
        ids.push(last_id);
        attention_mask.push(last_mask);
    }

    let word_ids = tok.word_ids(&ids);
    let length = ids.len();
    let input_ids = Tensor::from_array((vec![1, length], ids)).map_err(tensor_error)?;
    let attention_mask =
        Tensor::from_array((vec![1, length], attention_mask)).map_err(tensor_error)?;
    let outputs = if has_tti {
        let token_type_ids =
            Tensor::from_array((vec![1, length], vec![0i64; length])).map_err(tensor_error)?;
        session
            .run(ort::inputs![
                "input_ids" => input_ids,
                "attention_mask" => attention_mask,
                "token_type_ids" => token_type_ids
            ])
            .map_err(run_error)?
    } else {
        session
            .run(ort::inputs![
                "input_ids" => input_ids,
                "attention_mask" => attention_mask
            ])
            .map_err(run_error)?
    };
    let (shape, logits) = outputs
        .get("logits")
        .ok_or_else(logits_missing)?
        .try_extract_tensor::<f32>()
        .map_err(logits_error)?;
    let shape = shape.to_vec();
    let sequence = shape.get(1).copied().unwrap_or(0) as usize;
    let classes = shape.get(2).copied().unwrap_or(0) as usize;
    if sequence != length || classes == 0 {
        return Err(synthesis_error(format!(
            "unexpected logits shape {shape:?} for {length} tokens"
        )));
    }
    let probabilities: Vec<Vec<f32>> = (0..length)
        .map(|row| softmax(&logits[row * classes..(row + 1) * classes]))
        .collect();

    let spans = prep::word_spans(text);
    let pretokens = tok.pretoken_spans(text);
    let mut char_word = vec![None; text.chars().count()];
    for (word, &(start, end)) in spans.iter().enumerate() {
        for slot in &mut char_word[start..end] {
            *slot = Some(word);
        }
    }
    let mut word_probs: Vec<Vec<&[f32]>> = vec![Vec::new(); spans.len()];
    for (token, word_id) in word_ids.iter().enumerate() {
        let Some(word_id) = *word_id else {
            continue;
        };
        let Some(&(start, _)) = pretokens.get(word_id) else {
            continue;
        };
        if let Some(Some(word)) = char_word.get(start) {
            word_probs[*word].push(&probabilities[token]);
        }
    }
    Ok((0..spans.len())
        .map(|word| {
            let rows = &word_probs[word];
            if rows.is_empty() {
                return None;
            }
            let mut sums = vec![0f32; classes];
            for row in rows {
                for (class, value) in row.iter().enumerate() {
                    sums[class] += value;
                }
            }
            labels.get(argmax(&sums)).cloned()
        })
        .collect())
}

/// *text* in NFC without the input stress marks that sit on a stress base.
fn without_input_marks(text: &str) -> Vec<char> {
    let composed = prep::composed(text);
    let mut base = Vec::with_capacity(composed.chars().count());
    let mut letter: Option<char> = None;
    for ch in composed.chars() {
        if ch == STRESS_TOKEN && letter.is_some_and(prep::is_stress_base) {
            continue;
        }
        if !prep::is_combining(ch) {
            letter = Some(ch);
        }
        base.push(ch);
    }
    base
}

/// Softmax over one logits row (`_softmax`).
fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|value| (value - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    exps.into_iter().map(|value| value / sum).collect()
}

/// First index of the maximum, matching `numpy.argmax`.
fn argmax(values: &[f32]) -> usize {
    let mut best = 0;
    for (index, value) in values.iter().enumerate() {
        if *value > values[best] {
            best = index;
        }
    }
    best
}

/// Apply a `+`-marked dictionary form to the original *word*.
///
/// `stressed` uses `+`-before-vowel notation; for every `+` at position `p` the
/// vowel in the original word is at `p - (number of '+' seen so far)`.  The
/// combining acute goes AFTER that vowel.
fn apply_dict_stress(word: &str, stressed: &str) -> String {
    let plus_positions: Vec<usize> = stressed
        .chars()
        .enumerate()
        .filter(|(_, ch)| *ch == '+')
        .map(|(index, _)| index)
        .collect();
    let mut chars: Vec<char> = word.chars().collect();
    // Apply insertions in reverse order to keep indices stable.
    for (order, &position) in plus_positions.iter().enumerate().rev() {
        let vowel = position - order;
        if vowel < chars.len()
            && chars[vowel]
                .to_lowercase()
                .next()
                .is_some_and(|ch| RU_VOWELS.contains(ch))
        {
            chars.insert(vowel + 1, STRESS_TOKEN);
        }
    }
    chars.into_iter().collect()
}

/// Any punctuation character of `_has_punct`.
fn has_punct(text: &str) -> bool {
    text.chars()
        .any(|ch| "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".contains(ch))
}

/// Vowels of `_count_vowels`.
fn count_vowels(text: &str) -> usize {
    text.chars()
        .filter(|ch| COUNTED_VOWELS.contains(*ch))
        .count()
}

/// Read `id2label` of a token-classification config into a label vector.
fn read_id2label(path: &Path) -> Result<Vec<String>> {
    let text = fs::read_to_string(path).map_err(|e| read_error(path, e))?;
    let config: Value = serde_json::from_str(&text).map_err(|e| read_error(path, e))?;
    let map = config
        .get("id2label")
        .and_then(Value::as_object)
        .ok_or_else(|| format_error(path, "id2label is missing"))?;
    let size = map
        .keys()
        .filter_map(|key| key.parse::<usize>().ok())
        .max()
        .map_or(0, |max| max + 1);
    let mut labels = vec![String::new(); size];
    for (key, value) in map {
        if let (Ok(index), Some(label)) = (key.parse::<usize>(), value.as_str()) {
            if let Some(slot) = labels.get_mut(index) {
                *slot = label.to_string();
            }
        }
    }
    Ok(labels)
}

/// Character vocabulary of the accent model: every one-character line.
fn read_char_vocab(path: &Path) -> Result<HashMap<char, i64>> {
    let text = fs::read_to_string(path).map_err(|e| read_error(path, e))?;
    Ok(text
        .lines()
        .enumerate()
        .filter_map(|(id, line)| {
            let mut chars = line.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => Some((ch, id as i64)),
                _ => None,
            }
        })
        .collect())
}

/// Read one gzip-compressed JSON dictionary.
fn load_json_gz<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let file = fs::File::open(path).map_err(|e| read_error(path, e))?;
    let reader = flate2::read::GzDecoder::new(file);
    serde_json::from_reader(reader).map_err(|e| read_error(path, e))
}

/// Open one ONNX graph.
fn open_session(path: &Path) -> Result<Session> {
    // The accent pass is sequential and runs on the synthesis path, so one
    // intra-op thread per session avoids oversubscribing the core budget the
    // synthesis lanes already manage (`default_threads`).
    Session::builder()
        .map_err(|e| synthesis_error(format!("session builder: {e}")))?
        .with_intra_threads(1)
        .map_err(|e| synthesis_error(format!("with_intra_threads(1): {e}")))?
        .commit_from_file(path)
        .map_err(|e| synthesis_error(format!("cannot open {}: {e}", path.display())))
}

fn to_i64(values: &[u32]) -> Vec<i64> {
    values.iter().map(|&value| i64::from(value)).collect()
}

fn synthesis_error(detail: impl std::fmt::Display) -> Error {
    Error::Synthesis(format!("accent: {detail}"))
}

fn read_error(path: &Path, error: impl std::fmt::Display) -> Error {
    synthesis_error(format!("cannot read {}: {error}", path.display()))
}

fn format_error(path: &Path, detail: &str) -> Error {
    synthesis_error(format!("{}: {detail}", path.display()))
}

fn encode_error(error: impl std::fmt::Display) -> Error {
    synthesis_error(format!("tokenizer: {error}"))
}

fn tensor_error(error: impl std::fmt::Display) -> Error {
    synthesis_error(format!("tensor: {error}"))
}

fn run_error(error: impl std::fmt::Display) -> Error {
    synthesis_error(format!("model run: {error}"))
}

fn logits_missing() -> Error {
    synthesis_error("model output logits missing")
}

fn logits_error(error: impl std::fmt::Display) -> Error {
    synthesis_error(format!("cannot read logits: {error}"))
}
