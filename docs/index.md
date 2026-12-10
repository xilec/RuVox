# RuVox

**RuVox** is a desktop application for fast narration of Russian-language texts and articles with local TTS engines: TeraTTSv2 on ONNX Runtime (the `teratts` crate, 44.1 kHz, default), native Silero v5 on ONNX Runtime (the `silero-native` crate, faster and lighter alternative), Piper (fallback, a ~63 MB voice downloaded on demand), or Silero via the Python `ttsd` sidecar (fallback). The goal is quick comprehension: the listener takes the load off eyes strained by a day of reading and consumes medium-to-large texts by ear, where understanding the content matters more than the beauty of the generated speech (technical articles are a typical example). To get there with fast lightweight engines — which cannot read English terms, code, numbers, or URLs — the normalization pipeline rewrites those fragments into sounding Russian before synthesis, imitating a competent reading instead of skipping them.

## Problem → Solution

Modern heavy TTS models read this material natively but need a powerful GPU and synthesize noticeably slower. Fast lightweight engines — RuVox's domain — cannot correctly pronounce:
- English words and IT terms (`feature` → silence or distortion)
- Abbreviations (`API`, `HTTP`, `JSON`)
- URLs, emails, IP addresses, paths
- Code identifiers (`getUserData`, `my_variable`)
- Special characters and operators (`->`, `>=`, `!=`)

Skipping such fragments drops information, so the pipeline imitates a competent reading instead:

```
"Вызови getUserData() через API" → "Вызови гет юзер дата через эй пи ай"
```

## Features

- **Adding text** — paste, drag a `.txt`/`.md`/`.html` file or a link onto the window, or use the split Add button («Файл…», «Файл с кодировкой…», «По ссылке…»); encoding is auto-detected (BOM, UTF-8, CP1251/KOI8-R/CP866, …) with a manual override.
- **Preview dialog** — a separate floating window shows the original and normalized version side-by-side before synthesis; the source format selector (auto / plain / Markdown / HTML) lives there, and the original can be edited before synthesis.
- **Queue** — status badges for `ready` / `playing` / `cancelled`; active cards show «В очереди» or «Синтез… M:SS» with an inline cancel, and failed cards show a red failure block with the stored reason or a generic message. The context menu regenerates audio, exports it («Сохранить аудио как…»: WAV / Ogg Opus) and shows the parameters each recording was made with (also on double-click).
- **Word highlight** — synchronized highlighting of the word being read in every display mode (plain, Markdown, HTML), via binary search over `WordTimestamp`.
- **Code block modes** — «Кратко» (default) replaces fenced code blocks with a marker sentence; «Читать полностью» hands them to the engine (TeraTTSv2 and Piper read the code themselves, Silero narrates it in full); switched in Settings, applies live.
- **Mermaid** — diagrams render in the UI; for TTS they are replaced with the marker "тут мермэйд диаграмма".
- **Playback** — mpv-based player with speed up to 3.0×, persisted across restarts.
- **Localization** — Russian and English UI, selected in Settings.
- **System tray** — close-to-tray, warm mpv re-init when the window is shown.
- **Auto-updates** — the Windows installer and the Linux AppImage check GitHub Releases and self-update with signature verification.

### User documentation

- [User guide](user-guide.md) — first launch, adding text, preview, queue, playback, settings, dictionary, tray, hotkeys, troubleshooting (in Russian).

## Stack

| Layer | Technology |
|------|------------|
| Shell | [Tauri 2](https://tauri.app/) (Rust + native webview) |
| Frontend | React 18 + TypeScript 5 + [Mantine 8](https://mantine.dev/) |
| Backend | Rust (normalization pipeline, storage, TTS manager, player wrapper) |
| TTS | TeraTTSv2 (in-process, ONNX Runtime, `teratts` crate, 44.1 kHz, default); native Silero v5 (in-process, ONNX Runtime, `silero-native` crate, faster and lighter alternative); GigaEdge TTS (in-process, ONNX Runtime, `gigaedge` crate, 24 kHz, two voices); Piper (in-process, `piper-engine`, fallback; ~63 MB voice on demand); Silero via Python 3.12 subprocess `ttsd` (fallback) |
| Audio | [`tauri-plugin-mpv`](https://crates.io/crates/tauri-plugin-mpv) (libmpv with `scaletempo2`) |
| Build environment | Nix (`flake.nix`; dev shell in `nix/devshell.nix`) |

## Documentation

### Architecture and history

- [CHANGELOG.md](../CHANGELOG.md) — version chronology.
- [openspec/changes/archive/](../openspec/changes/archive/) — archived change proposals (the audit history of behavior changes).

### Behavior specs (OpenSpec)

Current behavior is specified in [openspec/specs/](../openspec/specs/) — the single source of truth:

- **Backend:** `text-pipeline`, `position-mapping`, `text-import`, `storage`, `ipc-commands`, `ttsd-protocol`, `silero-native-engine`, `teratts-engine`, `model-bundles`, `logging`
- **Frontend / UX:** `ui`, `preview-dialog`, `queue-lifecycle`, `playback`, `text-display`, `word-highlight`, `tray`, `html-ingestion`, `viewer-copy-actions`, `auto-update`
- **Packaging / runtime:** `windows-installer`, `linux-runtime`, `windows-runtime`

### Development

- [Development](development.md) — environment, commands, debugging.
- [Contributing](contributing.md) — how to add a term to the dictionary, commit and style rules.
- [Model bundles](model-bundles.md) — channel files, release procedure, and local update testing.

## License

GPL-3.0 — see [LICENSE.md](../LICENSE.md).
