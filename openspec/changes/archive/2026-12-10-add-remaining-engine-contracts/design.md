# Design — the remaining engines on the shared contract

## Context

`tts-engine` defines one streaming trait, one shared error enum and a
conformance suite with one rule per guarantee (G1–G12). TeraTTSv2 and GigaEdge
went through the same adoption in stages 3–4 of #415. Silero Native and Piper
are the two in-process engines left; the `ttsd` sidecar is a subprocess and
stays out.

## Decisions

### Silero Native adopts the shared error instead of a local one

The `tts-engine` specification says an engine adopting the trait SHALL re-export
the shared `Error`. `silero-native` currently has its own `EngineError` with
`Bundle(String)`, `BadInput(String)`, `Ort`, `Synthesis` and `Internal`.
Adoption maps them:

| Local variant | Shared variant |
|---|---|
| `Bundle` on a missing directory or manifest | `BundleNotInstalled(PathBuf)` |
| `Bundle` on an unreadable or malformed manifest, a size or sha256 mismatch, a missing bundle file | `BundleCorrupt(String)` |
| `Bundle` on an unsupported `format_version` | `BundleIncompatible { found, expected }` |
| `BadInput` on an unknown speaker | `VoiceUnknown { voice, available }` |
| `BadInput` on empty text or an unsupported sample rate | `InvalidText(String)` |
| `Ort` / `Synthesis` / `Internal` | `Synthesis(String)` with the underlying message |

The application adapter's error mapping keeps its `bad_input` code by matching
`VoiceUnknown`/`InvalidText`; the load path collapses every bundle variant to
`silero_native_load_failed` as before.

### `format_version` is optional for Silero bundles

Existing Silero bundles were exported without a `format_version` field. A
missing field is read as version 1 and is supported, so no bundle has to be
re-exported; a present field other than 1 is `BundleIncompatible`. The exporter
writes `format_version: 1` for new bundles. The version is read from a minimal
header before the full manifest is deserialized, so the conformance
"incompatible format" fixture (which carries only the version fields) reports
`BundleIncompatible` instead of `BundleCorrupt`.

### The Silero contract instance has a fixed rate; `load_with_rate` covers the rest

`StreamingEngine::sample_rate` is fixed per instance, while Silero synthesizes
at 8/24/48 kHz per call. The trait's plain `load` uses 24 000 Hz — the
application's default and the value every caller uses — and the crate keeps a
public `load_with_rate(bundle, chunk_limit, rate)` for hosts that need 48 kHz
or 8 kHz. The inherent `synthesize(text, speaker, sample_rate)` API is
unchanged.

### Piper becomes a workspace crate, not an application-side adapter

The contract is an engine-level interface, and the `tts-engine` specification
speaks of engine crates. Implementing the trait inside `src-tauri` would make
Piper the only in-process engine whose contract lives in the host, unusable by
any other host and a second home for profile and planning data. The extraction
moves data and planning code only:

- `piper-engine`: catalogue, `PROFILE`/`CHUNK`, the chunked synthesis driver,
  the ORT voice loader, `manifest.json` support, and the `StreamingEngine`
  implementation.
- `src-tauri`: the `TtsEngine` adapter (async, WAV/Opus writing, progress
  events, warmup, cancellation handle), timestamps estimation and the
  downloader; it calls the crate for loading and planning.

The chunk driver is shared: the crate exposes one loop that splits the text,
honours paragraph breaks, polls the cancel predicate before every chunk and
hands each chunk to a caller closure. The contract `synthesize` passes a
closure that writes into the sink; the application adapter passes one that
writes into the WAV and returns the chunk duration for the timestamp timeline.
The application adapter's chunk planning code and its duplicate tests are
deleted.

Rejected: leave Piper in `src-tauri` and implement the trait there — the
crate's catalogue/profile/driver would still be application code, so an
external host could not use Piper and the "engine owns its plan" guarantee
would be a convention rather than a crate boundary. Rejected: a `piper-rs`
dependency directly in `src-tauri` plus a facade crate — two homes for the
model code.

### Piper voices get a real bundle manifest

The shared `load` guarantee (G11) verifies `manifest.json` with per-file size
and sha256 and distinguishes missing, corrupt and incompatible bundles. A Piper
voice is two files downloaded from HuggingFace with no integrity record. Rather
than declaring G11 inapplicable, a voice directory becomes a bundle:

- `download_voice` writes `manifest.json` (format version 1, model id, file
  list with size and sha256) after both files are in place;
- the application backfills the manifest once for voices installed before this
  change (both files present, manifest absent) before the contract load;
- `piper-engine`'s `load` only verifies and never writes, so the conformance
  rule can test the three failure modes against temporary directories.

Rejected: declaring G11 inapplicable for Piper and running eleven rules — the
contract would then mean different things per engine, and the downloaded voice
files stay unverified.

### The `ttsd` sidecar stays out

`SynthesizeRequest` returns one `OkSynthesize` with a WAV path; the Python
engine synthesizes the whole text and writes a single file. Progressive
emission (G4) would need a streaming response mode in the protocol and in both
the Python engine and the Rust driver, plus a decision on a bundle-less
`load`. That is a separate change; until then the sidecar keeps its
application-level adapter. A later compile-time flag or removal is a separate
product decision.

## Risks

- The application's Piper first load after the upgrade hashes ~60 MB once to
  backfill the manifest (~0.2 s on a warm cache). Measured as acceptable
  against the ~1 s voice load it already pays.
- Moving the chunk driver changes the code path that writes Piper WAVs; the
  existing chunked-planning tests move with it, and the WAV/timestamp
  behaviour is covered by the application's synthesis tests.
