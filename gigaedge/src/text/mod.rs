//! The pronunciation stage of the GigaEdge frontend.
//!
//! RuVox has already normalized the text: Russian words, punctuation, expanded
//! numbers and units, transliterated Latin. This module ports only the parts of
//! the upstream C++ frontend that decide pronunciation and the acoustic input:
//! sentence boundaries, stress (dictionary and unknown-word model), `ё`,
//! homograph rules and priors, overrides, hyphenated compounds, and the
//! plain/marked spellings the acoustic model consumes.

pub mod homographs;
pub mod letters;
pub mod marked;
pub mod paragraph;
pub mod sentence;
pub mod stress;
pub mod stress_dict;
pub mod stress_model;
mod table;

pub use homographs::HomographTable;
pub use paragraph::{MAX_PARAGRAPH_CHARS, ParagraphChunk, split_paragraph_chunks};
pub use sentence::{Sentence, SentenceParams, split_sentences};
pub use stress::{Join, StressItem, StressParams, StressSource, Stresser};
pub use stress_dict::StressDict;

/// A byte range inside a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextRange {
    pub begin: usize,
    pub size: usize,
}

impl TextRange {
    pub fn new(begin: usize, size: usize) -> Self {
        Self { begin, size }
    }

    pub fn end(&self) -> usize {
        self.begin + self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
}

/// A word in both spellings, plus its range in the input sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedWord {
    /// Range in [`PreparedSentence::plain`].
    pub plain: TextRange,
    /// Range in [`PreparedSentence::marked`].
    pub marked: TextRange,
    /// Range of the written word in the stress-stage input.
    pub source: TextRange,
}

/// One sentence in both spellings.
#[derive(Debug, Clone, Default)]
pub struct PreparedSentence {
    /// Lower-case normalized text: the input of BERT.
    pub plain: String,
    /// The voice alphabet: upper-case stressed vowels, `ё`, `^` pauses.
    pub marked: String,
    /// Words in order; spaces, marks and pauses are outside the ranges.
    pub words: Vec<PreparedWord>,
}

impl PreparedSentence {
    /// Check that the ranges lie in order inside both strings, on UTF-8
    /// boundaries. Mirrors the C++ `CheckWords`.
    pub fn check(&self) -> Result<(), String> {
        let mut plain_end = 0;
        let mut marked_end = 0;
        for (index, word) in self.words.iter().enumerate() {
            for (text, range, end) in [
                (&self.plain, word.plain, &mut plain_end),
                (&self.marked, word.marked, &mut marked_end),
            ] {
                if range.begin < *end
                    || range.begin > text.len()
                    || range.end() > text.len()
                    || !text.is_char_boundary(range.begin)
                    || !text.is_char_boundary(range.end())
                {
                    return Err(format!("word {index} is out of order or out of its text"));
                }
                *end = range.end();
            }
        }
        Ok(())
    }
}
