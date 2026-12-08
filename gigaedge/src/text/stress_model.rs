//! The stress of a word that no dictionary knows: a small network over the
//! letters.
//!
//! Inputs, `int64 [1, letters + 2]`: `input_ids` (`[bos]`, an id per letter,
//! `[eos]`), `attention_mask` (ones), `token_type_ids` (zeros). Output
//! `logits [1, letters + 2, 3]`: no stress, stress, secondary stress. The
//! vocabulary is a symbol per line, the id is the number of the line; it must
//! have `[unk]`, `[bos]` and `[eos]`. One more line, `[positions]<TAB>N`, is
//! not a symbol and takes no id: the model has N positions, so a word of more
//! than N - 2 letters does not fit it.

use std::path::Path;

use ort::session::Session;
use ort::value::Tensor;

use crate::error::{Error, Result};

use super::letters::{is_russian_word, is_vowel, letter_at, letter_count};

const CLASSES: usize = 3;
const STRESS_CLASS: usize = 1;
const LETTERS: usize = 33; // а..я, ё
const MAX_POSITIONS: usize = 1 << 20;
const POSITIONS_KEY: &str = "[positions]\t";

/// The stress model and its vocabulary.
pub(crate) struct StressModel {
    path: String,
    session: Session,
    letter_ids: [i64; LETTERS],
    bos: i64,
    eos: i64,
    max_letters: usize,
}

impl StressModel {
    /// Open `model_path` and read its vocabulary from `vocabulary_path`.
    pub(crate) fn load(model_path: &Path, vocabulary_path: &Path) -> Result<Self> {
        let path = model_path.display().to_string();
        let session = Session::builder()
            .map_err(|e| Error::BundleCorrupt(format!("model '{path}': session builder: {e}")))?
            .with_intra_threads(1)
            .map_err(|e| Error::BundleCorrupt(format!("model '{path}': threads: {e}")))?
            .commit_from_file(model_path)
            .map_err(|e| Error::BundleCorrupt(format!("model '{path}': {e}")))?;
        check_model(&session, &path)?;

        let name = vocabulary_path.display().to_string();
        let bytes = std::fs::read(vocabulary_path)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {name}: {e}")))?;
        let mut vocabulary = String::from_utf8(bytes).map_err(|e| {
            Error::BundleCorrupt(format!(
                "{name}: invalid UTF-8 at byte {}",
                e.utf8_error().valid_up_to()
            ))
        })?;
        let max_letters = take_positions(&mut vocabulary, &name, 3)? - 2;

        let mut unknown = None;
        let mut bos = None;
        let mut eos = None;
        let mut letters: [Option<i64>; LETTERS] = [None; LETTERS];
        for (id, line) in vocabulary.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            match line {
                "[unk]" => unknown = Some(id as i64),
                "[bos]" => bos = Some(id as i64),
                "[eos]" => eos = Some(id as i64),
                _ => {
                    if is_russian_word(line) && letter_count(line) == 1 {
                        let letter = letter_at(line, 0).unwrap_or('а');
                        let index = letter_index(letter);
                        if let Some(index) = index {
                            letters[index] = Some(id as i64);
                        }
                    }
                }
            }
        }
        let Some(unknown) = unknown else {
            return Err(Error::BundleCorrupt(format!(
                "model vocabulary '{name}' has no [unk], [bos] or [eos]"
            )));
        };
        let (Some(bos), Some(eos)) = (bos, eos) else {
            return Err(Error::BundleCorrupt(format!(
                "model vocabulary '{name}' has no [unk], [bos] or [eos]"
            )));
        };
        let mut letter_ids = [unknown; LETTERS];
        for (index, id) in letters.iter().enumerate() {
            if let Some(id) = id {
                letter_ids[index] = *id;
            }
        }
        Ok(Self {
            path,
            session,
            letter_ids,
            bos,
            eos,
            max_letters,
        })
    }

    /// Longer words do not fit the positions of the model.
    pub(crate) fn max_letters(&self) -> usize {
        self.max_letters
    }

    /// The letter of the stressed vowel of a word of the letters а-я and ё
    /// that has a vowel: the vowel with the highest log-odds of the stress
    /// class, `logit - ln(exp(the other two logits))`; the last of the equal
    /// ones.
    pub(crate) fn stressed_letter(&mut self, word: &str) -> Result<usize> {
        let path = self.path.clone();
        let fail = |what: String| Error::Synthesis(format!("model '{path}': {what}"));
        let letters = letter_count(word);
        if letters > self.max_letters {
            return Err(Error::InvalidText(format!(
                "stress model: the word {word:?} is longer than the model takes"
            )));
        }
        let length = letters + 2;
        let mut ids = Vec::with_capacity(length);
        ids.push(self.bos);
        for index in 0..letters {
            let letter = letter_at(word, index).unwrap_or('а');
            ids.push(self.letter_ids[letter_index(letter).unwrap_or(0)]);
        }
        ids.push(self.eos);
        let input_ids = Tensor::from_array((vec![1, length], ids))
            .map_err(|e| fail(format!("input_ids tensor: {e}")))?;
        let attention = Tensor::from_array((vec![1, length], vec![1i64; length]))
            .map_err(|e| fail(format!("attention_mask tensor: {e}")))?;
        let token_types = Tensor::from_array((vec![1, length], vec![0i64; length]))
            .map_err(|e| fail(format!("token_type_ids tensor: {e}")))?;
        let outputs = self
            .session
            .run(ort::inputs![
                "input_ids" => input_ids,
                "attention_mask" => attention,
                "token_type_ids" => token_types
            ])
            .map_err(|e| fail(format!("{e}")))?;
        let Some(output) = outputs.get("logits") else {
            return Err(fail("the output 'logits' is missing".to_string()));
        };
        let (shape, logits) = output
            .try_extract_tensor::<f32>()
            .map_err(|e| fail(format!("the output 'logits': {e}")))?;
        if shape.len() != 3
            || shape[0] != 1
            || shape[1] != length as i64
            || shape[2] != CLASSES as i64
        {
            return Err(fail(format!(
                "the output 'logits' is not [1, letters + 2, 3]: {shape:?}"
            )));
        }

        let mut best = None;
        let mut best_margin = 0.0f64;
        for index in 0..letters {
            if !letter_at(word, index).is_some_and(is_vowel) {
                continue;
            }
            let row = &logits[(index + 1) * CLASSES..(index + 2) * CLASSES];
            // The log-odds of the stress against the other two classes: grows
            // with its probability and does not round to the same value for
            // two sure vowels.
            let none = row[0] as f64;
            let secondary = row[2] as f64;
            let margin = row[STRESS_CLASS] as f64
                - (none.max(secondary) + (-(none - secondary).abs()).exp().ln_1p());
            if !margin.is_finite() {
                return Err(fail("the output 'logits' is not a number".to_string()));
            }
            if best.is_none() || margin >= best_margin {
                best = Some(index);
                best_margin = margin;
            }
        }
        best.ok_or_else(|| fail("a word without vowels".to_string()))
    }
}

/// The index of a Russian letter in the vocabulary: а..я, then ё.
fn letter_index(letter: char) -> Option<usize> {
    match letter {
        'а'..='я' => Some(letter as usize - 'а' as usize),
        'ё' => Some(LETTERS - 1),
        _ => None,
    }
}

/// Check the inputs and the output the stage writes and reads.
fn check_model(session: &Session, path: &str) -> Result<()> {
    let inputs: Vec<&str> = session.inputs().iter().map(|input| input.name()).collect();
    for name in ["input_ids", "attention_mask", "token_type_ids"] {
        if !inputs.contains(&name) {
            return Err(Error::BundleCorrupt(format!(
                "model '{path}' has no input '{name}'"
            )));
        }
    }
    if inputs.len() != 3 {
        return Err(Error::BundleCorrupt(format!(
            "model '{path}' has inputs the stage does not fill"
        )));
    }
    if !session
        .outputs()
        .iter()
        .any(|output| output.name() == "logits")
    {
        return Err(Error::BundleCorrupt(format!(
            "model '{path}' has no output 'logits'"
        )));
    }
    Ok(())
}

/// Take the `[positions]<TAB>N` line out of the vocabulary and return N.
fn take_positions(vocabulary: &mut String, name: &str, least: usize) -> Result<usize> {
    let mut begin = 0;
    while begin < vocabulary.len() {
        let end = vocabulary[begin..]
            .find('\n')
            .map(|at| begin + at)
            .unwrap_or(vocabulary.len());
        if vocabulary[begin..].starts_with(POSITIONS_KEY) {
            let number = &vocabulary[begin + POSITIONS_KEY.len()..end];
            let number = number.strip_suffix('\r').unwrap_or(number);
            let line = vocabulary[..begin].matches('\n').count() + 1;
            let positions: usize = number.parse().map_err(|_| {
                Error::BundleCorrupt(format!("{name}:{line}: bad [positions] line"))
            })?;
            if number.is_empty() || positions < least || positions > MAX_POSITIONS {
                return Err(Error::BundleCorrupt(format!(
                    "{name}:{line}: bad [positions] line"
                )));
            }
            vocabulary.replace_range(begin..(end + 1).min(vocabulary.len()), "");
            return Ok(positions);
        }
        begin = end + 1;
    }
    Err(Error::BundleCorrupt(format!(
        "model vocabulary '{name}' has no [positions] line"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_line_is_taken_out() {
        let mut vocabulary = String::from("а\n[positions]\t60\n[unk]\n");
        assert_eq!(
            take_positions(&mut vocabulary, "stress_vocab.txt", 3).unwrap(),
            60
        );
        assert!(!vocabulary.contains("[positions]"));
        assert!(vocabulary.contains("[unk]"));
    }

    #[test]
    fn missing_positions_line_is_an_error() {
        let mut vocabulary = String::from("а\n[unk]\n");
        let error = take_positions(&mut vocabulary, "stress_vocab.txt", 3).unwrap_err();
        assert!(format!("{error}").contains("no [positions] line"));
    }

    #[test]
    fn bad_positions_line_names_the_line() {
        for line in ["[positions]\t0", "[positions]\t99999999", "[positions]\tx"] {
            let mut vocabulary = String::from("а\n");
            vocabulary.push_str(line);
            vocabulary.push('\n');
            let error = take_positions(&mut vocabulary, "stress_vocab.txt", 3).unwrap_err();
            let text = format!("{error}");
            assert!(text.contains("stress_vocab.txt:2"), "{text}");
        }
    }
}
