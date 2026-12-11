//! Prosody labels for the duration model: the `qf0_logits` argmax per letter,
//! the voice's forced labels and the question labels. Ported from
//! `prosody.cpp`.

use crate::acoustic::encode::is_letter;
use crate::acoustic::question_rules::QuestionRules;
use crate::acoustic::wordpiece::WordPieceToken;
use crate::error::{Error, Result};
use crate::text::{PreparedSentence, TextRange};
use crate::voice::VoiceConfig;

/// The `speed` prosody label every token carries. The duration model reads
/// higher labels as slower speech; the model's own prediction drifts with the
/// text (a number-heavy line ran away from its neighbours), and bounding it to
/// `3..=4` kept the whole voice slow. One fixed label keeps the voice's tempo
/// stable across texts.
const SPEED_LABEL: i64 = 2;
/// Build `q_labels` of the marked text, row by row.
pub fn make_labels(
    sentence: &PreparedSentence,
    tokens: &[WordPieceToken],
    qf0_logits: &[f32],
    qf0_shape: &[usize],
    voice: &VoiceConfig,
    question_rules: Option<&QuestionRules>,
) -> Result<Vec<i64>> {
    let dims = &voice.embedding_dims;
    let features = dims.len();
    let speed_fix = voice
        .feature_names
        .iter()
        .position(|name| name == "speed")
        .and_then(|feature| {
            let last = i64::from((*voice.embedding_dims.get(feature)?).saturating_sub(1));
            Some((feature, SPEED_LABEL.min(last)))
        });
    check_shape(qf0_shape, tokens.len(), voice)?;
    sentence
        .check()
        .map_err(|message| Error::InvalidText(format!("prepared sentence: {message}")))?;
    let classes = qf0_shape[2];
    let plain = &sentence.plain;
    let marked = &sentence.marked;

    // Per byte of plain: the token of a letter there, -1 when there is none.
    let mut token_at = vec![-1i64; plain.len()];
    for (token, word) in tokens.iter().enumerate() {
        let range = word.range;
        if range.begin > plain.len() || range.end() > plain.len() {
            return Err(Error::InvalidText(format!(
                "token {token} is out of the plain text"
            )));
        }
        if !word.unknown && range.size > 0 {
            let ch = plain[range.begin..].chars().next().unwrap_or(' ');
            if is_letter(ch) {
                token_at[range.begin..range.end()].fill(token as i64);
            }
        }
    }
    let mut question = vec![false; plain.len()];
    if let Some(rules) = question_rules {
        if voice.use_questions_rules {
            for span in rules.find(sentence) {
                if span.end() <= question.len() {
                    question[span.begin..span.end()].fill(true);
                }
            }
        }
    }

    let symbols: Vec<usize> = marked.char_indices().map(|(index, _)| index).collect();
    let letters = marked.chars().filter(|ch| is_letter(*ch)).count();
    let mut rows = Vec::with_capacity(symbols.len() * features);
    for _ in 0..symbols.len() {
        rows.extend(dims.iter().map(|dim| i64::from(*dim)));
    }

    let mut symbol = 0usize;
    let mut word_letters = 0usize;
    for word in &sentence.words {
        let from = letter_offsets(plain, word.plain);
        let to = letter_offsets(marked, word.marked);
        word_letters += to.len();
        for (k, marked_at) in to.iter().enumerate() {
            if from.is_empty() {
                break;
            }
            let source = from[k * from.len() / to.len()];
            let token = token_at[source];
            if token < 0 {
                continue;
            }
            while symbol < symbols.len() && symbols[symbol] != *marked_at {
                symbol += 1;
            }
            if symbol >= symbols.len() {
                return Err(Error::InvalidText(
                    "a letter of the marked text is outside the words".to_string(),
                ));
            }
            let row = &mut rows[symbol * features..(symbol + 1) * features];
            let base = token as usize * classes * features;
            for feature in 0..features {
                let count = dims[feature] as usize;
                let mut best = 0usize;
                for label in 1..count {
                    if qf0_logits[base + label * features + feature]
                        > qf0_logits[base + best * features + feature]
                    {
                        best = label;
                    }
                }
                row[feature] = best as i64;
            }
            if let Some((feature, label)) = speed_fix {
                row[feature] = label;
            }
            for (name, label) in &voice.force_feature_label_dict {
                if let Some(feature) = voice.feature_names.iter().position(|known| known == name) {
                    row[feature] = i64::from(*label);
                }
            }
            if question[source] {
                for (name, label) in &voice.question_label_dict {
                    if let Some(feature) =
                        voice.feature_names.iter().position(|known| known == name)
                    {
                        row[feature] = i64::from(*label);
                    }
                }
            }
        }
    }
    if word_letters != letters {
        return Err(Error::InvalidText(
            "a letter of the marked text is outside the words".to_string(),
        ));
    }

    if !voice.blank_intersperse {
        return Ok(rows);
    }
    let mut result: Vec<i64> = dims.iter().map(|dim| i64::from(*dim)).collect();
    for i in 0..symbols.len() {
        let row = &rows[i * features..(i + 1) * features];
        result.extend_from_slice(row);
        result.extend_from_slice(row);
    }
    Ok(result)
}

fn check_shape(shape: &[usize], tokens: usize, voice: &VoiceConfig) -> Result<()> {
    let dims = &voice.embedding_dims;
    let features = dims.len();
    let largest = dims.iter().copied().max().unwrap_or(0) as usize;
    if !dims.is_empty()
        && shape.len() == 4
        && shape[0] == 1
        && shape[1] == tokens
        && shape[2] >= largest
        && shape[3] == features
    {
        return Ok(());
    }
    Err(Error::InvalidText(format!(
        "qf0_logits of shape {shape:?}, expected [1, {tokens}, classes >= {largest}, {features}]"
    )))
}

fn letter_offsets(text: &str, range: TextRange) -> Vec<usize> {
    if range.end() > text.len() {
        return Vec::new();
    }
    text[range.begin..range.end()]
        .char_indices()
        .filter(|(_, ch)| is_letter(*ch))
        .map(|(index, _)| range.begin + index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::PreparedWord;
    use std::collections::BTreeMap;

    fn voice() -> VoiceConfig {
        VoiceConfig {
            supported_characters: "_ абвгдеёжзийклмнопрстуфхцчшщъыьэюяАЯОЁУЮЫИЭЕ^".to_string(),
            gain_db: 0.0,
            pause_threshold: 0.7,
            pause_rules: vec![],
            feature_names: vec!["loudness".to_string(), "mean_f0".to_string()],
            force_feature_label_dict: BTreeMap::new(),
            question_label_dict: BTreeMap::new(),
            embedding_dims: vec![3, 2],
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

    fn sentence() -> PreparedSentence {
        let plain = "аб".to_string();
        let marked = "Аб".to_string();
        PreparedSentence {
            words: vec![PreparedWord {
                plain: TextRange::new(0, 4),
                marked: TextRange::new(0, 4),
                source: TextRange::new(0, 4),
            }],
            plain,
            marked,
        }
    }

    fn speed_voice() -> VoiceConfig {
        let mut voice = voice();
        voice.feature_names = vec!["speed".to_string()];
        voice.embedding_dims = vec![6];
        voice.blank_intersperse = false;
        voice
    }

    fn shipped_voice() -> VoiceConfig {
        let mut voice = voice();
        voice.feature_names = vec![
            "loudness".to_string(),
            "mean_f0".to_string(),
            "left_slope".to_string(),
            "right_slope".to_string(),
            "speed".to_string(),
        ];
        voice.embedding_dims = vec![5; 5];
        voice.blank_intersperse = false;
        voice
    }

    fn speed_label(voice: &VoiceConfig, logits: &[f32]) -> i64 {
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        make_labels(&sentence(), &tokens, logits, &[1, 1, 6, 1], voice, None)
            .expect("labels")
            .first()
            .copied()
            .expect("one label")
    }

    #[test]
    fn speed_prediction_is_fixed_at_the_default() {
        let voice = speed_voice();
        assert_eq!(speed_label(&voice, &[10.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 2);
        assert_eq!(speed_label(&voice, &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0]), 2);
        assert_eq!(speed_label(&voice, &[0.0, 0.0, 0.0, 0.0, 10.0, 0.0]), 2);
        assert_eq!(speed_label(&voice, &[0.0, 0.0, 0.0, 0.0, 0.0, 10.0]), 2);
    }

    #[test]
    fn explicit_speed_label_bypasses_the_fix() {
        let mut voice = speed_voice();
        voice
            .force_feature_label_dict
            .insert("speed".to_string(), 1);
        assert_eq!(speed_label(&voice, &[10.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 1);
    }

    #[test]
    fn voice_without_speed_feature_keeps_predicted_label() {
        let mut voice = voice();
        voice.feature_names = vec!["loudness".to_string()];
        voice.embedding_dims = vec![6];
        voice.blank_intersperse = false;
        assert_eq!(speed_label(&voice, &[0.0, 0.0, 0.0, 0.0, 0.0, 10.0]), 5);
    }

    #[test]
    fn shipped_layout_fixes_only_the_speed_column() {
        let voice = shipped_voice();
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        let mut logits = vec![0.0f32; 6 * 5];
        logits[4 * 5] = 10.0; // loudness: label 4
        logits[2 * 5 + 1] = 10.0; // mean_f0: label 2
        logits[7] = 10.0; // left_slope: label 1
        logits[3] = 10.0; // right_slope: label 0
        logits[4] = 10.0; // speed: label 0, fixed to 2
        let labels =
            make_labels(&sentence(), &tokens, &logits, &[1, 1, 6, 5], &voice, None).unwrap();
        assert_eq!(&labels[0..5], [4, 2, 1, 0, 2]);
        assert_eq!(&labels[5..10], [4, 2, 1, 0, 2]);
    }

    #[test]
    fn speed_fix_respects_embedding_dims() {
        let mut voice = speed_voice();
        voice.embedding_dims = vec![3];
        assert_eq!(speed_label(&voice, &[10.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 2);
        voice.embedding_dims = vec![2];
        assert_eq!(speed_label(&voice, &[10.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 1);
    }

    #[test]
    fn question_speed_label_bypasses_the_fix() {
        let plain = "аб?".to_string();
        let marked = "Аб?".to_string();
        let sentence = PreparedSentence {
            words: vec![PreparedWord {
                plain: TextRange::new(0, 4),
                marked: TextRange::new(0, 4),
                source: TextRange::new(0, 4),
            }],
            plain,
            marked,
        };
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        let rules = QuestionRules::parse(r#"{"before_question_mark": ["аб"]}"#, "rules").unwrap();
        let mut voice = speed_voice();
        voice.use_questions_rules = true;
        voice.question_label_dict.insert("speed".to_string(), 1);
        let logits = vec![10.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let labels = make_labels(
            &sentence,
            &tokens,
            &logits,
            &[1, 1, 6, 1],
            &voice,
            Some(&rules),
        )
        .unwrap();
        assert_eq!(labels[0], 1);
    }

    #[test]
    fn argmax_labels_are_duplicated_on_blanks() {
        let voice = voice();
        // One token "аб"; logits [1, 1, 3, 2]: label 2 wins the first
        // feature, label 1 the second.
        let logits = vec![
            0.0, 0.0, 0.0, 4.0, 5.0, 0.0, //
        ];
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        let labels =
            make_labels(&sentence(), &tokens, &logits, &[1, 1, 3, 2], &voice, None).unwrap();
        assert_eq!(labels.len(), 10);
        assert_eq!(&labels[0..2], &[3, 2]);
        assert_eq!(&labels[2..6], &[2, 1, 2, 1]);
        assert_eq!(&labels[6..10], &[2, 1, 2, 1]);
    }

    #[test]
    fn forced_and_question_labels_override() {
        let mut voice = voice();
        voice
            .force_feature_label_dict
            .insert("mean_f0".to_string(), 4);
        voice.question_label_dict.insert("loudness".to_string(), 2);
        voice.use_questions_rules = false;
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        let logits = vec![0.0, 0.0, 0.0, 4.0, 5.0, 0.0];
        let labels =
            make_labels(&sentence(), &tokens, &logits, &[1, 1, 3, 2], &voice, None).unwrap();
        assert_eq!(labels[2..4], [2, 4]);
    }

    #[test]
    fn bonus_letter_outside_words_is_rejected() {
        let mut sentence = sentence();
        sentence.words[0].marked.size = 2;
        let tokens = vec![WordPieceToken {
            id: 1,
            range: TextRange::new(0, 4),
            unknown: false,
        }];
        let logits = vec![0.0; 6];
        assert!(make_labels(&sentence, &tokens, &logits, &[1, 1, 3, 2], &voice(), None).is_err());
    }
}
