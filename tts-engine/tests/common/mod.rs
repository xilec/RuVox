//! A model-free engine shared by the harness tests.

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use tts_contract::{
    Charset, Digits, Parentheses, Reading, Route, SingleQuote, Stress, TextProfile, Units,
};
use tts_engine::{
    CancelToken, Error, SampleRate, StreamingEngine, Summary, SynthesisInput, TimedEngine,
    TimedWord, Voice,
};

/// A stub engine: it loads no bundle, lists no voice and emits nothing.
pub struct Stub;

impl StreamingEngine for Stub {
    fn load(_bundle: &Path) -> std::result::Result<Self, Error> {
        Ok(Self)
    }

    fn engine_id(&self) -> &'static str {
        "stub"
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::try_from(16_000).expect("the stub rate is non-zero")
    }

    fn voices(&self) -> &[Voice] {
        static VOICES: OnceLock<Vec<Voice>> = OnceLock::new();
        VOICES.get_or_init(|| {
            vec![Voice {
                id: "stub-voice".to_string(),
                language: "ru".to_string(),
            }]
        })
    }

    fn text_profile(&self) -> &'static TextProfile {
        &PROFILE
    }

    fn paragraph_pause(&self) -> Duration {
        // The stub emits no audio, so declaring a pause makes the G3 check fail
        // instead of being skipped.
        Duration::from_millis(50)
    }

    fn synthesize(
        &mut self,
        _input: &SynthesisInput<'_>,
        _voice: &str,
        _cancel: &CancelToken,
        _sink: &mut dyn FnMut(&[f32]),
    ) -> std::result::Result<Summary, Error> {
        Ok(Summary {
            sample_rate: self.sample_rate(),
            samples: 0,
        })
    }
}

impl TimedEngine for Stub {
    fn synthesize_timed(
        &mut self,
        _input: &SynthesisInput<'_>,
        _voice: &str,
        _cancel: &CancelToken,
        _sink: &mut dyn FnMut(&[f32]),
        _words: &mut Vec<TimedWord>,
        _progress: &mut dyn FnMut(u64, u64),
    ) -> std::result::Result<Summary, Error> {
        Ok(Summary {
            sample_rate: self.sample_rate(),
            samples: 0,
        })
    }
}

static PROFILE: TextProfile = TextProfile {
    languages: &["ru"],
    reads_latin_natively: false,
    route: Route {
        identifier: Reading::Narrate,
        code_block: Reading::Narrate,
    },
    digits: Digits::Expanded,
    units: Units::Expanded,
    stress: Stress::None,
    charset: Charset::Any,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Keep,
};
