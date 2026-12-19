//! The streaming VITS pipeline: BERT, `text_qf0`, prosody labels, `full_text`,
//! the length regulator, then a flow and a decoder step per audio chunk with
//! the states of both passed from step to step.
//!
//! Ported from `acoustic_model.cpp`; the C++ keeps the state in the model's
//! input tensors, the Rust port keeps it in `Vec<f32>` and feeds it back as
//! `prev_outputs`.

use std::path::Path;

use ort::session::Session;
use ort::value::{Tensor, ValueType};

use crate::acoustic::bert::{Bert, BertEmbeddings};
use crate::acoustic::encode::{Alphabet, Symbols, encode, is_letter};
use crate::acoustic::prosody::make_labels;
use crate::acoustic::question_rules::QuestionRules;
use crate::error::{Error, Result};
use crate::text::{PreparedSentence, TextRange};
use crate::voice::VoiceConfig;

/// A sentence of the backend is at most 400 code points; pauses may double it.
pub const MAX_SYMBOLS: usize = 800;
/// The plain text is bounded by the bytes of as many code points.
pub const MAX_PLAIN_BYTES: usize = 4 * MAX_SYMBOLS;

/// `text_emb`, its length, the `qf0_logits` values and their shape.
type TextQf0Output = (Vec<f32>, usize, Vec<f32>, Vec<usize>);
/// `m_p`, `logs_p`, `w_ceil` and the spectral frame count.
type FullTextOutput = (Vec<f32>, Vec<f32>, Vec<f32>, i64);
/// Durations above this are a broken model, not speech.
pub const MAX_FRAMES_PER_SYMBOL: i64 = 100;
/// Frames times positions bound the memory of a sentence start.
pub const MAX_FRAMES_BY_POSITIONS: i64 = 1 << 23;
/// A chunk averaging below this many frames per position had its duration
/// prediction collapse. Normal speech averages about 2.5 frames per position
/// (blanks included) on this model; a collapsed chunk returns about 1.
const COLLAPSED_FRAMES_PER_POSITION: f64 = 2.0;
/// Shorter chunks have too few positions for the average to mean anything.
const COLLAPSE_CHECK_MIN_SYMBOLS: usize = 16;
/// Scales of `bert_emb` fed to `full_text` when the duration prediction
/// collapsed. `full_text` consumes BERT only through the GRU that builds a
/// global conditioning vector; scaling its input keeps the final state out of
/// the saturated region without touching the per-position BERT content that
/// `text_qf0` already baked into `text_emb`.
const BERT_FALLBACK_SCALES: &[f32] = &[0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0];

/// Mean frames per position of the model's durations.
fn average_frames(w_ceil: &[f32]) -> f64 {
    if w_ceil.is_empty() {
        return 0.0;
    }
    w_ceil.iter().map(|value| f64::from(*value)).sum::<f64>() / w_ceil.len() as f64
}

/// Whether the duration predictor collapsed to its one-frame floor. A normal
/// multi-symbol chunk averages around 2.5 frames per position; `full_text`
/// returns about 1 when the saturated BERT global conditioning vector drives
/// the duration flow to a constant.
fn durations_collapsed(w_ceil: &[f32], symbols: usize) -> bool {
    symbols >= COLLAPSE_CHECK_MIN_SYMBOLS && average_frames(w_ceil) < COLLAPSED_FRAMES_PER_POSITION
}

/// Retry a collapsed `full_text` output with scaled BERT conditioning.
/// Returns the chosen output and the recovery scale, or `None` when the first
/// output did not need a retry.
fn recover_full_text<F>(
    initial: FullTextOutput,
    symbols: usize,
    mut run: F,
) -> Result<(FullTextOutput, Option<f32>)>
where
    F: FnMut(f32) -> Result<FullTextOutput>,
{
    if !durations_collapsed(&initial.2, symbols) {
        return Ok((initial, None));
    }
    let mut best = initial;
    let mut best_scale = 1.0;
    let mut best_average = average_frames(&best.2);
    for &scale in BERT_FALLBACK_SCALES {
        let candidate = run(scale)?;
        if !durations_collapsed(&candidate.2, symbols) {
            return Ok((candidate, Some(scale)));
        }
        let average = average_frames(&candidate.2);
        if average > best_average {
            best = candidate;
            best_scale = scale;
            best_average = average;
        }
    }
    Ok((best, Some(best_scale)))
}

/// The reference level of the voice `gain_db`: output is scaled by `gain_db - 20` dB.
pub const REFERENCE_LEVEL_DB: f32 = 20.0;

/// Engine parameters that do not come from `voice.json`.
#[derive(Debug, Clone)]
pub struct AcousticParams {
    /// Intra-op threads of every session.
    pub threads: usize,
}

impl Default for AcousticParams {
    fn default() -> Self {
        let available = std::thread::available_parallelism().map_or(4, |n| n.get());
        Self {
            threads: (available / 4).clamp(1, 4),
        }
    }
}

/// Open one graph.
pub fn open_session(path: &Path, threads: usize) -> Result<Session> {
    Session::builder()
        .map_err(|e| Error::Synthesis(format!("session builder: {e}")))?
        .with_intra_threads(threads)
        .map_err(|e| Error::Synthesis(format!("with_intra_threads({threads}): {e}")))?
        .commit_from_file(path)
        .map_err(|e| Error::BundleCorrupt(format!("cannot open {}: {e}", path.display())))
}

/// The acoustic model of one voice; one phrase at a time.
pub struct AcousticModel {
    voice: VoiceConfig,
    alphabet: Alphabet,
    question_rules: Option<QuestionRules>,
    bert: Bert,
    text_qf0: Session,
    full_text: Session,
    length_regulator: Session,
    flow: Session,
    decoder: Session,
    pauses: Option<Session>,
    decoder_takes_window: bool,
    letter_length_scale: f32,
    other_length_scale: f32,
    noise_scale: f32,
    noise_scale_w: f32,
    gain: f32,
    flow_state: Vec<f32>,
    flow_state_shape: Vec<i64>,
    decoder_state: Vec<f32>,
    decoder_state_shape: Vec<i64>,
    z_p: Vec<f32>,
    y_mask: Vec<i64>,
    channels: usize,
    frames: usize,
    decoder_frames: Vec<f32>,
    decoder_frames_count: usize,
    step: usize,
    audio_frames_left: usize,
    audio_frames: usize,
    speaker: i64,
    word_frames: Vec<WordFrames>,
}

/// The frames a word of a sentence occupies, from the durations of `full_text`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordFrames {
    /// The range in the stress-stage sentence text.
    pub source: TextRange,
    pub start: f64,
    pub end: f64,
}

impl AcousticModel {
    /// Open the graphs and read the voice configuration.
    pub fn load(models: &Path, voice: VoiceConfig, params: &AcousticParams) -> Result<Self> {
        let alphabet = Alphabet::from_voice(&voice)?;
        let question_rules = if voice.use_questions_rules {
            let path = models.join("question_rules.json");
            let text = std::fs::read_to_string(&path).map_err(|e| {
                Error::BundleCorrupt(format!("cannot read {}: {e}", path.display()))
            })?;
            Some(QuestionRules::parse(&text, &path.display().to_string())?)
        } else {
            None
        };
        let bert = Bert::open(
            &models.join("bert.onnx"),
            &models.join("bert_vocab.txt"),
            params.threads,
        )?;
        let text_qf0 = open_session(&models.join("text_qf0.onnx"), params.threads)?;
        let full_text = open_session(&models.join("full_text.onnx"), params.threads)?;
        let length_regulator = open_session(&models.join("length_regulator.onnx"), params.threads)?;
        let flow = open_session(&models.join("flow.onnx"), params.threads)?;
        let decoder = open_session(&models.join("decoder.onnx"), params.threads)?;
        let pause_path = models.join("pause_predictor.onnx");
        let pauses = if pause_path.is_file() {
            Some(open_session(&pause_path, params.threads)?)
        } else {
            None
        };
        let decoder_takes_window = decoder
            .inputs()
            .iter()
            .any(|input| input.name() == "num_frames");
        let flow_state_shape = declared_input_shape(&flow, "prev_outputs")?;
        let decoder_state_shape = declared_input_shape(&decoder, "prev_outputs")?;
        let flow_state = vec![0.0; element_count(&flow_state_shape)?];
        let decoder_state = vec![0.0; element_count(&decoder_state_shape)?];
        let gain = 10f32.powf((voice.gain_db - REFERENCE_LEVEL_DB) / 20.0);
        if !gain.is_finite() {
            return Err(Error::BundleCorrupt(
                "voice.json: gain_db is not finite".to_string(),
            ));
        }
        let mut model = Self {
            letter_length_scale: voice.length_scale,
            other_length_scale: 1.0,
            noise_scale: voice.noise_scale,
            noise_scale_w: voice.noise_scale_w,
            gain,
            voice,
            alphabet,
            question_rules,
            bert,
            text_qf0,
            full_text,
            length_regulator,
            flow,
            decoder,
            pauses,
            decoder_takes_window,
            flow_state,
            flow_state_shape,
            decoder_state,
            decoder_state_shape,
            z_p: Vec::new(),
            y_mask: Vec::new(),
            channels: 0,
            frames: 0,
            decoder_frames: Vec::new(),
            decoder_frames_count: 0,
            step: 0,
            audio_frames_left: 0,
            audio_frames: 0,
            speaker: 0,
            word_frames: Vec::new(),
        };
        model.reset();
        Ok(model)
    }

    pub fn sample_rate(&self) -> u32 {
        self.voice.model_sample_rate
    }

    /// Override the VITS noise scales. The engine uses zero to make the same
    /// paragraph produce the same audio; the setter stays available to the
    /// benchmark harnesses.
    pub fn set_noise_scales(&mut self, noise_scale: f32, noise_scale_w: f32) {
        self.noise_scale = noise_scale;
        self.noise_scale_w = noise_scale_w;
    }

    /// Prepare one phrase; `next_chunk` then streams it.
    pub fn start(&mut self, sentence: &PreparedSentence, speaker: i64) -> Result<()> {
        self.reset();
        let result = self.start_inner(sentence, speaker);
        if result.is_err() {
            self.reset();
        }
        result
    }

    fn start_inner(&mut self, sentence: &PreparedSentence, speaker: i64) -> Result<()> {
        if speaker < 0 {
            return Err(Error::Synthesis(format!("a negative speaker id {speaker}")));
        }
        if sentence.plain.len() > MAX_PLAIN_BYTES {
            return Err(Error::InvalidText(format!(
                "a plain text of more than {MAX_PLAIN_BYTES} bytes"
            )));
        }
        self.speaker = speaker;
        let mut symbols = encode(&sentence.marked, &self.voice, &self.alphabet, MAX_SYMBOLS)?;
        if !symbols.letters {
            return Ok(());
        }
        let bert = self.bert.embed(&sentence.plain)?;
        if bert.tokens.is_empty() {
            return Err(Error::InvalidText(
                "the plain text of a sentence has no tokens".to_string(),
            ));
        }
        let paused = self.add_pauses(sentence, &bert)?;
        if paused.marked.len() != sentence.marked.len() {
            symbols = encode(&paused.marked, &self.voice, &self.alphabet, MAX_SYMBOLS)?;
        }

        let (text_emb, text_len, logits, logits_shape) =
            self.run_text_qf0(&symbols, &bert, speaker)?;
        let labels = make_labels(
            &paused,
            &bert.tokens,
            &logits,
            &logits_shape,
            &self.voice,
            self.question_rules.as_ref(),
        )?;
        let initial =
            self.run_full_text(&symbols, &bert, &labels, &text_emb, text_len, speaker, 1.0)?;
        let (full, recovery) = recover_full_text(initial, symbols.count, |scale| {
            self.run_full_text(
                &symbols, &bert, &labels, &text_emb, text_len, speaker, scale,
            )
        })?;
        if let Some(scale) = recovery {
            tracing::warn!(
                scale,
                recovered = !durations_collapsed(&full.2, symbols.count),
                "the duration prediction collapsed; retried with scaled BERT conditioning"
            );
        }
        let (m_p, logs_p, w_ceil, y_lengths) = full;
        let (audio_frames, spec_frames) = self.check_durations(&symbols, &w_ceil, y_lengths)?;
        self.word_frames = compute_word_frames(&paused, &w_ceil, self.voice.blank_intersperse);
        if audio_frames == 0 {
            return Ok(());
        }
        let (channels, z_p, y_mask) =
            self.run_length_regulator(&m_p, &logs_p, &w_ceil, text_len, spec_frames)?;

        let num_frames = self.voice.cpu_vits_configuration.num_frames as usize;
        self.channels = channels;
        self.z_p = z_p;
        self.y_mask = y_mask;
        self.frames = spec_frames;
        self.audio_frames_left = audio_frames;
        self.audio_frames = audio_frames;
        self.decoder_frames = vec![0.0; channels * num_frames];
        self.decoder_frames_count = 0;
        self.step = 0;
        fill_state(&self.flow_state_shape.clone(), &mut self.flow_state);
        fill_state(&self.decoder_state_shape.clone(), &mut self.decoder_state);
        Ok(())
    }

    /// The next chunk of mono samples, scaled and clamped; empty when finished.
    pub fn next_chunk(&mut self) -> Result<Vec<f32>> {
        if self.finished() {
            return Ok(Vec::new());
        }
        match self.step() {
            Ok(chunk) => Ok(chunk),
            Err(error) => {
                self.reset();
                Err(error)
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.audio_frames_left == 0
    }

    /// Word frames of the phrase that has just started.
    pub fn word_frames(&self) -> &[WordFrames] {
        &self.word_frames
    }

    /// Frames of audio the phrase has, from the durations of `full_text`.
    pub fn audio_frames(&self) -> usize {
        self.audio_frames
    }

    pub fn reset(&mut self) {
        self.frames = 0;
        self.step = 0;
        self.audio_frames_left = 0;
        self.audio_frames = 0;
        self.decoder_frames_count = 0;
        self.flow_state.fill(0.0);
        self.decoder_state.fill(0.0);
    }

    fn add_pauses(
        &mut self,
        sentence: &PreparedSentence,
        bert: &BertEmbeddings,
    ) -> Result<PreparedSentence> {
        let Some(pauses) = self.pauses.as_mut() else {
            return Ok(sentence.clone());
        };
        if sentence.words.len() < 2 {
            return Ok(sentence.clone());
        }
        sentence
            .check()
            .map_err(|message| Error::InvalidText(format!("prepared sentence: {message}")))?;
        let tokens = &bert.tokens;
        let length = tokens.len();
        let inputs = ort::inputs![
            "bert_embeddings" => tensor_f32(vec![1, length, bert.size], bert.values.clone())?,
        ];
        let outputs = pauses
            .run(inputs)
            .map_err(|e| Error::Synthesis(format!("pause_predictor.onnx: {e}")))?;
        let (shape, scores) = take_f32(&outputs, "pause_scores")?;
        if shape != [1, length, 2] {
            return Err(Error::Synthesis(format!(
                "pause_predictor gives scores of shape {shape:?}, expected [1, {length}, 2]"
            )));
        }

        let mut result = PreparedSentence {
            plain: sentence.plain.clone(),
            marked: String::new(),
            words: sentence.words.clone(),
        };
        let marked = &sentence.marked;
        let mut copied = 0usize;
        let mut token = 0usize;
        for index in 0..sentence.words.len() {
            let word = sentence.words[index].clone();
            result.words[index].marked.begin += result.marked.len() - copied;
            let plain_end = word.plain.end();
            let mut last = None;
            while token < tokens.len() && tokens[token].range.begin < plain_end {
                if tokens[token].range.begin >= word.plain.begin {
                    last = Some(token);
                }
                token += 1;
            }
            let Some(last) = last else {
                continue;
            };
            let probability =
                1.0 / (1.0 + (f64::from(scores[2 * last]) - f64::from(scores[2 * last + 1])).exp());
            if probability <= f64::from(self.voice.pause_threshold) || probability.is_nan() {
                continue;
            }
            let end = word.marked.end();
            let mut next = end;
            while next < marked.len() && marked.as_bytes()[next] == b' ' {
                next += 1;
            }
            if next >= marked.len() {
                continue;
            }
            let Some(ch) = marked[next..].chars().next() else {
                continue;
            };
            if !is_letter(ch) {
                continue;
            }
            result.marked.push_str(&marked[copied..end]);
            result.marked.push('^');
            copied = end;
        }
        result.marked.push_str(&marked[copied..]);
        Ok(result)
    }

    fn run_text_qf0(
        &mut self,
        symbols: &Symbols,
        bert: &BertEmbeddings,
        speaker: i64,
    ) -> Result<TextQf0Output> {
        let length = symbols.ids.len();
        let tokens = bert.tokens.len();
        let inputs = ort::inputs![
            "text_ids" => tensor_i64(vec![1, length], symbols.ids.clone())?,
            "text_mask" => tensor_i64(vec![1, length], vec![1; length])?,
            "bert_emb" => tensor_f32(vec![1, tokens, bert.size], bert.values.clone())?,
            "bert_mask" => tensor_i64(vec![1, tokens], vec![1; tokens])?,
            "speaker_ids" => tensor_i64(vec![1], vec![speaker])?,
        ];
        let outputs = self
            .text_qf0
            .run(inputs)
            .map_err(|e| Error::Synthesis(format!("text_qf0.onnx: {e}")))?;
        let (text_shape, text_emb) = take_f32(&outputs, "text_emb")?;
        let (logits_shape, logits) = take_f32(&outputs, "qf0_logits")?;
        if text_shape.len() != 3 || text_shape[0] != 1 || text_shape[1] != length {
            return Err(Error::Synthesis(format!(
                "text_qf0 gives text_emb of shape {text_shape:?}, expected [1, {length}, channels]"
            )));
        }
        Ok((text_emb, text_shape[1], logits, logits_shape))
    }

    #[allow(clippy::too_many_arguments)]
    fn run_full_text(
        &mut self,
        symbols: &Symbols,
        bert: &BertEmbeddings,
        labels: &[i64],
        text_emb: &[f32],
        length: usize,
        speaker: i64,
        bert_scale: f32,
    ) -> Result<FullTextOutput> {
        if length == 0 {
            return Err(Error::InvalidText("an empty sentence".to_string()));
        }
        let tokens = bert.tokens.len();
        let channels = text_emb.len() / length;
        let features = labels.len() / length;
        let mut length_scale = Vec::with_capacity(length);
        for id in &symbols.ids {
            let letter = self.alphabet.symbol(*id as usize).is_some_and(is_letter);
            length_scale.push(if letter {
                self.letter_length_scale
            } else {
                self.other_length_scale
            });
        }
        let inputs = ort::inputs![
            "text_emb" => tensor_f32(vec![1, length, channels], text_emb.to_vec())?,
            "text_mask" => tensor_i64(vec![1, length], vec![1; length])?,
            "q_labels" => tensor_i64(vec![1, length, features], labels.to_vec())?,
            "bert_emb" => tensor_f32(
                vec![1, tokens, bert.size],
                bert.values.iter().map(|value| value * bert_scale).collect(),
            )?,
            "bert_mask" => tensor_i64(vec![1, tokens], vec![1; tokens])?,
            "speaker_ids" => tensor_i64(vec![1], vec![speaker])?,
            "length_scale" => tensor_f32(vec![1, length], length_scale)?,
            "noise_scale_w" => tensor_f32(vec![1], vec![self.noise_scale_w])?,
        ];
        let outputs = self
            .full_text
            .run(inputs)
            .map_err(|e| Error::Synthesis(format!("full_text.onnx: {e}")))?;
        let (m_p_shape, m_p) = take_f32(&outputs, "m_p")?;
        let (_, logs_p) = take_f32(&outputs, "logs_p")?;
        let (w_ceil_shape, w_ceil) = take_f32(&outputs, "w_ceil")?;
        let (_, y_lengths) = take_i64(&outputs, "y_lengths")?;
        if m_p_shape != [1, channels, length] {
            return Err(Error::Synthesis(format!(
                "full_text gives m_p of shape {m_p_shape:?}, expected [1, {channels}, {length}]"
            )));
        }
        if w_ceil_shape != [1, 1, length] {
            return Err(Error::Synthesis(format!(
                "full_text gives w_ceil of shape {w_ceil_shape:?}, expected [1, 1, {length}]"
            )));
        }
        let y_lengths = y_lengths
            .first()
            .copied()
            .ok_or_else(|| Error::Synthesis("full_text gives no y_lengths".to_string()))?;
        Ok((m_p, logs_p, w_ceil, y_lengths))
    }

    fn check_durations(
        &self,
        symbols: &Symbols,
        w_ceil: &[f32],
        spec_frames: i64,
    ) -> Result<(usize, usize)> {
        let max_frames = MAX_FRAMES_PER_SYMBOL as f64 * symbols.count as f64;
        let mut total = 0.0f64;
        for duration in w_ceil {
            if !duration.is_finite() || *duration < 0.0 {
                return Err(Error::Synthesis(
                    "full_text gives a duration that is not a finite number >= 0".to_string(),
                ));
            }
            total += f64::from(*duration);
        }
        if spec_frames < 0 {
            return Err(Error::Synthesis(
                "full_text gives a negative number of frames".to_string(),
            ));
        }
        if total > max_frames || spec_frames as f64 > max_frames {
            return Err(Error::Synthesis(format!(
                "full_text gives more than {MAX_FRAMES_PER_SYMBOL} frames per symbol"
            )));
        }
        let positions = symbols.ids.len() as i64;
        if positions == 0 {
            return Err(Error::InvalidText("an empty sentence".to_string()));
        }
        if spec_frames > MAX_FRAMES_BY_POSITIONS / positions {
            return Err(Error::Synthesis(format!(
                "{spec_frames} frames by {positions} positions are more than {MAX_FRAMES_BY_POSITIONS}: \
                 too long a sentence for its speed"
            )));
        }
        let audio_frames = total.round() as i64;
        Ok((audio_frames.min(spec_frames) as usize, spec_frames as usize))
    }

    fn run_length_regulator(
        &mut self,
        m_p: &[f32],
        logs_p: &[f32],
        w_ceil: &[f32],
        length: usize,
        spec_frames: usize,
    ) -> Result<(usize, Vec<f32>, Vec<i64>)> {
        let channels = m_p.len() / length;
        if channels == 0 {
            return Err(Error::Synthesis("full_text gives no channels".to_string()));
        }
        let mut attn_mask = vec![0i64; spec_frames * length];
        attn_mask.fill(1);
        let inputs = ort::inputs![
            "m_p" => tensor_f32(vec![1, channels, length], m_p.to_vec())?,
            "logs_p" => tensor_f32(vec![1, channels, length], logs_p.to_vec())?,
            "w_ceil" => tensor_f32(vec![1, 1, length], w_ceil.to_vec())?,
            "attn_mask" => tensor_i64(vec![1, 1, spec_frames, length], attn_mask)?,
            "noise_scale" => tensor_f32(vec![1], vec![self.noise_scale])?,
        ];
        let outputs = self
            .length_regulator
            .run(inputs)
            .map_err(|e| Error::Synthesis(format!("length_regulator.onnx: {e}")))?;
        let (shape, z_p) = take_f32(&outputs, "z_p")?;
        let (_, y_mask) = take_i64(&outputs, "y_mask")?;
        if shape != [1, channels, spec_frames] {
            return Err(Error::Synthesis(format!(
                "length_regulator gives z_p of shape {shape:?}, expected [1, {channels}, {spec_frames}]"
            )));
        }
        if y_mask.len() != spec_frames {
            return Err(Error::Synthesis(format!(
                "length_regulator gives a mask of {} elements, expected {spec_frames}",
                y_mask.len()
            )));
        }
        Ok((channels, z_p, y_mask))
    }

    fn step(&mut self) -> Result<Vec<f32>> {
        let config = &self.voice.cpu_vits_configuration;
        let num_frames = config.num_frames as usize;
        let flow_overlap = config.flow_overlap as usize;
        let decoder_overlap = config.decoder_overlap as usize;
        if decoder_overlap >= num_frames || flow_overlap >= num_frames {
            return Err(Error::Synthesis(
                "the streaming windows do not fit num_frames".to_string(),
            ));
        }
        let decoder_step = num_frames - decoder_overlap;
        let window = flow_window(
            self.step,
            self.frames,
            num_frames,
            flow_overlap,
            decoder_overlap,
        );
        let StreamWindow {
            take,
            begin,
            window,
            valid,
        } = window;
        if begin < self.frames {
            let mut x = vec![0.0f32; self.channels * window];
            for channel in 0..self.channels {
                let from = channel * self.frames + begin;
                let to = channel * window;
                x[to..to + valid].copy_from_slice(&self.z_p[from..from + valid]);
            }
            let mut mask = vec![0i64; window];
            mask[..valid].copy_from_slice(&self.y_mask[begin..begin + valid]);
            let state_shape = shape_usize(&self.flow_state_shape)?;
            let inputs = ort::inputs![
                "x" => tensor_f32(vec![1, self.channels, window], x)?,
                "x_mask" => tensor_i64(vec![1, 1, window], mask)?,
                "prev_outputs" => tensor_f32(state_shape, self.flow_state.clone())?,
                "num_frames" => tensor_i64(vec![1], vec![window as i64])?,
                "overlap" => tensor_i64(vec![1], vec![flow_overlap as i64])?,
                "speaker_ids" => tensor_i64(vec![1], vec![self.speaker])?,
            ];
            let outputs = self
                .flow
                .run(inputs)
                .map_err(|e| Error::Synthesis(format!("flow.onnx: {e}")))?;
            let (out_shape, out) = take_f32(&outputs, "out")?;
            let (_, latents) = take_f32(&outputs, "latents")?;
            if out_shape != [1, self.channels, window] {
                return Err(Error::Synthesis(format!(
                    "flow gives out of shape {out_shape:?}, expected [1, {}, {window}]",
                    self.channels
                )));
            }
            if latents.len() != self.flow_state.len() {
                return Err(Error::Synthesis(
                    "flow changes the shape of its state".to_string(),
                ));
            }
            self.flow_state.copy_from_slice(&latents);
            if self.decoder_frames_count + take > num_frames {
                return Err(Error::Synthesis(
                    "the flow window does not fit the decoder frames".to_string(),
                ));
            }
            for channel in 0..self.channels {
                let target = channel * num_frames + self.decoder_frames_count;
                for frame in 0..take {
                    self.decoder_frames[target + frame] = out[channel * window + frame];
                }
            }
            self.decoder_frames_count += take;
        }

        let state_shape = shape_usize(&self.decoder_state_shape)?;
        let x = self.decoder_frames.clone();
        let outputs = if self.decoder_takes_window {
            let inputs = ort::inputs![
                "x" => tensor_f32(vec![1, self.channels, num_frames], x)?,
                "prev_outputs" => tensor_f32(state_shape, self.decoder_state.clone())?,
                "num_frames" => tensor_i64(vec![1], vec![num_frames as i64])?,
                "overlap" => tensor_i64(vec![1], vec![decoder_overlap as i64])?,
                "speaker_ids" => tensor_i64(vec![1], vec![self.speaker])?,
            ];
            self.decoder
                .run(inputs)
                .map_err(|e| Error::Synthesis(format!("decoder.onnx: {e}")))?
        } else {
            let inputs = ort::inputs![
                "x" => tensor_f32(vec![1, self.channels, num_frames], x)?,
                "prev_outputs" => tensor_f32(state_shape, self.decoder_state.clone())?,
                "speaker_ids" => tensor_i64(vec![1], vec![self.speaker])?,
            ];
            self.decoder
                .run(inputs)
                .map_err(|e| Error::Synthesis(format!("decoder.onnx: {e}")))?
        };
        let (wav_shape, wav) = take_f32(&outputs, "wav")?;
        let (_, latents) = take_f32(&outputs, "latents")?;
        if wav_shape.len() != 3 || wav_shape[0] != 1 || wav_shape[1] != 1 {
            return Err(Error::Synthesis(format!(
                "decoder gives wav of shape {wav_shape:?}"
            )));
        }
        if latents.len() != self.decoder_state.len() {
            return Err(Error::Synthesis(
                "decoder changes the shape of its state".to_string(),
            ));
        }
        self.decoder_state.copy_from_slice(&latents);
        if num_frames == 0 || wav.len() % num_frames != 0 {
            return Err(Error::Synthesis(format!(
                "decoder gives {} samples for {num_frames} frames",
                wav.len()
            )));
        }
        let samples_per_frame = wav.len() / num_frames;
        let ready = decoder_step.min(self.audio_frames_left);
        let mut chunk = Vec::with_capacity(ready * samples_per_frame);
        for sample in &wav[..ready * samples_per_frame] {
            let scaled = sample * self.gain;
            chunk.push(if scaled.is_finite() {
                scaled.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
        self.audio_frames_left -= ready;

        let kept = self.decoder_frames_count.saturating_sub(decoder_step);
        if kept > 0 {
            for channel in 0..self.channels {
                let base = channel * num_frames;
                let from = base + self.decoder_frames_count - kept;
                for frame in 0..kept {
                    self.decoder_frames[base + frame] = self.decoder_frames[from + frame];
                }
                for frame in kept..num_frames {
                    self.decoder_frames[base + frame] = 0.0;
                }
            }
        } else {
            self.decoder_frames.fill(0.0);
        }
        self.decoder_frames_count = kept;
        self.step += 1;
        Ok(chunk)
    }
}

/// One flow window of the streaming loop: how many frames the decoder takes
/// from it, where the window starts in the spectral frames, its width and how
/// many of its frames are real (the rest are zero padding at the tail).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StreamWindow {
    take: usize,
    begin: usize,
    window: usize,
    valid: usize,
}

fn flow_window(
    step: usize,
    frames: usize,
    num_frames: usize,
    flow_overlap: usize,
    decoder_overlap: usize,
) -> StreamWindow {
    let decoder_step = num_frames - decoder_overlap;
    let (take, begin) = if step == 0 {
        (num_frames, 0)
    } else {
        (decoder_step, num_frames + (step - 1) * decoder_step)
    };
    let window = take + flow_overlap;
    let valid = if begin < frames {
        window.min(frames - begin)
    } else {
        0
    };
    StreamWindow {
        take,
        begin,
        window,
        valid,
    }
}

/// Word frames of a phrase from the per-symbol durations of `full_text`.
fn compute_word_frames(
    sentence: &PreparedSentence,
    w_ceil: &[f32],
    blank_intersperse: bool,
) -> Vec<WordFrames> {
    let mut bytes: Vec<usize> = Vec::new();
    for (byte, _) in sentence.marked.char_indices() {
        bytes.push(byte);
        if blank_intersperse {
            bytes.push(byte);
        }
    }
    if blank_intersperse {
        bytes.push(sentence.marked.len());
    }
    if bytes.len() != w_ceil.len() {
        return Vec::new();
    }
    let mut prefix = Vec::with_capacity(w_ceil.len() + 1);
    prefix.push(0.0);
    for duration in w_ceil {
        let last = prefix[prefix.len() - 1];
        prefix.push(last + f64::from(*duration));
    }
    let mut words = Vec::with_capacity(sentence.words.len());
    for word in &sentence.words {
        let first = bytes.partition_point(|byte| *byte < word.marked.begin);
        let last = bytes.partition_point(|byte| *byte < word.marked.end());
        let (start, end) = if first < last {
            (prefix[first], prefix[last])
        } else {
            let at = prefix[first.min(prefix.len() - 1)];
            (at, at)
        };
        words.push(WordFrames {
            source: word.source,
            start,
            end,
        });
    }
    words
}

fn declared_input_shape(session: &Session, name: &str) -> Result<Vec<i64>> {
    let input = session
        .inputs()
        .iter()
        .find(|input| input.name() == name)
        .ok_or_else(|| Error::Synthesis(format!("no input {name:?}")))?;
    let ValueType::Tensor { shape, .. } = input.dtype() else {
        return Err(Error::Synthesis(format!("input {name:?} is not a tensor")));
    };
    Ok(shape
        .iter()
        .map(|dim| if *dim < 0 { 1 } else { *dim })
        .collect())
}

fn shape_usize(shape: &[i64]) -> Result<Vec<usize>> {
    shape
        .iter()
        .map(|dim| {
            usize::try_from(*dim)
                .map_err(|_| Error::Synthesis(format!("negative dimension in {shape:?}")))
        })
        .collect()
}

fn element_count(shape: &[i64]) -> Result<usize> {
    let mut count = 1usize;
    for dim in shape {
        if *dim < 0 {
            return Err(Error::Synthesis(format!("negative dimension in {shape:?}")));
        }
        count = count
            .checked_mul(*dim as usize)
            .ok_or_else(|| Error::Synthesis(format!("shape {shape:?} is too large")))?;
    }
    Ok(count)
}

fn fill_state(shape: &[i64], state: &mut Vec<f32>) {
    let count = element_count(shape).unwrap_or(0);
    state.resize(count, 0.0);
    state.fill(0.0);
}

fn tensor_f32(shape: Vec<usize>, data: Vec<f32>) -> Result<Tensor<f32>> {
    Tensor::from_array((shape, data)).map_err(|e| Error::Synthesis(format!("tensor: {e}")))
}

fn tensor_i64(shape: Vec<usize>, data: Vec<i64>) -> Result<Tensor<i64>> {
    Tensor::from_array((shape, data)).map_err(|e| Error::Synthesis(format!("tensor: {e}")))
}

fn take_f32(
    outputs: &ort::session::SessionOutputs<'_>,
    name: &str,
) -> Result<(Vec<usize>, Vec<f32>)> {
    let (shape, data) = outputs
        .get(name)
        .ok_or_else(|| Error::Synthesis(format!("no output {name:?}")))?
        .try_extract_tensor::<f32>()
        .map_err(|e| Error::Synthesis(format!("output {name:?}: {e}")))?;
    Ok((
        shape.iter().map(|&dim| dim as usize).collect(),
        data.to_vec(),
    ))
}

fn take_i64(
    outputs: &ort::session::SessionOutputs<'_>,
    name: &str,
) -> Result<(Vec<usize>, Vec<i64>)> {
    let (shape, data) = outputs
        .get(name)
        .ok_or_else(|| Error::Synthesis(format!("no output {name:?}")))?
        .try_extract_tensor::<i64>()
        .map_err(|e| Error::Synthesis(format!("output {name:?}: {e}")))?;
    Ok((
        shape.iter().map(|&dim| dim as usize).collect(),
        data.to_vec(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        BERT_FALLBACK_SCALES, FullTextOutput, StreamWindow, average_frames, durations_collapsed,
        flow_window, recover_full_text,
    };

    fn durations_output(w_ceil: Vec<f32>) -> FullTextOutput {
        (Vec::new(), Vec::new(), w_ceil, 0)
    }

    #[test]
    fn collapsed_durations_show_up_as_a_low_average() {
        assert!(durations_collapsed(&[1.0; 40], 20));
        assert!(!durations_collapsed(&[2.5; 40], 20));
        assert!(!durations_collapsed(&[1.0; 40], 4));
        assert!(durations_collapsed(&[1.0; 32], 16));
        assert!(!durations_collapsed(&[1.0; 32], 15));
        assert!(!durations_collapsed(&[2.0; 32], 16));
        assert!(durations_collapsed(&[1.99; 32], 16));
        assert_eq!(average_frames(&[]), 0.0);
        assert_eq!(average_frames(&[1.0, 3.0]), 2.0);
    }

    #[test]
    fn a_normal_chunk_skips_the_recovery_loop() {
        let (output, recovery) = recover_full_text(durations_output(vec![2.5; 32]), 20, |_| {
            unreachable!("a normal chunk must not be retried")
        })
        .unwrap();
        assert!(recovery.is_none());
        assert_eq!(output.2, vec![2.5; 32]);
    }

    #[test]
    fn the_first_non_collapsed_scale_wins() {
        let mut scales = Vec::new();
        let (output, recovery) = recover_full_text(durations_output(vec![1.0; 32]), 20, |scale| {
            scales.push(scale);
            let average = if scale == 0.9 {
                1.2
            } else if scale == 0.8 {
                2.6
            } else {
                1.0
            };
            Ok(durations_output(vec![average; 32]))
        })
        .unwrap();
        assert_eq!(scales, vec![0.9, 0.8]);
        assert_eq!(recovery, Some(0.8));
        assert_eq!(output.2, vec![2.6; 32]);
    }

    #[test]
    fn the_best_average_is_kept_when_every_scale_collapses() {
        let mut calls = 0;
        let (output, recovery) = recover_full_text(durations_output(vec![1.0; 32]), 20, |scale| {
            calls += 1;
            let average = if scale == 0.8 { 1.8 } else { 1.1 };
            Ok(durations_output(vec![average; 32]))
        })
        .unwrap();
        assert_eq!(calls, BERT_FALLBACK_SCALES.len());
        assert_eq!(recovery, Some(0.8));
        assert_eq!(output.2, vec![1.8; 32]);
    }

    #[test]
    fn the_streaming_windows_match_the_reference_configuration() {
        // The shipped voice.json: 32 frames per decoder call, 23-frame flow
        // overlap, 13-frame decoder overlap => 19 frames per further step.
        let expected = [
            StreamWindow {
                take: 32,
                begin: 0,
                window: 55,
                valid: 55,
            },
            StreamWindow {
                take: 19,
                begin: 32,
                window: 42,
                valid: 42,
            },
            StreamWindow {
                take: 19,
                begin: 51,
                window: 42,
                valid: 42,
            },
            StreamWindow {
                take: 19,
                begin: 70,
                window: 42,
                valid: 30,
            },
            StreamWindow {
                take: 19,
                begin: 89,
                window: 42,
                valid: 11,
            },
            StreamWindow {
                take: 19,
                begin: 108,
                window: 42,
                valid: 0,
            },
        ];
        for (step, expected) in expected.into_iter().enumerate() {
            assert_eq!(flow_window(step, 100, 32, 23, 13), expected, "step {step}");
        }
    }

    #[test]
    fn a_window_shorter_than_the_overlap_is_fully_valid() {
        assert_eq!(
            flow_window(0, 10, 32, 23, 13),
            StreamWindow {
                take: 32,
                begin: 0,
                window: 55,
                valid: 10
            }
        );
        assert_eq!(
            flow_window(1, 10, 32, 23, 13),
            StreamWindow {
                take: 19,
                begin: 32,
                window: 42,
                valid: 0
            }
        );
    }
}
