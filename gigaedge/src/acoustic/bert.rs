//! The BERT first layer: WordPiece tokens of the plain text and their
//! embeddings (`token_ids`/`attention_mask` in, `encodings` out), windowed.

use std::path::Path;

use ort::session::Session;
use ort::value::Tensor;

use crate::acoustic::wordpiece::{WordPiece, WordPieceToken};
use crate::error::{Error, Result};

/// The model takes at most this many tokens at once; a longer text goes window
/// by window.
pub const WINDOW: usize = 511;

/// Tokens and their embeddings, row by row.
#[derive(Debug, Clone, Default)]
pub struct BertEmbeddings {
    pub tokens: Vec<WordPieceToken>,
    pub values: Vec<f32>,
    pub size: usize,
}

/// The BERT session and the tokenizer.
pub struct Bert {
    session: Session,
    wordpiece: WordPiece,
}

impl Bert {
    pub fn open(model: &Path, vocab: &Path, threads: usize) -> Result<Self> {
        let session = super::model::open_session(model, threads)?;
        let wordpiece = WordPiece::load(vocab)?;
        Ok(Self { session, wordpiece })
    }

    pub fn embed(&mut self, plain: &str) -> Result<BertEmbeddings> {
        let tokens = self.wordpiece.tokenize(plain);
        let mut result = BertEmbeddings {
            tokens: tokens.clone(),
            values: Vec::new(),
            size: 0,
        };
        let mut begin = 0;
        while begin < tokens.len() {
            let count = WINDOW.min(tokens.len() - begin);
            let ids: Vec<i64> = tokens[begin..begin + count]
                .iter()
                .map(|token| token.id)
                .collect();
            let mask = vec![1i64; count];
            let inputs = ort::inputs![
                "token_ids" => Tensor::from_array((vec![1usize, count], ids))
                    .map_err(|e| Error::Synthesis(format!("token_ids tensor: {e}")))?,
                "attention_mask" => Tensor::from_array((vec![1usize, count], mask))
                    .map_err(|e| Error::Synthesis(format!("attention_mask tensor: {e}")))?,
            ];
            let outputs = self
                .session
                .run(inputs)
                .map_err(|e| Error::Synthesis(format!("bert.onnx: {e}")))?;
            let (shape, values) = outputs
                .get("encodings")
                .ok_or_else(|| Error::Synthesis("bert.onnx has no encodings output".to_string()))?
                .try_extract_tensor::<f32>()
                .map_err(|e| Error::Synthesis(format!("bert.onnx encodings: {e}")))?;
            let dims: Vec<usize> = shape.iter().map(|&dim| dim as usize).collect();
            if dims.len() != 3 || dims[0] != 1 || dims[1] != count || dims[2] == 0 {
                return Err(Error::Synthesis(format!(
                    "BERT encodings have an unexpected shape {dims:?}"
                )));
            }
            if result.size != 0 && dims[2] != result.size {
                return Err(Error::Synthesis(
                    "BERT encodings change their feature size".to_string(),
                ));
            }
            result.size = dims[2];
            result.values.extend_from_slice(values);
            begin += count;
        }
        Ok(result)
    }
}
