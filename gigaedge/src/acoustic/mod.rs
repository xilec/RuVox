//! The acoustic side of the GigaEdge engine: BERT, the VITS graphs, the
//! streaming flow/decoder state, the pause model and the WAV float samples.
//!
//! The acoustic model consumes a [`crate::text::PreparedSentence`]: the plain
//! spelling for BERT and the marked spelling for the duration model.

pub mod bert;
pub mod encode;
pub mod model;
pub mod prosody;
pub mod question_rules;
pub mod wordpiece;

pub use encode::{Alphabet, Symbols, encode};
pub use model::{AcousticModel, AcousticParams, WordFrames};
pub use prosody::make_labels;
pub use question_rules::QuestionRules;
pub use wordpiece::{WordPiece, WordPieceToken};
