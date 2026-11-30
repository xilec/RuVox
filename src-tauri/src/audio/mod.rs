//! WAV → Ogg-Opus streaming encoder, plus the Opus → WAV decode used by
//! audio export (#252).
//!
//! Inputs are mono WAV files in one of the two shapes the TTS engines
//! produce: 32-bit float PCM (ttsd, Piper) or 16-bit int PCM (silero-native,
//! matching upstream `save_wav`). Output is a valid Ogg-Opus stream at
//! 32 kbps VOIP, 20 ms frames. The implementation is streaming — samples
//! are read from the WAV in frame-sized chunks and fed straight to the
//! encoder, so memory use stays constant regardless of audio length.
//!
//! The encoder only accepts the five Opus-native rates (RFC 6716 §2: 8/12/16/24/48
//! kHz) as an encoder input rate, so a WAV at any other rate (e.g. Piper's
//! 22050 Hz, or 44100 Hz) is linear-resampled to the nearest native rate
//! before encoding. The native path (Silero ttsd's 48 kHz) is passed through
//! untouched, keeping that common case streaming.
//!
//! Encoding and decoding run on the pure-Rust `opus1` crate (a port of
//! libopus 1.6 with SSE4.1/AVX2 SILK kernels): it replaced the C `libopus`
//! FFI, encoding ~1.5x faster on the 48 kHz / 32 kbps VOIP profile with no
//! native Opus dependency (issue #19).

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::num::NonZeroU32;
use std::path::Path;

use byteorder::{LittleEndian, WriteBytesExt};
use ogg::{PacketReader, PacketWriteEndInfo, PacketWriter};
use opus1::{Application, Bitrate, Channels, OpusDecoder, OpusEncoder, SampleRate};
use thiserror::Error;

const FRAME_MS: u32 = 20;
const BITRATE_BPS: u32 = 32_000;
// Ogg logical-stream serial — arbitrary 32-bit value, "RuVO" in ASCII.
const SERIAL: u32 = 0x5275_564f;
// Encoded packet upper bound: 4000 bytes is the Opus limit for a single
// 20 ms frame at any bitrate.
const MAX_PACKET_BYTES: usize = 4000;
// Sample rates Opus accepts natively (RFC 6716 §2). The encoder is wired up
// for whichever of these the input WAV uses. Anything outside this set is
// resampled to the nearest entry (see `nearest_supported_rate`) before encoding.
const SUPPORTED_SAMPLE_RATES: [u32; 5] = [8_000, 12_000, 16_000, 24_000, 48_000];
// Granule position (RFC 7845 §4.1) is always reported in 48 kHz output ticks
// regardless of the input rate, so one 20 ms frame advances the granule by
// exactly 960 ticks.
const GRANULE_PER_FRAME: u64 = 48_000 * FRAME_MS as u64 / 1000;

#[inline]
fn frame_samples(sample_rate: u32) -> usize {
    (sample_rate as usize) * (FRAME_MS as usize) / 1000
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav error: {0}")]
    Wav(#[from] hound::Error),
    #[error("opus error: {0}")]
    Opus(#[from] opus1::Error),
    #[error("ogg error: {0}")]
    Ogg(String),
    #[error("unsupported wav format: {0}")]
    UnsupportedFormat(String),
}

pub type Result<T> = std::result::Result<T, AudioError>;

/// The mono WAV sample shapes the TTS engines write: 32-bit float PCM
/// (ttsd, Piper) or 16-bit int PCM (silero-native, matching upstream
/// `save_wav`, #254). Anything else is rejected before decoding a sample.
#[derive(Clone, Copy)]
enum SampleShape {
    Float32,
    Int16,
}

fn accepted_sample_shape(spec: hound::WavSpec) -> Result<SampleShape> {
    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => Ok(SampleShape::Float32),
        (hound::SampleFormat::Int, 16) => Ok(SampleShape::Int16),
        (format, bits) => Err(AudioError::UnsupportedFormat(format!(
            "expected 32-bit float or 16-bit int PCM, got {format:?} {bits}-bit"
        ))),
    }
}

/// Map an int16 sample onto the f32 range [-1, 1). Scaling by 32768 maps
/// `i16::MIN` to -1.0 exactly; the top end loses ~3e-5 of range (silero-native
/// encodes with `* 32767`, so a full-scale round trip differs by at most
/// ~1.5 LSB ≈ −86 dBFS — inaudible and below the 32 kbps Opus noise floor).
fn int16_to_f32(s: i16) -> f32 {
    s as f32 / 32768.0
}

/// Incremental encoder for a mono f32 sample stream.
///
/// Frames are encoded as soon as 20 ms of samples arrive; the most recent
/// completed frame is held back until the next one (or [`Self::finish`])
/// decides whether it is a normal packet or the stream's terminal packet.
/// This lets a producer feed the encoder while it is still generating audio —
/// encoding runs on that producer's thread or on its own thread, with one
/// continuous Opus stream and no block joins.
pub struct OpusStreamEncoder {
    encoder: OpusEncoder,
    writer: PacketWriter<'static, BufWriter<File>>,
    encode_rate: u32,
    frame_buf: Vec<f32>,
    filled: usize,
    encoded: Vec<u8>,
    absgp: u64,
    pending: Option<(Vec<u8>, u64)>,
    /// Set when the input rate is not Opus-native; resamples incrementally so
    /// a 44.1 kHz TeraTTS stream does not have to be buffered whole.
    resampler: Option<StreamingResampler>,
}

impl OpusStreamEncoder {
    /// Open an Ogg-Opus stream at `opus_path` for samples at `input_rate`.
    /// Off-list rates are linearly resampled to the nearest Opus-native rate.
    pub fn new(opus_path: &Path, input_rate: u32) -> Result<Self> {
        let encode_rate = if SUPPORTED_SAMPLE_RATES.contains(&input_rate) {
            input_rate
        } else {
            nearest_supported_rate(input_rate)
        };
        let mut encoder = OpusEncoder::new(
            SampleRate::try_from(encode_rate)?,
            Channels::Mono,
            Application::Voip,
        )?;
        encoder.set_bitrate(Bitrate::BitsPerSecond(
            NonZeroU32::new(BITRATE_BPS).expect("BITRATE_BPS is non-zero"),
        ));

        // Pre-skip is the leading-sample count decoders must discard,
        // expressed in 48 kHz output ticks (RFC 7845 §4.2).
        let pre_skip_48k: u32 = (encoder.lookahead() as u32).saturating_mul(48_000) / encode_rate;
        let pre_skip: u16 = pre_skip_48k.min(u16::MAX as u32) as u16;

        let file = BufWriter::new(File::create(opus_path)?);
        let mut writer = PacketWriter::new(file);
        writer.write_packet(
            build_opus_head(encode_rate, pre_skip),
            SERIAL,
            PacketWriteEndInfo::EndPage,
            0,
        )?;
        writer.write_packet(build_opus_tags(), SERIAL, PacketWriteEndInfo::EndPage, 0)?;

        let resampler =
            (input_rate != encode_rate).then(|| StreamingResampler::new(input_rate, encode_rate));
        Ok(Self {
            encoder,
            writer,
            encode_rate,
            frame_buf: vec![0f32; frame_samples(encode_rate)],
            filled: 0,
            encoded: vec![0u8; MAX_PACKET_BYTES],
            absgp: 0,
            pending: None,
            resampler,
        })
    }

    /// Rate the encoder works at after the optional resample.
    pub fn sample_rate(&self) -> u32 {
        self.encode_rate
    }

    /// Feed a block of mono f32 samples at the rate passed to [`Self::new`].
    /// Blocks may be any size; the encoder emits a packet per completed 20 ms
    /// frame as soon as the samples are available.
    pub fn push(&mut self, samples: &[f32]) -> Result<()> {
        if let Some(resampler) = self.resampler.as_mut() {
            let mut resampled = Vec::with_capacity(samples.len() + 64);
            resampler.push(samples, |sample| resampled.push(sample));
            self.push_native(&resampled)
        } else {
            self.push_native(samples)
        }
    }

    fn push_native(&mut self, samples: &[f32]) -> Result<()> {
        let frame_len = self.frame_buf.len();
        for &sample in samples {
            self.frame_buf[self.filled] = sample;
            self.filled += 1;
            if self.filled == frame_len {
                self.encode_frame()?;
                self.filled = 0;
            }
        }
        Ok(())
    }

    fn encode_frame(&mut self) -> Result<()> {
        let n = self
            .encoder
            .encode(&self.frame_buf, self.frame_buf.len(), &mut self.encoded)?;
        self.absgp += GRANULE_PER_FRAME;
        let data = self.encoded[..n].to_vec();
        if let Some((prev, prev_gp)) = self.pending.take() {
            self.writer
                .write_packet(prev, SERIAL, PacketWriteEndInfo::NormalPacket, prev_gp)?;
        }
        self.pending = Some((data, self.absgp));
        Ok(())
    }

    /// Flush the trailing partial frame, mark the last packet `EndStream` and
    /// close the file. The stream is complete and safe to publish.
    pub fn finish(mut self) -> Result<()> {
        if let Some(resampler) = self.resampler.take() {
            let mut resampled = Vec::new();
            resampler.finish(|sample| resampled.push(sample));
            self.push_native(&resampled)?;
        }
        if self.filled > 0 {
            for slot in &mut self.frame_buf[self.filled..] {
                *slot = 0.0;
            }
            self.encode_frame()?;
            self.filled = 0;
        }
        if let Some((data, gp)) = self.pending.take() {
            self.writer
                .write_packet(data, SERIAL, PacketWriteEndInfo::EndStream, gp)?;
        }
        let mut file = self.writer.into_inner();
        file.flush()?;
        Ok(())
    }
}

/// Stateful linear resampler producing the same output as the former
/// whole-buffer `resample_linear`, but one block at a time: it keeps only the
/// input samples that have not been consumed yet, so memory stays bounded.
struct StreamingResampler {
    in_rate: u32,
    out_rate: u32,
    /// Global index of the next output sample.
    next_out: usize,
    /// Global index of `buf[0]`.
    base: usize,
    /// Total input samples received.
    total_in: usize,
    /// Unconsumed input samples, starting at global index `base`.
    buf: VecDeque<f32>,
}

impl StreamingResampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            in_rate,
            out_rate,
            next_out: 0,
            base: 0,
            total_in: 0,
            buf: VecDeque::new(),
        }
    }

    fn ratio(&self) -> f64 {
        self.out_rate as f64 / self.in_rate as f64
    }

    fn push(&mut self, samples: &[f32], mut emit: impl FnMut(f32)) {
        self.buf.extend(samples.iter().copied());
        self.total_in += samples.len();
        let ratio = self.ratio();
        loop {
            let k = self.next_out;
            let p = k as f64 / ratio;
            let i = p.floor() as usize;
            // Both taps must be real input; the final tap is filled in by
            // `finish` once the end of the stream is known.
            if i + 1 >= self.total_in {
                break;
            }
            let a = self.buf[i - self.base] as f64;
            let b = self.buf[i + 1 - self.base] as f64;
            let frac = p - i as f64;
            emit((a * (1.0 - frac) + b * frac) as f32);
            self.next_out += 1;
        }
        // Drop input the next output no longer needs.
        let needed_from = (self.next_out as f64 / ratio).floor() as usize;
        while self.base < needed_from {
            self.buf.pop_front();
            self.base += 1;
        }
    }

    fn finish(mut self, mut emit: impl FnMut(f32)) {
        let ratio = self.ratio();
        if self.total_in == 0 {
            return;
        }
        let out_len = (self.total_in as f64 * ratio).ceil() as usize;
        let last = self.buf.back().copied().unwrap_or(0.0);
        while self.next_out < out_len {
            let k = self.next_out;
            let p = k as f64 / ratio;
            let i = p.floor() as usize;
            let frac = p - i as f64;
            let a = self.buf.get(i - self.base).copied().unwrap_or(last) as f64;
            let b = self.buf.get(i + 1 - self.base).copied().unwrap_or(last) as f64;
            emit((a * (1.0 - frac) + b * frac) as f32);
            self.next_out += 1;
        }
    }
}

/// Encode a mono WAV at `wav_path` (32-bit float or 16-bit int PCM — see
/// [`SampleShape`]) to an Ogg-Opus file at `opus_path`. Streaming — memory
/// use is bounded regardless of audio length.
///
/// The WAV's sample rate must be one Opus accepts natively (8/12/16/24/48 kHz)
/// or, if it is off-list (e.g. Piper's 22050 Hz), it is resampled to the
/// nearest native rate first. The resampled (native) rate is what gets
/// recorded in `OpusHead`, so a 22050 Hz clip ends up as a 24 kHz Opus stream.
pub fn encode_wav_to_opus(wav_path: &Path, opus_path: &Path) -> Result<()> {
    encode_wav_to_opus_with_progress(wav_path, opus_path, &mut |_, _| {})
}

/// [`encode_wav_to_opus`] that reports how far it got: `on_progress` receives
/// `(encoded_frames, total_frames)` once the WAV header is read, after every
/// ~1 s block, and once more when the whole input has been fed. The opening
/// `(0, total)` report lets a caller switch the UI to the encode stage before
/// the first block finishes; the estimate then appears with the second report.
pub fn encode_wav_to_opus_with_progress(
    wav_path: &Path,
    opus_path: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let mut reader = hound::WavReader::open(wav_path)?;
    let spec = reader.spec();

    if spec.channels != 1 {
        return Err(AudioError::UnsupportedFormat(format!(
            "expected mono (1 channel), got {} channels",
            spec.channels
        )));
    }
    let shape = accepted_sample_shape(spec)?;
    let total_frames = u64::from(reader.len());
    let mut encoder = OpusStreamEncoder::new(opus_path, spec.sample_rate)?;
    on_progress(0, total_frames);

    // ~1 s blocks keep per-call overhead negligible without buffering the
    // whole recording; the encoder may emit many 20 ms packets per block.
    let block_len = frame_samples(encoder.sample_rate()).saturating_mul(50);
    let mut block = Vec::with_capacity(block_len);
    let mut done_frames = 0u64;
    let mut feed = |samples: &mut Vec<f32>| -> Result<()> {
        if samples.len() >= block_len {
            let pushed = samples.len() as u64;
            encoder.push(samples)?;
            samples.clear();
            done_frames += pushed;
            on_progress(done_frames, total_frames);
        }
        Ok(())
    };
    match shape {
        SampleShape::Float32 => {
            for sample in reader.samples::<f32>() {
                block.push(sample?);
                feed(&mut block)?;
            }
        }
        SampleShape::Int16 => {
            for sample in reader.samples::<i16>() {
                block.push(int16_to_f32(sample?));
                feed(&mut block)?;
            }
        }
    }
    if !block.is_empty() {
        let pushed = block.len() as u64;
        encoder.push(&block)?;
        done_frames += pushed;
    }
    on_progress(done_frames, total_frames);
    encoder.finish()
}

/// Pick the Opus-native rate (one of [`SUPPORTED_SAMPLE_RATES`]) closest to
/// `rate`. Used to decide what an off-list WAV should be resampled to: 22050
/// Hz → 24000 Hz, 44100 Hz → 48000 Hz, 32000 Hz → 24000 Hz, etc.
fn nearest_supported_rate(rate: u32) -> u32 {
    *SUPPORTED_SAMPLE_RATES
        .iter()
        .min_by_key(|&&r| (r as i64 - rate as i64).abs())
        .expect("SUPPORTED_SAMPLE_RATES is non-empty")
}

/// Extension the atomic encoder gives its temporary sibling: an `<name>.opus`
/// target is written as `<name>.opus.part` first. Exposed so callers can clean
/// up a part file left behind by an interrupted run.
pub const OPUS_PART_EXTENSION: &str = "opus.part";

/// Path of the temporary sibling [`encode_wav_to_opus_atomic`] writes before
/// publishing `opus_path`.
pub fn opus_part_path(opus_path: &Path) -> std::path::PathBuf {
    opus_path.with_extension(OPUS_PART_EXTENSION)
}
/// Opus staging path for an engine-written recording, derived from the
/// staged WAV name. Synthesis stages `<id>.next.wav` and publishes
/// `<id>.opus`, so the part is `<id>.opus.part`; other staged names (e.g. a
/// preview `<uuid>.wav`) get `<name>.opus.part`. This is the single home for
/// that contract — the engine, the preview guard and stale-file cleanup all
/// use it.
pub fn opus_part_path_for(staged_wav: &Path) -> std::path::PathBuf {
    let name = staged_wav
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    match name.strip_suffix(".next.wav") {
        Some(id) => staged_wav.with_file_name(format!("{id}.opus.part")),
        None => staged_wav.with_extension("opus.part"),
    }
}

/// Encode `wav_path` to Opus and publish the result at `opus_path`
/// atomically: the encoder writes a sibling `<opus_path>.part` file, which is
/// renamed over `opus_path` only after a complete encode. A crash, a full
/// disk or an interrupted task therefore leaves the previous recording under
/// `opus_path` untouched instead of a truncated file the entry may reference.
/// The `.part` file is removed on failure.
pub fn encode_wav_to_opus_atomic(wav_path: &Path, opus_path: &Path) -> Result<()> {
    encode_wav_to_opus_atomic_with_progress(wav_path, opus_path, &mut |_, _| {})
}

/// [`encode_wav_to_opus_atomic`] with the progress reporting of
/// [`encode_wav_to_opus_with_progress`].
pub fn encode_wav_to_opus_atomic_with_progress(
    wav_path: &Path,
    opus_path: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let part_path = opus_part_path(opus_path);
    let encoded =
        encode_wav_to_opus_with_progress(wav_path, &part_path, on_progress).and_then(|()| {
            fs::rename(&part_path, opus_path)?;
            Ok(())
        });
    if encoded.is_err() {
        let _ = fs::remove_file(&part_path);
    }
    encoded
}

/// Convenience wrapper: encode `wav_path` to `<wav_path with .opus extension>`
/// and delete the source `.wav`. Returns the Opus file path. The publish step
/// is atomic — see [`encode_wav_to_opus_atomic`].
///
/// On encode failure the source `.wav` is left untouched so the caller can
/// fall back to it, and an already stored `.opus` at the target keeps its
/// previous content.
pub fn replace_wav_with_opus(wav_path: &Path) -> Result<std::path::PathBuf> {
    let opus_path = wav_path.with_extension("opus");
    encode_wav_to_opus_atomic(wav_path, &opus_path)?;
    fs::remove_file(wav_path)?;
    Ok(opus_path)
}

// ── Opus → WAV decode (audio export, #252) ──────────────────────────────────

/// Opus always decodes natively at 48 kHz (RFC 6716 §2) — the export WAV's
/// rate, regardless of the rate the stream was encoded from.
const OPUS_DECODE_RATE: u32 = 48_000;
/// One decoded frame is at most 120 ms (RFC 6716 §2.1.3) — the decode
/// buffer bound.
const MAX_FRAME_SAMPLES_48K: usize = OPUS_DECODE_RATE as usize / 1000 * 120;

/// Decode a stored Ogg-Opus file at `opus_path` to a mono 16-bit PCM WAV at
/// `wav_path` (48 kHz). Used by audio export: the cached Opus original stays
/// untouched, only the exported file is written (#252).
///
/// Honors the RFC 7845 §4.9-4.10 trim rules: the `OpusHead` pre-skip is
/// discarded from the decoded start, and output is capped at the final page
/// granule minus pre-skip, so encoder padding never reaches the file. A
/// failure before the writer opens the target (unreadable source, bad
/// headers) never touches an existing file there; a failure after it does
/// removes the partial output this call wrote — a half-written WAV must not
/// be left at the user-chosen path.
pub fn decode_opus_to_wav(opus_path: &Path, wav_path: &Path) -> Result<()> {
    let created = !wav_path.exists();
    match decode_opus_to_wav_stream(opus_path, wav_path) {
        Ok(()) => Ok(()),
        Err(e) => {
            if created {
                // Best-effort cleanup of our own partial output; the
                // original error is what matters to the caller.
                let _ = fs::remove_file(wav_path);
            }
            Err(e)
        }
    }
}

fn decode_opus_to_wav_stream(opus_path: &Path, wav_path: &Path) -> Result<()> {
    let mut reader = PacketReader::new(BufReader::new(File::open(opus_path)?));
    let mut decoder = OpusDecoder::new(SampleRate::Hz48000, Channels::Mono)?;

    let head = reader
        .read_packet()
        .map_err(map_ogg_read_error)?
        .ok_or_else(|| AudioError::Ogg("no OpusHead packet".to_string()))?;
    let (channels, pre_skip, _input_rate) = parse_opus_head(&head.data)?;
    if channels != 1 {
        return Err(AudioError::UnsupportedFormat(format!(
            "expected mono stream, got {channels} channels"
        )));
    }
    // OpusTags carries no samples, but its presence marks a well-formed
    // stream: a file ending after OpusHead must fail (not export a silent
    // 0-sample WAV), and a stream whose second packet is not OpusTags would
    // misalign our header/audio split.
    match reader.read_packet().map_err(map_ogg_read_error)? {
        Some(tags) if tags.data.len() >= 8 && &tags.data[..8] == b"OpusTags" => {}
        Some(_) => return Err(AudioError::Ogg("missing OpusTags packet".to_string())),
        None => return Err(AudioError::Ogg("stream ends after OpusHead".to_string())),
    }

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: OPUS_DECODE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = hound::WavWriter::create(wav_path, spec)?;
    let mut frame_buf = vec![0f32; MAX_FRAME_SAMPLES_48K];
    let mut skip_remaining = u64::from(pre_skip);
    // Audible length once the final page's granule is known:
    // granule (48 kHz ticks) minus the discarded pre-skip.
    let mut audible_limit: Option<u64> = None;
    let mut written: u64 = 0;

    while let Some(pkt) = reader.read_packet().map_err(map_ogg_read_error)? {
        let is_last = pkt.last_in_stream();
        let n = decoder.decode(&pkt.data, frame_buf.len(), &mut frame_buf)?;
        if is_last {
            audible_limit = Some(pkt.absgp_page().saturating_sub(u64::from(pre_skip)));
        }

        let start = skip_remaining.min(n as u64) as usize;
        skip_remaining -= start as u64;
        let end = match audible_limit {
            // Never write past the audible length.
            Some(limit) => (start + limit.saturating_sub(written) as usize).min(n),
            None => n,
        };
        for &s in &frame_buf[start..end] {
            out.write_sample(f32_to_i16(s))?;
        }
        written += (end - start) as u64;
    }

    out.finalize()?;
    Ok(())
}

/// Parse the `OpusHead` fields the decoder needs: channel count, pre-skip and
/// input sample rate (RFC 7845 §5.1 — version at byte 8, channels at 9,
/// pre-skip u16 LE at 10-11, input rate u32 LE at 12-15).
fn parse_opus_head(data: &[u8]) -> Result<(u8, u16, u32)> {
    if data.len() < 19 || &data[..8] != b"OpusHead" {
        return Err(AudioError::UnsupportedFormat(
            "missing OpusHead packet".to_string(),
        ));
    }
    if data[8] != 1 {
        return Err(AudioError::UnsupportedFormat(format!(
            "unsupported OpusHead version {}",
            data[8]
        )));
    }
    Ok((
        data[9],
        u16::from_le_bytes([data[10], data[11]]),
        u32::from_le_bytes([data[12], data[13], data[14], data[15]]),
    ))
}

/// Convert a decoded float sample to 16-bit PCM: clamp to [-1, 1] and
/// round (`* 32767`), matching the silero-native WAV convention.
fn f32_to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Ogg transport errors: real I/O keeps the `Io` variant, structure errors
/// get their own message (`OggReadError` implements only `Debug`).
fn map_ogg_read_error(e: ogg::OggReadError) -> AudioError {
    match e {
        ogg::OggReadError::ReadError(io) => AudioError::Io(io),
        other => AudioError::Ogg(format!("{other:?}")),
    }
}

fn build_opus_head(input_sample_rate: u32, pre_skip: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(19);
    buf.extend_from_slice(b"OpusHead");
    buf.push(1); // version
    buf.push(1); // channel count (mono)
    buf.write_u16::<LittleEndian>(pre_skip).unwrap();
    buf.write_u32::<LittleEndian>(input_sample_rate).unwrap();
    buf.write_i16::<LittleEndian>(0).unwrap(); // output gain Q7.8
    buf.push(0); // mapping family 0 (mono / stereo)
    buf
}

fn build_opus_tags() -> Vec<u8> {
    let vendor = b"RuVox";
    let mut buf = Vec::with_capacity(8 + 4 + vendor.len() + 4);
    buf.extend_from_slice(b"OpusTags");
    buf.write_u32::<LittleEndian>(vendor.len() as u32).unwrap();
    buf.extend_from_slice(vendor);
    buf.write_u32::<LittleEndian>(0).unwrap(); // user comment list length
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::test_util::{write_sine_wav, write_sine_wav_i16};
    use test_case::test_case;

    /// Rates enumerated as per-rate `#[test_case]` rows below. Kept in sync with
    /// the production `SUPPORTED_SAMPLE_RATES` constant by
    /// `test_case_rates_match_supported_sample_rates`.
    const TEST_CASE_RATES: [u32; 5] = [8_000, 12_000, 16_000, 24_000, 48_000];

    /// Write a short, well-formed WAV at `path` matching an arbitrary `spec`
    /// (unlike `write_sine_wav`, which is float/mono-only). Used by the
    /// `rejects_*` negative tests to build inputs `encode_wav_to_opus` must
    /// reject before it ever decodes a sample -- silence is fine since the
    /// content never gets that far. Integer PCM is written at the spec's bit
    /// width (16 → i16, 32 → i32).
    fn write_wav_with_spec(path: &Path, spec: hound::WavSpec) {
        let mut writer = hound::WavWriter::create(path, spec).expect("create wav");
        let total_samples = 1000 * spec.channels as usize;
        match (spec.sample_format, spec.bits_per_sample) {
            (hound::SampleFormat::Float, _) => {
                for _ in 0..total_samples {
                    writer.write_sample(0.0f32).expect("write sample");
                }
            }
            (hound::SampleFormat::Int, 32) => {
                for _ in 0..total_samples {
                    writer.write_sample(0i32).expect("write sample");
                }
            }
            (hound::SampleFormat::Int, _) => {
                for _ in 0..total_samples {
                    writer.write_sample(0i16).expect("write sample");
                }
            }
        }
        writer.finalize().expect("finalize");
    }

    /// Read the `input_sample_rate` and pre-skip fields out of an encoded
    /// Ogg-Opus file. The payload starts with "OpusHead" after the "OggS"
    /// page header and segment table; `parse_opus_head` owns the field layout,
    /// so the test reads it through the same parser as production.
    fn read_opus_head_fields(opus_path: &Path) -> (u32, u16) {
        let bytes = std::fs::read(opus_path).expect("read opus");
        assert_eq!(&bytes[..4], b"OggS", "not an Ogg stream");
        let head_off = bytes
            .windows(8)
            .position(|w| w == b"OpusHead")
            .expect("OpusHead present");
        let (_, pre_skip, rate) = parse_opus_head(&bytes[head_off..]).expect("valid OpusHead");
        (rate, pre_skip)
    }

    /// Every Opus-native sample rate (RFC 6716 §2, `SUPPORTED_SAMPLE_RATES`)
    /// must round-trip through the encoder and the decoder: a non-empty Ogg
    /// stream whose OpusHead records the input rate and the 312-sample
    /// pre-skip, which decodes back to ~1 s of non-silent 48 kHz PCM. One
    /// `#[test_case]` per rate so a failing rate is a named case, not a loop
    /// iteration swallowed by the first `assert`.
    #[test_case(8_000; "8kHz")]
    #[test_case(12_000; "12kHz")]
    #[test_case(16_000; "16kHz")]
    #[test_case(24_000; "24kHz")]
    #[test_case(48_000; "48kHz")]
    fn encode_wav_produces_valid_opus_at_supported_rate(rate: u32) {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_sine_wav(&wav_path, rate, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path)
            .unwrap_or_else(|e| panic!("encode failed at {rate} Hz: {e}"));

        // 1 s at 32 kbps VOIP yields >1700 bytes even at 8/12 kHz; the
        // pre-refactor 48 kHz test asserted > 1000, keep that bar so a
        // header-only or truncated stream can't slip through.
        let bytes = std::fs::read(&opus_path).expect("read opus");
        assert!(
            bytes.len() > 1000,
            "opus too small at {rate} Hz: {}",
            bytes.len()
        );

        let (head_rate, pre_skip) = read_opus_head_fields(&opus_path);
        assert_eq!(
            head_rate, rate,
            "OpusHead input_sample_rate mismatch at {rate} Hz"
        );
        // 6.5 ms of lookahead is 312 samples at 48 kHz at every native rate.
        assert_eq!(pre_skip, 312, "OpusHead pre-skip mismatch at {rate} Hz");

        // Decode the file back at every rate: SILK at 8-16 kHz and CELT/hybrid
        // at 48 kHz must all survive the decoder swap, not just the 24 kHz case
        // of the dedicated round-trip test.
        let out_path = dir.path().join("out.wav");
        decode_opus_to_wav(&opus_path, &out_path)
            .unwrap_or_else(|e| panic!("decode failed at {rate} Hz: {e}"));
        let mut reader = hound::WavReader::open(&out_path).expect("open decoded wav");
        let samples: Vec<i16> = reader
            .samples::<i16>()
            .collect::<std::result::Result<_, _>>()
            .expect("read samples");
        let one_frame = 48_000usize * FRAME_MS as usize / 1000;
        assert!(
            samples.len() >= 48_000 - one_frame && samples.len() <= 48_000 + one_frame,
            "decoded length at {rate} Hz must stay within one frame of 1 s, got {}",
            samples.len()
        );
        let peak = samples.iter().map(|s| s.abs()).max().expect("non-empty");
        assert!(
            peak > 3_000,
            "decoded signal at {rate} Hz is silent, peak {peak}"
        );
    }
    /// Compile-/run-time guard: the literal rates enumerated as `#[test_case]`
    /// rows above must equal the production `SUPPORTED_SAMPLE_RATES` set, so a
    /// newly supported rate cannot land without its own per-rate case.
    #[test]
    fn test_case_rates_match_supported_sample_rates() {
        let mut cases = TEST_CASE_RATES;
        let mut supported = SUPPORTED_SAMPLE_RATES;
        cases.sort_unstable();
        supported.sort_unstable();
        assert_eq!(
            cases.as_slice(),
            supported.as_slice(),
            "add a #[test_case] row for every SUPPORTED_SAMPLE_RATES entry"
        );
    }

    /// An off-list rate (Piper's 22050 Hz) must NOT be rejected — it is
    /// resampled to the nearest Opus-native rate (24000 Hz) and encoded, with
    /// the resampled rate recorded in `OpusHead`. Regression guard for #206.
    #[test]
    fn resamples_off_list_rate_to_nearest_native() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_sine_wav(&wav_path, 22_050, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path)
            .unwrap_or_else(|e| panic!("22050 Hz wav should resample+encode, got: {e}"));

        let bytes = std::fs::read(&opus_path).expect("read opus");
        assert!(bytes.len() > 1000, "opus too small: {}", bytes.len());
        assert_eq!(
            read_opus_head_fields(&opus_path).0,
            24_000,
            "22050 Hz must be resampled to 24000 Hz in OpusHead"
        );
    }

    /// A 44100 Hz WAV must resample to 48000 Hz (the nearest native rate),
    /// exercising the upsample branch of `nearest_supported_rate`.
    #[test]
    fn resamples_44100_to_48000() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_sine_wav(&wav_path, 44_100, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path)
            .unwrap_or_else(|e| panic!("44100 Hz wav should resample+encode, got: {e}"));

        assert_eq!(
            read_opus_head_fields(&opus_path).0,
            48_000,
            "44100 Hz must be resampled to 48000 Hz in OpusHead"
        );
    }

    /// `nearest_supported_rate` must pick the closest native rate, exercising
    /// both upsample (22050→24000, 44100→48000, 11025→12000) and downsample
    /// (32000→24000) candidates, and pass native rates through unchanged.
    #[test]
    fn nearest_supported_rate_picks_closest_native() {
        assert_eq!(nearest_supported_rate(8_000), 8_000);
        assert_eq!(nearest_supported_rate(22_050), 24_000);
        assert_eq!(nearest_supported_rate(32_000), 24_000);
        assert_eq!(nearest_supported_rate(44_100), 48_000);
        assert_eq!(nearest_supported_rate(11_025), 12_000);
    }

    /// Reference whole-buffer resample (the pre-streaming implementation),
    /// used to pin the incremental resampler's exact output values.
    fn reference_resample(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
        if in_rate == out_rate || input.is_empty() {
            return input.to_vec();
        }
        let ratio = out_rate as f64 / in_rate as f64;
        let out_len = (input.len() as f64 * ratio).ceil() as usize;
        let last = input[input.len() - 1];
        (0..out_len)
            .map(|k| {
                let p = k as f64 / ratio;
                let i = p.floor() as usize;
                let frac = p - i as f64;
                let a = input[i] as f64;
                let b = input.get(i + 1).copied().unwrap_or(last) as f64;
                (a * (1.0 - frac) + b * frac) as f32
            })
            .collect()
    }

    /// `StreamingResampler` must produce the exact same samples regardless of
    /// how the input is split into blocks, in both up- and downsampling, and
    /// must match the whole-buffer reference (same length, same values).
    #[test]
    fn streaming_resampler_matches_whole_buffer_reference() {
        let input: Vec<f32> = (0..22_050).map(|i| i as f32 / 100.0).collect();
        for (in_rate, out_rate) in [(22_050u32, 24_000u32), (48_000, 24_000)] {
            let short = &input[..input.len().min(24_000)];
            let expected = reference_resample(short, in_rate, out_rate);
            for block_len in [1usize, 7, 960, short.len()] {
                let mut resampler = StreamingResampler::new(in_rate, out_rate);
                let mut out = Vec::new();
                for block in short.chunks(block_len) {
                    resampler.push(block, |sample| out.push(sample));
                }
                resampler.finish(|sample| out.push(sample));
                assert_eq!(
                    out.len(),
                    expected.len(),
                    "{in_rate}->{out_rate}, block {block_len}: length"
                );
                assert_eq!(
                    out, expected,
                    "{in_rate}->{out_rate}, block {block_len}: samples"
                );
            }
        }

        // One and two samples exercise the end-of-stream tap fallback.
        for len in [1usize, 2] {
            let short = &input[..len];
            let expected = reference_resample(short, 44_100, 48_000);
            let mut resampler = StreamingResampler::new(44_100, 48_000);
            let mut out = Vec::new();
            for sample in short {
                resampler.push(std::slice::from_ref(sample), |s| out.push(s));
            }
            resampler.finish(|s| out.push(s));
            assert_eq!(out, expected, "{len}-sample input");
        }

        let mut empty = StreamingResampler::new(22_050, 24_000);
        let mut out = Vec::new();
        empty.push(&[], |sample| out.push(sample));
        empty.finish(|sample| out.push(sample));
        assert!(out.is_empty());
    }

    /// Push the same sine in one block and in many small blocks; both must
    /// produce byte-identical Ogg-Opus streams through `OpusStreamEncoder`.
    #[test]
    fn stream_encoder_output_is_block_size_independent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let samples: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5)
            .collect();

        let whole = dir.path().join("whole.opus");
        let mut encoder = OpusStreamEncoder::new(&whole, 44_100).expect("open whole encoder");
        encoder.push(&samples).expect("push whole");
        encoder.finish().expect("finish whole");

        let chunked = dir.path().join("chunked.opus");
        let mut encoder = OpusStreamEncoder::new(&chunked, 44_100).expect("open chunked encoder");
        for block in samples.chunks(1_111) {
            encoder.push(block).expect("push chunk");
        }
        encoder.finish().expect("finish chunked");

        assert_eq!(
            std::fs::read(&whole).expect("read whole"),
            std::fs::read(&chunked).expect("read chunked"),
            "block boundaries must not change the encoded stream"
        );
    }

    /// Non-mono input must be rejected up front — `encode_wav_to_opus` checks
    /// `spec.channels` before touching the encoder, it does not downmix.
    #[test]
    fn rejects_stereo_wav() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        write_wav_with_spec(&wav_path, spec);

        let err = encode_wav_to_opus(&wav_path, &opus_path).expect_err("should reject stereo wav");
        match err {
            AudioError::UnsupportedFormat(_) => {}
            other => panic!("expected UnsupportedFormat, got {other:?}"),
        }
    }

    /// Mono 16-bit int PCM — the shape silero-native writes (upstream
    /// `save_wav` parity) — must transcode. Regression for #254: every
    /// silero-native entry kept its `.wav` fallback because the encoder
    /// only accepted float32.
    #[test]
    fn accepts_silero_native_16bit_int_wav() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_sine_wav_i16(&wav_path, 24_000, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path)
            .unwrap_or_else(|e| panic!("16-bit int wav should transcode, got: {e}"));

        let bytes = std::fs::read(&opus_path).expect("read opus");
        assert!(bytes.len() > 1000, "opus too small: {}", bytes.len());
        assert_eq!(
            read_opus_head_fields(&opus_path).0,
            24_000,
            "OpusHead must record the native 24000 Hz"
        );
    }

    /// Sample formats outside the accepted set (float32 / int16) must be
    /// rejected up front — the encoder does not convert arbitrary widths.
    #[test]
    fn rejects_32bit_int_wav() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_wav_with_spec(
            &wav_path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 48_000,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Int,
            },
        );

        let err = encode_wav_to_opus(&wav_path, &opus_path)
            .expect_err("should reject 32-bit int PCM wav");
        match err {
            AudioError::UnsupportedFormat(_) => {}
            other => panic!("expected UnsupportedFormat, got {other:?}"),
        }
    }

    /// The resample arm must accept int16 input too: a 16-bit int WAV at an
    /// off-list rate (silero-native's shape at a hypothetical off-list rate)
    /// converts to f32, resamples, and encodes — mirroring the float-path
    /// `resamples_off_list_rate_to_nearest_native`.
    #[test]
    fn resamples_off_list_rate_16bit_int_wav() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("in.wav");
        let opus_path = dir.path().join("out.opus");

        write_sine_wav_i16(&wav_path, 22_050, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path)
            .unwrap_or_else(|e| panic!("22050 Hz int16 wav should resample+encode, got: {e}"));

        assert_eq!(
            read_opus_head_fields(&opus_path).0,
            24_000,
            "22050 Hz must be resampled to 24000 Hz in OpusHead"
        );
    }

    #[test]
    fn replace_wav_with_opus_removes_source() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("clip.wav");

        write_sine_wav(&wav_path, 48_000, 220.0, 0.25);

        let opus_path = replace_wav_with_opus(&wav_path).expect("replace");
        assert!(opus_path.exists(), "opus file missing");
        assert!(!wav_path.exists(), "source wav should be gone");
        assert_eq!(opus_path.extension().and_then(|e| e.to_str()), Some("opus"));
    }

    /// A failed encode must not damage the recording already published at the
    /// target: the encoder writes a `.part` sibling, so the old file survives
    /// and no partial output is left behind.
    #[test]
    fn encode_wav_to_opus_atomic_keeps_the_previous_file_on_failure() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("clip.wav");
        let opus_path = dir.path().join("clip.opus");
        std::fs::write(&wav_path, b"not a wav file").expect("bogus wav");
        std::fs::write(&opus_path, b"previous recording").expect("previous opus");

        let result = encode_wav_to_opus_atomic(&wav_path, &opus_path);

        assert!(result.is_err(), "a bogus wav must fail to encode");
        assert_eq!(
            std::fs::read(&opus_path).expect("previous opus read"),
            b"previous recording",
            "the published recording keeps its content"
        );
        assert!(
            !dir.path().join("clip.opus.part").exists(),
            "the temporary part file must be removed on failure"
        );
    }

    /// The atomic publish leaves no `.part` file after a successful encode and
    /// does not delete the source WAV (that stays the caller's decision).
    #[test]
    fn encode_wav_to_opus_atomic_publishes_without_a_part_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("clip.wav");
        let opus_path = dir.path().join("clip.opus");
        write_sine_wav(&wav_path, 48_000, 220.0, 0.25);

        encode_wav_to_opus_atomic(&wav_path, &opus_path).expect("encode");

        assert!(opus_path.exists(), "published opus missing");
        assert!(
            wav_path.exists(),
            "the helper does not delete the source wav"
        );
        assert!(
            !dir.path().join("clip.opus.part").exists(),
            "the part file is renamed away"
        );
    }

    /// The progress callback sees the encode advance in whole ~1 s blocks
    /// against the frame count from the WAV header, and a final report once the
    /// input is exhausted — that is what the queue card turns into a stage and
    /// a remaining-time estimate for a long recording.
    #[test]
    fn encode_progress_reports_each_block_and_finishes_at_the_total() {
        // Two seconds at the WAV's own rate. 22 050 Hz exercises the
        // resampling branch (nearest Opus rate 24 kHz), so the block size is
        // measured in source frames while the estimate counts them the same
        // way for both paths.
        for (rate, expected) in [
            (
                24_000u32,
                vec![
                    (0, 48_000),
                    (24_000, 48_000),
                    (48_000, 48_000),
                    (48_000, 48_000),
                ],
            ),
            (
                22_050u32,
                vec![(0, 44_100), (24_000, 44_100), (44_100, 44_100)],
            ),
        ] {
            let dir = tempfile::tempdir().expect("tempdir");
            let wav_path = dir.path().join(format!("long-{rate}.wav"));
            let opus_path = dir.path().join(format!("long-{rate}.opus"));
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            let mut writer = hound::WavWriter::create(&wav_path, spec).expect("create wav");
            for _ in 0..rate * 2 {
                writer.write_sample(0.0f32).expect("write sample");
            }
            writer.finalize().expect("finalize wav");

            let mut reports = Vec::new();
            encode_wav_to_opus_with_progress(&wav_path, &opus_path, &mut |done, total| {
                reports.push((done, total));
            })
            .expect("encode");

            assert_eq!(
                reports, expected,
                "{rate} Hz: opening report, block reports and the final one, all against the header count"
            );
        }
    }

    /// Decode is the inverse of the encode side: a sine encoded to Opus at
    /// 24 kHz decodes back as a mono 16-bit PCM WAV at 48 kHz, with the
    /// audible duration preserved (pre-skip discarded, end trim applied —
    /// within one 20 ms frame of the source) and a non-silent signal.
    #[test]
    fn decode_opus_to_wav_round_trips_encoded_sine() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("src.wav");
        let opus_path = dir.path().join("src.opus");
        let out_path = dir.path().join("out.wav");

        write_sine_wav(&wav_path, 24_000, 440.0, 0.25);
        encode_wav_to_opus(&wav_path, &opus_path).expect("encode");
        decode_opus_to_wav(&opus_path, &out_path).expect("decode");

        let mut reader = hound::WavReader::open(&out_path).expect("open decoded wav");
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, 48_000);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(spec.sample_format, hound::SampleFormat::Int);

        let samples: Vec<i16> = reader
            .samples::<i16>()
            .collect::<std::result::Result<_, _>>()
            .expect("read samples");
        let one_frame = 48_000usize * FRAME_MS as usize / 1000;
        assert!(
            samples.len() >= 48_000 - one_frame && samples.len() <= 48_000 + one_frame,
            "audible length must stay within one frame of 1 s, got {}",
            samples.len()
        );
        let peak = samples.iter().map(|s| s.abs()).max().expect("non-empty");
        assert!(
            peak > 3_000,
            "decoded signal must not be silence, peak {peak}"
        );
    }

    /// A file that is not an Ogg stream must fail the decode (not write a
    /// silent or partial WAV) — export maps this to `export.convert_failed`.
    #[test]
    fn decode_opus_to_wav_rejects_non_ogg_input() {
        let dir = tempfile::tempdir().expect("tempdir");
        let opus_path = dir.path().join("garbage.opus");
        let out_path = dir.path().join("out.wav");
        std::fs::write(&opus_path, b"definitely not an ogg stream").expect("write garbage");

        let err = decode_opus_to_wav(&opus_path, &out_path)
            .expect_err("non-ogg input must fail the decode");
        assert!(matches!(err, AudioError::Ogg(_)), "got {err:?}");
    }

    /// A stream that ends right after OpusHead (no OpusTags, no audio
    /// packets) must fail, not "succeed" with a silent 0-sample WAV. The
    /// file is built with the same ogg writer the encoder uses, so the
    /// transport framing is valid.
    #[test]
    fn decode_opus_to_wav_rejects_head_only_stream() {
        let dir = tempfile::tempdir().expect("tempdir");
        let opus_path = dir.path().join("head-only.opus");
        let out_path = dir.path().join("out.wav");

        let file = BufWriter::new(File::create(&opus_path).expect("create ogg"));
        let mut writer = PacketWriter::new(file);
        writer
            .write_packet(
                build_opus_head(24_000, 0),
                SERIAL,
                PacketWriteEndInfo::EndPage,
                0,
            )
            .expect("write OpusHead page");

        let err = decode_opus_to_wav(&opus_path, &out_path)
            .expect_err("head-only stream must fail the decode");
        assert!(matches!(err, AudioError::Ogg(_)), "got {err:?}");
        assert!(!out_path.exists(), "no partial WAV may be left behind");
    }
}
