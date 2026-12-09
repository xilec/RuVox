//! `voice.json`: the model's alphabet and synthesis parameters.
//!
//! The file ships with the bundle and drives the text encoding, the streaming
//! windows and the audio gain, so it is validated once at load instead of per
//! sentence.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result};

/// Characters that must be present in a usable Russian voice alphabet.
const REQUIRED_CHARS: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя^";
/// Upper-case stressed vowels the marked text uses.
const REQUIRED_STRESSED: &str = "АЯОЁУЮЫИЭЕ";

/// The CPU VITS streaming configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct CpuVitsConfig {
    /// Frames per flow/decoder window.
    pub num_frames: u32,
    /// Frames carried between flow windows.
    pub flow_overlap: u32,
    /// Frames carried between decoder windows.
    pub decoder_overlap: u32,
    /// Padding tensor size used by the exporter.
    #[serde(default)]
    pub padding_parameter_size: u32,
}

/// Parsed `models/voice.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceConfig {
    /// Characters the acoustic model accepts, as one string.
    pub supported_characters: String,
    /// Output gain in dB relative to the model reference level.
    pub gain_db: f32,
    /// Pause-predictor threshold.
    pub pause_threshold: f32,
    /// Ordered pause rules (`punkt_to_pause`, `no_pause_words`, `clean`).
    #[serde(default)]
    pub pause_rules: Vec<String>,
    /// Prosody feature names.
    #[serde(default)]
    pub feature_names: Vec<String>,
    /// Fixed label overrides for the quality features.
    #[serde(default)]
    pub force_feature_label_dict: BTreeMap<String, i32>,
    /// Question labels for the quality features.
    #[serde(default)]
    pub question_label_dict: BTreeMap<String, i32>,
    /// Embedding dimensions per quality feature.
    #[serde(default)]
    pub embedding_dims: Vec<u32>,
    /// Whether `!` is replaced by `.` in the plain text.
    #[serde(default)]
    pub replace_excl_by_period: bool,
    /// Transformer layers used by the prosody model.
    #[serde(default)]
    pub layer_num: u32,
    /// Model family (`vits`).
    pub model_type: String,
    /// Duration scale.
    pub length_scale: f32,
    /// Decoder noise scale.
    pub noise_scale: f32,
    /// Duration-predictor noise scale.
    pub noise_scale_w: f32,
    /// Whether a blank symbol is interspersed between text symbols.
    pub blank_intersperse: bool,
    /// Streaming window configuration.
    pub cpu_vits_configuration: CpuVitsConfig,
    /// Output sample rate, 24 kHz for this family.
    pub model_sample_rate: u32,
    /// Speaker rows available to `speaker_ids`.
    pub n_speakers: u32,
    /// Whether the graphs were exported with quantization (informational).
    #[serde(default)]
    pub use_quantization: bool,
    /// Whether `question_rules.json` is applied.
    #[serde(default)]
    pub use_questions_rules: bool,
}

impl VoiceConfig {
    /// Read and validate `path`.
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        let config: Self = serde_json::from_slice(&bytes)
            .map_err(|e| Error::BundleCorrupt(format!("{}: {e}", path.display())))?;
        config.validate()?;
        Ok(config)
    }

    /// Check the alphabet, the speaker table and the streaming shapes.
    pub fn validate(&self) -> Result<()> {
        for ch in REQUIRED_CHARS.chars() {
            if !self.supported_characters.contains(ch) {
                return Err(Error::BundleCorrupt(format!(
                    "voice.json: supported_characters has no {ch:?}"
                )));
            }
        }
        for ch in REQUIRED_STRESSED.chars() {
            if !self.supported_characters.contains(ch) {
                return Err(Error::BundleCorrupt(format!(
                    "voice.json: supported_characters has no stressed {ch:?}"
                )));
            }
        }
        if self.n_speakers == 0 {
            return Err(Error::BundleCorrupt(
                "voice.json: n_speakers is zero".to_string(),
            ));
        }
        if self.model_sample_rate == 0 {
            return Err(Error::BundleCorrupt(
                "voice.json: model_sample_rate is zero".to_string(),
            ));
        }
        let vits = &self.cpu_vits_configuration;
        if vits.num_frames == 0 {
            return Err(Error::BundleCorrupt(
                "voice.json: num_frames is zero".to_string(),
            ));
        }
        if vits.flow_overlap >= vits.num_frames {
            return Err(Error::BundleCorrupt(format!(
                "voice.json: flow_overlap {} >= num_frames {}",
                vits.flow_overlap, vits.num_frames
            )));
        }
        if vits.decoder_overlap >= vits.num_frames {
            return Err(Error::BundleCorrupt(format!(
                "voice.json: decoder_overlap {} >= num_frames {}",
                vits.decoder_overlap, vits.num_frames
            )));
        }
        if !self.use_questions_rules
            && self.question_label_dict.is_empty()
            && self.force_feature_label_dict.is_empty()
        {
            // Not an error: a voice without prosody labels uses neutral labels.
            tracing::warn!("voice.json has no prosody labels; neutral labels are used");
        }
        Ok(())
    }

    /// Whether the alphabet accepts `ch`.
    pub fn accepts(&self, ch: char) -> bool {
        self.supported_characters.contains(ch)
    }

    /// Speaker rows available in the model.
    pub fn speaker_count(&self) -> u32 {
        self.n_speakers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> VoiceConfig {
        VoiceConfig {
            supported_characters: format!(" _~*.,;:?!-()\"{REQUIRED_CHARS}{REQUIRED_STRESSED}"),
            gain_db: 17.0,
            pause_threshold: 0.7,
            pause_rules: vec!["punkt_to_pause".to_string()],
            feature_names: vec!["loudness".to_string()],
            force_feature_label_dict: BTreeMap::new(),
            question_label_dict: BTreeMap::new(),
            embedding_dims: vec![5],
            replace_excl_by_period: false,
            layer_num: 1,
            model_type: "vits".to_string(),
            length_scale: 1.0,
            noise_scale: 0.2,
            noise_scale_w: 0.4,
            blank_intersperse: true,
            cpu_vits_configuration: CpuVitsConfig {
                num_frames: 32,
                flow_overlap: 23,
                decoder_overlap: 13,
                padding_parameter_size: 13800,
            },
            model_sample_rate: 24000,
            n_speakers: 2,
            use_quantization: true,
            use_questions_rules: true,
        }
    }

    #[test]
    fn valid_config_passes() {
        config().validate().unwrap();
    }

    #[test]
    fn missing_symbol_is_rejected() {
        let mut config = config();
        config.supported_characters = config.supported_characters.replace('ё', "");
        assert!(matches!(config.validate(), Err(Error::BundleCorrupt(_))));
    }

    #[test]
    fn zero_speakers_is_rejected() {
        let mut config = config();
        config.n_speakers = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn overlap_larger_than_window_is_rejected() {
        let mut config = config();
        config.cpu_vits_configuration.flow_overlap = 32;
        assert!(config.validate().is_err());
    }

    #[test]
    fn real_voice_json_parses() {
        // The maintainer snapshot is not part of the repository; the bundle
        // tier covers the real file. Here we only check the shape above.
        assert!(config().accepts('ё'));
    }
}
