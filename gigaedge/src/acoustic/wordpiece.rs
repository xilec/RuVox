//! The BERT WordPiece tokenizer of the voice: `bert_vocab.txt` is one token per
//! line, the id is the line number, and `##` marks a continuation piece.

use std::collections::HashMap;
use std::path::Path;

use crate::error::{Error, Result};
use crate::text::TextRange;

/// One token of the plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordPieceToken {
    pub id: i64,
    /// The bytes of the plain text the token covers.
    pub range: TextRange,
    /// The whole word was replaced by `[UNK]`.
    pub unknown: bool,
}

/// A WordPiece vocabulary with the upstream tokenization rules.
pub struct WordPiece {
    ids: HashMap<String, i64>,
    unknown_id: i64,
    max_word_length: usize,
}

/// The upstream limit on a single word, in code points.
pub const MAX_WORD_LENGTH: usize = 100;

impl WordPiece {
    /// Read a vocabulary file.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        Self::parse(&text)
    }

    /// Parse the vocabulary text (one token per line, empty lines skipped).
    pub fn parse(vocab: &str) -> Result<Self> {
        Self::parse_with_limit(vocab, MAX_WORD_LENGTH)
    }

    pub fn parse_with_limit(vocab: &str, max_word_length: usize) -> Result<Self> {
        let mut ids = HashMap::new();
        let mut id = 0i64;
        for line in vocab.lines() {
            let token = line.strip_suffix('\r').unwrap_or(line);
            if !token.is_empty() {
                ids.insert(token.to_string(), id);
                id += 1;
            }
        }
        let unknown_id = *ids
            .get("[UNK]")
            .ok_or_else(|| Error::BundleCorrupt("the BERT vocabulary has no [UNK]".to_string()))?;
        Ok(Self {
            ids,
            unknown_id,
            max_word_length,
        })
    }

    pub fn unknown_id(&self) -> i64 {
        self.unknown_id
    }

    /// Tokenize the plain text the way the upstream tokenizer does.
    pub fn tokenize(&self, text: &str) -> Vec<WordPieceToken> {
        let mut tokens = Vec::new();
        let mut word: Option<usize> = None;
        for (pos, ch) in text.char_indices() {
            let space = is_space(ch);
            let punctuation = is_punctuation(ch);
            if (space || punctuation) && word.is_some() {
                self.add_word(text, word.take().unwrap(), pos, &mut tokens);
            }
            if punctuation {
                self.add_word(text, pos, pos + ch.len_utf8(), &mut tokens);
            } else if !space && word.is_none() {
                word = Some(pos);
            }
        }
        if let Some(begin) = word {
            self.add_word(text, begin, text.len(), &mut tokens);
        }
        tokens
    }

    fn add_word(&self, text: &str, begin: usize, end: usize, tokens: &mut Vec<WordPieceToken>) {
        // Code point boundaries of the word; an overlong word is cut short
        // exactly like the C++ tokenizer does.
        let mut bounds = Vec::new();
        for (pos, _) in text[begin..end].char_indices() {
            if bounds.len() > self.max_word_length {
                break;
            }
            bounds.push(begin + pos);
        }
        bounds.push(end);

        let first = tokens.len();
        let mut start = 0usize;
        while start + 1 < bounds.len() && bounds.len() <= self.max_word_length + 1 {
            let mut stop = bounds.len() - 1;
            let mut found = false;
            while stop > start {
                let mut piece = String::new();
                if start > 0 {
                    piece.push_str("##");
                }
                piece.push_str(&text[bounds[start]..bounds[stop]]);
                if let Some(id) = self.ids.get(&piece) {
                    tokens.push(WordPieceToken {
                        id: *id,
                        range: TextRange::new(bounds[start], bounds[stop] - bounds[start]),
                        unknown: false,
                    });
                    found = true;
                    break;
                }
                stop -= 1;
            }
            if !found {
                tokens.truncate(first);
                break;
            }
            start = stop;
        }
        if tokens.len() == first {
            tokens.push(WordPieceToken {
                id: self.unknown_id,
                range: TextRange::new(begin, end - begin),
                unknown: true,
            });
        }
    }
}

fn is_space(ch: char) -> bool {
    ch == ' ' || ('\t'..='\r').contains(&ch)
}

fn is_punctuation(ch: char) -> bool {
    ('!'..='/').contains(&ch)
        || (':'..='@').contains(&ch)
        || ('['..='`').contains(&ch)
        || ('{'..='~').contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab() -> &'static str {
        "[PAD]\n[UNK]\n[CLS]\n[SEP]\nпривет\nмир\n,\n.\n##ет\n"
    }

    #[test]
    fn tokenizes_words_and_punctuation() {
        let wp = WordPiece::parse(vocab()).unwrap();
        let tokens = wp.tokenize("привет, мир.");
        let pieces: Vec<&str> = tokens
            .iter()
            .map(|t| &"привет, мир."[t.range.begin..t.range.end()])
            .collect();
        assert_eq!(pieces, ["привет", ",", "мир", "."]);
        assert!(tokens.iter().all(|t| !t.unknown));
    }

    #[test]
    fn unknown_word_is_one_token() {
        let wp = WordPiece::parse(vocab()).unwrap();
        let tokens = wp.tokenize("слон");
        assert_eq!(tokens.len(), 1);
        assert!(tokens[0].unknown);
        assert_eq!(tokens[0].id, wp.unknown_id());
        assert_eq!(tokens[0].range, TextRange::new(0, "слон".len()));
    }

    #[test]
    fn continuation_piece_uses_double_hash() {
        let wp = WordPiece::parse(vocab()).unwrap();
        let tokens = wp.tokenize("привет");
        assert_eq!(tokens.len(), 1);
        assert!(!tokens[0].unknown);
    }
}
