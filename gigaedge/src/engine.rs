//! The GigaEdge engine: a bundle, one acoustic model and the text frontend.
//!
//! The engine takes the text RuVox has already normalized: it folds case,
//! splits paragraphs into model-sized chunks, stresses them, prepares the input,
//! VITS graphs and assembles the mono 24 kHz samples with word timings.

use std::path::Path;

use crate::acoustic::{AcousticModel, AcousticParams};
use crate::bundle::Bundle;
use crate::error::{Error, Result};
use crate::format::format;
use crate::text::{SentenceParams, StressParams, Stresser, TextRange, split_paragraph_chunks};
use crate::voice::VoiceConfig;
use tts_engine::{SampleRate, TimedWord, Voice};

pub use crate::acoustic::WordFrames;

/// Engine parameters that do not come from the bundle.
#[derive(Debug, Clone, Default)]
pub struct EngineParams {
    pub acoustic: AcousticParams,
}

/// One word of the source text with its place in the audio.
#[derive(Debug, Clone, PartialEq)]
pub struct WordTiming {
    /// The written word, copied from the input text.
    pub text: String,
    /// The input byte range of the word.
    pub source: TextRange,
    /// Milliseconds from the start of the audio.
    pub start_ms: u32,
    /// Milliseconds from the start of the audio.
    pub end_ms: u32,
}

/// Synthesized audio and its word timings.
#[derive(Debug, Default)]
pub struct Synthesis {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
    pub words: Vec<WordTiming>,
}

impl Synthesis {
    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        self.samples.len() as u64 * 1000 / u64::from(self.sample_rate)
    }
}

/// The first formatted character the voice alphabet lacks, with its byte in
/// `formatted`.
///
/// A `+` immediately before a Russian vowel is a user stress mark the stress
/// stage consumes; any other `+` is dropped and stays unreadable here.
fn first_unreadable(
    formatted: &crate::format::FormattedText,
    alphabet: &str,
) -> Option<(char, usize)> {
    let text = formatted.text();
    for (byte, character) in text.char_indices() {
        if character.is_whitespace()
            || crate::text::marked::accepts_text(alphabet, character)
            || crate::text::letters::is_stress_mark(text, byte)
        {
            continue;
        }
        return Some((character, byte));
    }
    None
}

/// Map a formatted-text byte back to the caller's character and char index.
fn source_position(
    text: &str,
    formatted: &crate::format::FormattedText,
    byte: usize,
) -> Option<(char, usize)> {
    let source_byte = formatted.source_of(byte).min(text.len());
    let character = text[source_byte..].chars().next()?;
    Some((character, text[..source_byte].chars().count()))
}

/// A loaded bundle and the acoustic model over it.
pub struct Engine {
    pub(crate) bundle: Bundle,
    pub(crate) model: AcousticModel,
    pub(crate) stresser: Stresser,
    pub(crate) alphabet: String,
    pub(crate) sentence_params: SentenceParams,
    /// Output rate, validated against the manifest at load.
    pub(crate) contract_rate: SampleRate,
    /// Voices advertised through the shared engine contract.
    pub(crate) voices: Vec<Voice>,
}

impl Engine {
    /// The first character the marked-text stage would drop or reject, if any.
    ///
    /// The text stage folds case and rewrites typographic dashes, quotes and
    /// the ellipsis before the alphabet check, so the probe reads the same
    /// formatted text and maps the hit back to the caller's character index.
    /// Whitespace is skipped: separators are normalized to a space before
    /// encoding and paragraph breaks belong to the chunker.
    pub fn text_readability(&self, text: &str) -> tts_contract::TextReadability {
        let formatted = crate::format::format(text);
        let Some((_, byte)) = first_unreadable(&formatted, &self.alphabet) else {
            return tts_contract::TextReadability::Readable;
        };
        match source_position(text, &formatted, byte) {
            Some((character, char_index)) => tts_contract::TextReadability::Unreadable {
                character,
                char_index,
            },
            None => tts_contract::TextReadability::Unknown,
        }
    }

    /// Load a verified bundle from `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        Self::load_with(dir, &EngineParams::default())
    }

    pub fn load_with(dir: &Path, params: &EngineParams) -> Result<Self> {
        let bundle = Bundle::load(dir)?;
        let models = dir.join("models");
        let voice = VoiceConfig::load(&models.join("voice.json"))?;
        let stresser = Stresser::load(&dir.join("text").join("ru"), &StressParams::default())?;
        let alphabet = voice.supported_characters.clone();
        let sample_rate = bundle.manifest().sample_rate;
        if sample_rate == 0 {
            return Err(Error::BundleCorrupt(
                "the manifest sample rate is zero".to_string(),
            ));
        }
        if sample_rate != voice.model_sample_rate {
            return Err(Error::BundleCorrupt(format!(
                "manifest sample rate {sample_rate} does not match the model rate {}",
                voice.model_sample_rate
            )));
        }
        let contract_rate = SampleRate::try_from(sample_rate)
            .map_err(|_| Error::BundleCorrupt("the manifest sample rate is zero".to_string()))?;
        let voices = bundle
            .manifest()
            .voice_ids()
            .into_iter()
            .map(|id| Voice {
                id: id.to_string(),
                language: "ru".to_string(),
            })
            .collect();
        let mut model = AcousticModel::load(&models, voice, &params.acoustic)?;
        // Chunks are capped at 700 raw code points and 650 marked symbols;
        // zero noise makes the same paragraph produce the same audio.
        model.set_noise_scales(0.0, 0.0);
        Ok(Self {
            bundle,
            model,
            stresser,
            alphabet,
            sentence_params: SentenceParams::default(),
            contract_rate,
            voices,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.contract_rate.get()
    }

    pub fn voice_ids(&self) -> Vec<String> {
        self.bundle
            .manifest()
            .voice_ids()
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// Stress and prepare one paragraph chunk, then emit every decoded acoustic
    /// window through `sink` as soon as the model returns it. `cancel` is polled
    /// before the first window, before each window and after each sink call.
    /// This is the single streaming loop: the buffered inherent API collects the
    /// chunks and the shared contract forwards them to its host, so the two
    /// paths cannot drift.
    pub(crate) fn stream_phrase(
        &mut self,
        slice: &str,
        speaker: i64,
        cancel: &dyn Fn() -> bool,
        sink: &mut dyn FnMut(&[f32]),
    ) -> Result<StreamedPhrase> {
        // The formatter keeps line breaks for paragraph chunking; the acoustic
        // frontend sees them as spaces, and a one-byte replacement keeps every
        // word offset inside the slice.
        let cleaned;
        let slice = if slice.contains('\n') {
            cleaned = slice.replace('\n', " ");
            cleaned.as_str()
        } else {
            slice
        };
        // The duration model shortens the whole utterance when its text has
        // no sentence-final mark (a `;` or a chunk cut mid-sentence), so the
        // acoustic stage always sees a terminated sentence.
        let terminated;
        let slice = if ends_with_sentence_mark(slice) {
            slice
        } else {
            terminated = format!("{}.", slice.trim_end());
            terminated.as_str()
        };
        let items = self.stresser.stress(slice)?;
        let (prepared, dropped) = self.stresser.prepare(&items, &self.alphabet)?;
        if !dropped.is_empty() {
            tracing::warn!(
                dropped = ?dropped,
                "the voice alphabet does not contain these codepoints; a separator became a space"
            );
        }
        self.model.start(&prepared, speaker)?;
        let mut samples = 0usize;
        if !self.model.finished() {
            loop {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let chunk = self.model.next_chunk()?;
                if chunk.is_empty() {
                    break;
                }
                sink(&chunk);
                samples += chunk.len();
                if cancel() {
                    return Err(Error::Cancelled);
                }
            }
        }
        Ok(StreamedPhrase {
            samples,
            audio_frames: self.model.audio_frames(),
            word_frames: self.model.word_frames().to_vec(),
        })
    }
    /// Synthesize `text` in `voice`; `cancel` is polled between paragraph chunks
    /// and audio windows.
    pub fn synthesize(
        &mut self,
        text: &str,
        voice: &str,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Synthesis> {
        let mut samples = Vec::new();
        let run = self.synthesize_impl(
            text,
            voice,
            cancel,
            &mut |chunk| samples.extend_from_slice(chunk),
            &mut |_, _| {},
        )?;
        Ok(Synthesis {
            sample_rate: run.sample_rate.get(),
            samples,
            words: run.words,
        })
    }

    /// The one loop behind the inherent, streaming and timed paths.
    ///
    /// `sink` receives audio as soon as a model window is ready; `progress`
    /// receives `(done, total)` in paragraph chunks, with the total known before the
    /// first emit. Timings are kept as source byte ranges and milliseconds here
    /// and converted to the shared codepoint timeline by [`timed_words`].
    pub(crate) fn synthesize_impl(
        &mut self,
        text: &str,
        voice: &str,
        cancel: &dyn Fn() -> bool,
        sink: &mut dyn FnMut(&[f32]),
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<SynthesisRun> {
        // Validation order: voice, then text, then cancellation. Nothing may
        // reach the sink or progress before all three pass.
        let available = self.voice_ids();
        let speaker = self
            .bundle
            .manifest()
            .voice(voice)
            .map(|voice| i64::from(voice.speaker))
            .ok_or_else(|| Error::VoiceUnknown {
                voice: voice.to_string(),
                available: available.join(", "),
            })?;
        if text.trim().is_empty() {
            return Err(Error::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }
        let formatted = format(text);
        if formatted.text().trim().is_empty() {
            return Err(Error::InvalidText(
                "the text has no readable characters".to_string(),
            ));
        }
        let chunks = split_paragraph_chunks(formatted.text(), &self.sentence_params);
        if chunks.is_empty() {
            return Err(Error::InvalidText(
                "the text has no words to speak".to_string(),
            ));
        }
        if cancel() {
            return Err(Error::Cancelled);
        }

        let total = chunks.len() as u64;
        progress(0, total);
        let rate = u64::from(self.contract_rate.get());
        let mut pending: Vec<PendingWord> = Vec::new();
        let mut total_samples = 0usize;
        let mut model_samples = 0usize;
        let mut model_frames = 0usize;
        let mut pause_ms_before = 0u64;

        for (index, chunk) in chunks.iter().enumerate() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            if chunk.range.is_empty() || chunk.range.end() > formatted.len() {
                progress((index + 1) as u64, total);
                continue;
            }
            let slice = &formatted.text()[chunk.range.begin..chunk.range.end()];
            let base_frames = model_frames;
            let phrase = self.stream_phrase(slice, speaker, cancel, sink)?;
            model_samples += phrase.samples;
            model_frames += phrase.audio_frames;
            total_samples += phrase.samples;
            for word in phrase.word_frames {
                pending.push(PendingWord {
                    source: shift(chunk.range, word.source),
                    start: base_frames as f64 + word.start,
                    end: base_frames as f64 + word.end,
                    pause_ms: pause_ms_before,
                });
            }
            let last = index + 1 == chunks.len();
            if !last && chunk.pause_after_ms > 0 {
                let pause = u64::from(chunk.pause_after_ms) * rate / 1000;
                pause_ms_before += u64::from(chunk.pause_after_ms);
                if pause > 0 {
                    if cancel() {
                        return Err(Error::Cancelled);
                    }
                    let silence = vec![0.0f32; pause as usize];
                    sink(&silence);
                    total_samples += silence.len();
                    if cancel() {
                        return Err(Error::Cancelled);
                    }
                }
            }
            progress((index + 1) as u64, total);
        }

        let ms_per_frame = if model_frames > 0 {
            model_samples as f64 / model_frames as f64 * 1000.0
                / f64::from(self.contract_rate.get())
        } else {
            0.0
        };
        let mut words = Vec::with_capacity(pending.len());
        for word in pending {
            let source = formatted.source_range(word.source);
            // A user-dictionary `+` is a stress hint, not part of the word.
            let written = text[source.begin..source.end()].replace('+', "");
            words.push(WordTiming {
                text: written,
                source,
                start_ms: (word.start * ms_per_frame + word.pause_ms as f64)
                    .round()
                    .max(0.0) as u32,
                end_ms: (word.end * ms_per_frame + word.pause_ms as f64)
                    .round()
                    .max(0.0) as u32,
            });
        }
        if let Some(last) = words.last_mut() {
            // The model keeps a little trailing silence for the final mark;
            // the last spoken word still ends at the last sample of the audio.
            last.end_ms =
                (total_samples as u64 * 1000 / u64::from(self.contract_rate.get())) as u32;
        }
        Ok(SynthesisRun {
            sample_rate: self.contract_rate,
            samples: total_samples,
            words,
        })
    }
}

/// Accounting and timing data of one shared synthesis loop.
pub(crate) struct SynthesisRun {
    pub(crate) sample_rate: SampleRate,
    pub(crate) samples: usize,
    pub(crate) words: Vec<WordTiming>,
}

/// Converts the loop's byte ranges and millisecond timings into the shared
/// codepoint-coordinate words. The lookup table is built from the same input
/// text the model received; a non-boundary byte floors to its character.
pub(crate) fn timed_words(text: &str, words: Vec<WordTiming>) -> Vec<TimedWord> {
    let mut offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(text.len());
    let char_index = |byte: usize| {
        offsets
            .partition_point(|&start| start <= byte)
            .saturating_sub(1)
    };
    words
        .into_iter()
        .map(|word| TimedWord {
            start_char: char_index(word.source.begin),
            end_char: char_index(word.source.begin + word.source.size),
            word: word.text,
            start: f64::from(word.start_ms) / 1000.0,
            end: f64::from(word.end_ms) / 1000.0,
        })
        .collect()
}

/// What one paragraph chunk contributed to the audio: the samples emitted through
/// the sink, the model's frame count, and the word frames for timing.
pub(crate) struct StreamedPhrase {
    pub(crate) samples: usize,
    pub(crate) audio_frames: usize,
    word_frames: Vec<WordFrames>,
}

struct PendingWord {
    source: TextRange,
    start: f64,
    end: f64,
    pause_ms: u64,
}

fn shift(base: TextRange, range: TextRange) -> TextRange {
    TextRange::new(base.begin + range.begin, range.size)
}

/// Whether `text` ends with a sentence-final mark, ignoring a closing quote
/// or bracket. The duration model compresses an utterance whose text has no
/// terminal mark, so the acoustic stage must not receive one.
fn ends_with_sentence_mark(text: &str) -> bool {
    for ch in text.trim_end().chars().rev() {
        match ch {
            '"' | ')' | ']' | '}' | '»' | '”' => continue,
            '.' | '!' | '?' => return true,
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod sentence_mark_tests {
    use super::ends_with_sentence_mark;

    #[test]
    fn accepts_a_period() {
        assert!(ends_with_sentence_mark("привет."));
        assert!(ends_with_sentence_mark("привет!"));
        assert!(ends_with_sentence_mark("привет?"));
        assert!(ends_with_sentence_mark("привет. "));
    }

    #[test]
    fn accepts_a_mark_before_a_closing_quote() {
        assert!(ends_with_sentence_mark("привет."));
        assert!(ends_with_sentence_mark("он сказал \"привет.\""));
    }

    #[test]
    fn rejects_a_chunk_without_a_terminal_mark() {
        assert!(!ends_with_sentence_mark("привет"));
        assert!(!ends_with_sentence_mark("привет;"));
        assert!(!ends_with_sentence_mark("привет:"));
        assert!(!ends_with_sentence_mark(""));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The voice alphabet holds lower-case Cyrillic, so the probe must read
    /// the text the stage actually sees, not the caller's original casing and
    /// typographic marks.
    #[test]
    fn probe_ignores_the_folding_the_text_stage_does() {
        let alphabet = "пишетда- \" .";
        let formatted = format("Пишите — «да»…");
        assert_eq!(first_unreadable(&formatted, alphabet), None);
    }

    /// Every Russian vowel, in any case and anywhere in a word, can carry a
    /// user stress mark: the stress stage consumes the `+` before the vowel.
    #[test]
    fn probe_accepts_a_user_stress_mark_before_every_vowel() {
        let alphabet = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя -.\"";
        for vowel in "аеёиоуыэюя".chars() {
            let upper = vowel.to_uppercase().to_string();
            for text in [
                format!("м+{vowel}м"),
                format!("+{vowel}м"),
                format!("М+{upper}М"),
            ] {
                let formatted = format(&text);
                assert_eq!(first_unreadable(&formatted, alphabet), None, "{text:?}");
            }
        }
        let formatted = format("«З+АМОК» — К+ОТ");
        assert_eq!(first_unreadable(&formatted, alphabet), None);
    }

    /// A `+` not immediately before a Russian vowel is dropped by the stage,
    /// so the probe must report the first one and map it back to source.
    #[test]
    fn probe_reports_every_plus_that_is_not_a_stress_mark() {
        let alphabet = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя -.\"";
        let cases = [
            ("+", '+', 0),
            ("а + б", '+', 2),
            ("м+к", '+', 1),
            ("м+й", '+', 1),
            ("м+ь", '+', 1),
            ("молок+", '+', 5),
            ("кот+.", '+', 3),
            ("кот+1", '+', 3),
            ("кот+a", '+', 3),
            ("з++амок", '+', 1),
            ("м+к+о", '+', 1),
            ("з+амок +", '+', 7),
            ("к+от+", '+', 4),
            ("«з+»", '+', 2),
            ("з+амок — 1", '1', 9),
        ];
        for (text, expected_character, expected_index) in cases {
            let formatted = format(text);
            let (character, byte) = first_unreadable(&formatted, alphabet)
                .unwrap_or_else(|| panic!("{text:?} must report {expected_character:?}"));
            assert_eq!(character, expected_character, "{text:?}");
            assert_eq!(
                source_position(text, &formatted, byte),
                Some((expected_character, expected_index)),
                "{text:?}"
            );
        }
    }

    /// A valid stress mark only excuses the `+`: a vowel the voice alphabet
    /// lacks is still the reported character.
    #[test]
    fn probe_still_reports_a_stressed_vowel_the_alphabet_lacks() {
        let text = "м+ём";
        let formatted = format(text);
        let (character, byte) = first_unreadable(&formatted, "м -.").expect("ё is missing");
        assert_eq!(character, 'ё');
        assert_eq!(source_position(text, &formatted, byte), Some(('ё', 2)));
    }

    /// A character the alphabet lacks is reported once, at its own source
    /// position — indentation and multi-byte Cyrillic before it count as one
    /// character each.
    #[test]
    fn probe_reports_the_source_position_of_the_first_unreadable_character() {
        let text = "ёж | мир";
        let formatted = format(text);
        let (character, byte) = first_unreadable(&formatted, "ёж -мир").expect("pipe is missing");
        assert_eq!(character, '|');
        assert_eq!(source_position(text, &formatted, byte), Some(('|', 3)));
    }

    /// The voice alphabet may name a character the acoustic contract never
    /// keeps: `^` (the stage's own pauses) and separators outside
    /// `CONTRACT_SYMBOLS`, which the stage drops or reads as a space.
    #[test]
    fn probe_reports_a_character_the_stage_never_keeps() {
        let text = "раз^два";
        let formatted = format(text);
        let (_, byte) = first_unreadable(&formatted, "раз^два").expect("pause is not kept");
        assert_eq!(source_position(text, &formatted, byte), Some(('^', 3)));

        let text = "кот_пёс";
        let formatted = format(text);
        let (_, byte) = first_unreadable(&formatted, "котпёс_").expect("underscore is not kept");
        assert_eq!(source_position(text, &formatted, byte), Some(('_', 3)));
    }

    #[test]
    fn byte_ranges_become_codepoint_ranges() {
        let text = "ёж мир";
        let words = vec![
            WordTiming {
                text: "ёж".to_string(),
                source: TextRange::new(0, 4),
                start_ms: 0,
                end_ms: 400,
            },
            WordTiming {
                text: "мир".to_string(),
                source: TextRange::new(5, 6),
                start_ms: 400,
                end_ms: 900,
            },
        ];
        let mapped = timed_words(text, words);
        assert_eq!(mapped[0].start_char, 0);
        assert_eq!(mapped[0].end_char, 2);
        assert_eq!(mapped[1].start_char, 3);
        assert_eq!(mapped[1].end_char, 6);
        assert!((mapped[1].end - 0.9).abs() < f64::EPSILON);
    }

    #[test]
    fn stress_hints_are_already_stripped_from_word_text() {
        let words = vec![WordTiming {
            text: "замок".to_string(),
            source: TextRange::new(0, 12),
            start_ms: 0,
            end_ms: 500,
        }];
        let mapped = timed_words("з+амок", words);
        assert_eq!(mapped[0].word, "замок");
        assert_eq!((mapped[0].start_char, mapped[0].end_char), (0, 6));
    }
    #[test]
    fn a_mid_character_byte_floors_to_its_codepoint() {
        let words = timed_words(
            "ёж",
            vec![WordTiming {
                text: "ёж".to_string(),
                source: TextRange::new(1, 3),
                start_ms: 0,
                end_ms: 100,
            }],
        );
        assert_eq!((words[0].start_char, words[0].end_char), (0, 2));
    }
}
