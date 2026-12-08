//! The acoustic alphabet: the marked text becomes `text_ids`, with a blank
//! symbol between symbols when the voice asks for it.

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::voice::VoiceConfig;

/// The symbols of the voice in id order; the id is the position in
/// `supported_characters`.
#[derive(Debug, Clone)]
pub struct Alphabet {
    symbols: Vec<char>,
    index: HashMap<char, usize>,
}

impl Alphabet {
    pub fn parse(supported: &str) -> Result<Self> {
        let mut symbols = Vec::with_capacity(supported.chars().count());
        let mut index = HashMap::new();
        for ch in supported.chars() {
            if index.contains_key(&ch) {
                return Err(Error::BundleCorrupt(format!(
                    "voice.json: supported_characters repeats {ch:?}"
                )));
            }
            index.insert(ch, symbols.len());
            symbols.push(ch);
        }
        if symbols.is_empty() {
            return Err(Error::BundleCorrupt(
                "voice.json: supported_characters is empty".to_string(),
            ));
        }
        Ok(Self { symbols, index })
    }

    pub fn from_voice(voice: &VoiceConfig) -> Result<Self> {
        Self::parse(&voice.supported_characters)
    }

    pub fn index(&self, ch: char) -> Option<usize> {
        self.index.get(&ch).copied()
    }

    pub fn symbol(&self, id: usize) -> Option<char> {
        self.symbols.get(id).copied()
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

/// Russian and English letters, as the upstream models classify them.
pub fn is_letter(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ('А'..='я').contains(&ch) || ch == 'ё' || ch == 'Ё'
}

/// Encoded `text_ids` and the properties the model setup needs.
#[derive(Debug, Clone)]
pub struct Symbols {
    pub ids: Vec<i64>,
    /// The symbols without the interspersed blanks.
    pub count: usize,
    /// At least one symbol is a letter (otherwise the sentence is not speech).
    pub letters: bool,
}

/// Encode the marked text, refusing symbols outside the voice alphabet and
/// sentences over `max_symbols`.
pub fn encode(
    marked: &str,
    voice: &VoiceConfig,
    alphabet: &Alphabet,
    max_symbols: usize,
) -> Result<Symbols> {
    let mut ids = Vec::new();
    let mut count = 0usize;
    let mut letters = false;
    for (pos, ch) in marked.char_indices() {
        if count == max_symbols {
            return Err(Error::InvalidText(format!(
                "a sentence of more than {max_symbols} symbols"
            )));
        }
        let Some(id) = alphabet.index(ch) else {
            return Err(Error::InvalidText(format!(
                "symbol {ch:?} at byte {pos} is not in the voice alphabet"
            )));
        };
        if voice.blank_intersperse {
            ids.push(0);
        }
        ids.push(id as i64);
        count += 1;
        letters = letters || is_letter(ch);
    }
    if voice.blank_intersperse {
        ids.push(0);
    }
    Ok(Symbols {
        ids,
        count,
        letters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn voice() -> VoiceConfig {
        VoiceConfig {
            supported_characters: "_ абвгдеёжзийклмнопрстуфхцчшщъыьэюяАЯОЁУЮЫИЭЕ^".to_string(),
            gain_db: 0.0,
            pause_threshold: 0.7,
            pause_rules: vec![],
            feature_names: vec![],
            force_feature_label_dict: BTreeMap::new(),
            question_label_dict: BTreeMap::new(),
            embedding_dims: vec![],
            replace_excl_by_period: false,
            layer_num: 1,
            model_type: "vits".to_string(),
            length_scale: 1.0,
            noise_scale: 0.0,
            noise_scale_w: 0.0,
            blank_intersperse: true,
            cpu_vits_configuration: crate::voice::CpuVitsConfig {
                num_frames: 32,
                flow_overlap: 23,
                decoder_overlap: 13,
                padding_parameter_size: 0,
            },
            model_sample_rate: 24_000,
            n_speakers: 2,
            use_quantization: true,
            use_questions_rules: false,
        }
    }

    #[test]
    fn blank_intersperse_doubles_plus_one() {
        let voice = voice();
        let alphabet = Alphabet::parse(&voice.supported_characters).unwrap();
        let symbols = encode("аб", &voice, &alphabet, 800).unwrap();
        assert_eq!(symbols.count, 2);
        assert_eq!(symbols.ids.len(), 5);
        assert_eq!(symbols.ids[0], 0);
        assert!(symbols.letters);
    }

    #[test]
    fn symbol_outside_alphabet_is_rejected() {
        let voice = voice();
        let alphabet = Alphabet::parse(&voice.supported_characters).unwrap();
        assert!(matches!(
            encode("a", &voice, &alphabet, 800),
            Err(Error::InvalidText(_))
        ));
    }

    #[test]
    fn limit_is_enforced() {
        let voice = voice();
        let alphabet = Alphabet::parse(&voice.supported_characters).unwrap();
        assert!(matches!(
            encode("аб", &voice, &alphabet, 1),
            Err(Error::InvalidText(_))
        ));
    }
}
