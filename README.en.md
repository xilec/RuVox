# <img src="docs/images/logo.svg" width="40" align="top" alt=""/> RuVox

[Русская версия](./README.md)

[![CI](https://github.com/xilec/RuVox/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/xilec/RuVox/actions/workflows/ci.yml)
![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-green)

A desktop application for fast narration of Russian-language texts and articles — locally, with no GPU and no cloud. For cases where quickly understanding the content matters more than the beauty of the generated speech — technical articles being a typical example.

The job to be done: temporarily and partially take the load off the eyes. Over a workday — and after it — they are already strained by reading: work texts, social feeds, news. RuVox lets you listen to long texts and articles instead of reading them — fast, in full, locally; and when something is hard to catch by ear, the original is right there with the current word highlighted.

Modern heavy TTS models, as a rule, natively read numbers, links, and English text properly, but they require a powerful GPU and synthesize noticeably slower. Fast lightweight engines (Silero, Piper) are the opposite: instant and undemanding, but they cannot read `getUserData()` or `/api/v2/users`. When a lightweight engine meets such a fragment, the options are obvious:

- just skip it — but important information may be lost along with it;
- imitate the pronunciation — voice the fragment approximately, the way it would sound in a competent reading.

RuVox takes the second path: normalization is a compensating layer that rewrites English terms, abbreviations, code, numbers, and URLs into a sounding Russian form, so the lightweight engine reads the text in full. `getUserData()` → «гет юзер дата», `API` → «эй пи ай», `/api/v2/users` — as a path, not letter by letter. The pronunciation remains approximate — a deliberate trade-off: instead of beautiful speech and powerful hardware, RuVox gives you speed of comprehension and a light resource footprint.

Narration is performed by one of five TTS engines: [TeraTTSv2](https://huggingface.co/TeraSpace/TeraTTSv2) (in-process on ONNX Runtime, the [`teratts`](teratts/) crate, 44.1 kHz; the default — reads Russian prose, English terms, identifiers and code blocks with the selected voice, while URLs and email stay Russian; ~410 MB bundle downloaded on demand), [GigaEdge TTS](https://huggingface.co/ai-sage/GigaEdge-Models) (in-process on ONNX Runtime, the [`gigaedge`](gigaedge/) crate, 24 kHz, two voices; a ~220 MB bundle), Silero TTS v5 in-process on ONNX Runtime (the [`silero-native`](silero-native/) crate; faster and lighter — a ~230 MB bundle, English read through normalization), [Piper](https://github.com/rhasspy/piper) (in-process via the [`piper-engine`](piper-engine/) crate, the lightest fallback — a ~63 MB voice downloaded on the first synthesis), or, optionally, [Silero TTS](https://github.com/snakers4/silero-models) out-of-process via the `ttsd` Python sidecar (kept as a fallback).

All synthesis runs locally on your machine — no cloud TTS, nothing is sent anywhere. The network is only used to download voice models on demand, check for app updates, and import text by URL.

![RuVox screenshot](docs/images/screenshot.png)

Step-by-step guide to the interface, settings and hotkeys: [docs/user-guide.md](docs/user-guide.md) (in Russian).

Voice samples of all three engines reading the same text are on the [project page](https://xilec.github.io/RuVox/).

## Installation

Ready-made builds are published on [Releases](https://github.com/xilec/RuVox/releases):

| Platform | Package | Notes |
|----------|---------|-------|
| Windows 10 22H2+ / 11 (x86_64) | `*-setup.exe` | NSIS installer; WebView2, mpv and ONNX Runtime are bundled; in-app auto-updates |
| Debian / Ubuntu | `*.deb` | `sudo dpkg -i ./ruvox_*.deb`; the system `mpv` is installed automatically as a dependency; updates with the system |
| Any Linux distribution | `*.AppImage` | runs directly (requires FUSE; where it is unavailable, use `--appimage-extract-and-run`); mpv is bundled; in-app auto-updates |

The default engine's model is downloaded once on demand: on first launch RuVox offers the TeraTTSv2 bundle (~410 MB), and declining is not persisted — the session runs on Piper and the offer returns on the next launch. The Silero Native (~230 MB) and GigaEdge TTS (~220 MB) bundles are downloaded from Settings → Engine and voice → Models and voices → Open.

## Stack

| Layer | Technology |
|-------|------------|
| Shell | [Tauri 2](https://tauri.app/) (Rust + native webview) |
| Frontend | React 18 + TypeScript 5 + [Mantine 8](https://mantine.dev/) |
| Backend | Rust (normalization pipeline, storage, TTS manager) |
| TTS | TeraTTSv2 (in-process, ONNX Runtime, [`teratts`](teratts/) crate, 44.1 kHz, default); GigaEdge TTS (in-process, ONNX Runtime, [`gigaedge`](gigaedge/) crate, 24 kHz, two voices); native Silero v5 (in-process, ONNX Runtime, [`silero-native`](silero-native/) crate, faster and lighter); Piper (in-process, `piper-engine` + `onnxruntime`, fallback; ~63 MB voice on demand); Silero via `ttsd` (optional Python 3.12 subprocess, fallback) |
| Audio | `tauri-plugin-mpv` (libmpv with `scaletempo2`) |

## Features

- **TeraTTSv2 by default** — reads Russian prose, English terms and code more naturally; its ~410 MB bundle is downloaded once and offered on first launch. Faster and lighter is Silero Native (~230 MB, from Settings), an alternative voice is GigaEdge TTS (~220 MB, two voices); Piper needs no download at all.
- **Cross-checking with the text** — synchronous highlighting of the word being read: a fragment that is hard to catch by ear can be instantly verified against the original.
- **[Normalization](#normalization)** — English (camelCase / snake_case), abbreviations, numbers, dates, URLs, email, code.
- **English reading** — a Settings choice: «Авто» / Auto (whatever the engine can do), «Нативно» / Native (the engine's English voice) or «По-русски» / In Russian (transliteration); on an engine without an English voice, «Нативно» reads in Russian and the choice is kept.
- **Pronunciation dictionary** — a replacement for words the engine reads wrong: `IPv6` → «айпи ви шесть». The source word is one token in Latin or Russian Cyrillic (`замок`), matched by exact form and case-insensitively; a Russian entry can also list additional forms (`замка`, `замке`) that share its pronunciation. A hyphen is allowed inside the word (`UTF-8`, `e-mail`), and such an entry matches the whole word and wins over entries for its parts. The dictionary has a global collection plus per-engine collections: the global one applies everywhere, an engine collection applies only to that engine and wins on the same source word. Edited in Settings or added with the «В словарь» / Add to dictionary button in the preview dialog; applies to prose, code and URLs, and to code blocks when the pipeline narrates them; and is stored in a hand-editable TOML file. The stress is set by a `+` before the vowel: `Москв+а` (engines with stress support only).
- **Markdown + HTML** — rendered and narrated while preserving meaning; the source format is detected automatically.
- **Import from files and URLs** — «Файл…» / File, «Файл с кодировкой…» / File with encoding, «По ссылке…» / From URL, plus drag-and-drop of `.txt`/`.md`/`.html` files and links onto the window; the encoding (UTF-8, CP1251, KOI8-R, and others) is auto-detected with a manual override.
- **Mermaid diagrams** — visualized in the UI; replaced with a «Тут мермэйд диаграмма» marker for TTS.
- **Preview dialog** — preview the normalized text before synthesis.
- **Audio export** — «Сохранить аудио как…» / Save audio as… in the queue context menu: WAV or Ogg Opus.
- **Recording parameters** — in the queue context menu and on double-click: which engine, voice, and settings produced a recording.
- **Playback speed** — up to 3×, persisted across restarts.
- **System tray** — close-to-tray, background mode.
- **Notifications** — when a recording is ready and on errors (can be disabled in Settings).
- **Localization** — Russian and English UI, switched in Settings.
- **Auto-updates** — the Windows installer and the AppImage check for and apply updates themselves, with signature verification.

## Normalization

Fast lightweight engines can only read plain Russian text: English words, code, and special symbols cannot be pronounced as-is — and skipping fragments means losing meaning. So before narration, RuVox rewrites the text to sound natural:

- code identifiers: `getUserData` → «гет юзер дата», `user_id` → «юзер ай ди»;
- abbreviations: `HTTP` → «эйч ти ти пи», `API` → «эй пи ай»;
- numbers, versions and dates: `v1.2.3` → «один точка два точка три», `2024-05-12` → «двенадцатое мая две тысячи двадцать четвёртого года»;
- URLs and email: `user@example.com` → «юзер собака экзампл точка ком»;
- operators and symbols: `!=` → «не равно», `===` → «строго равно», `->` → «стрелка», `α` → «альфа»;
- code blocks: replaced by default with a sentence like «далее следует пример кода на пайтон» ("next is a code sample in Python"); in the «Читать полностью» / Read fully mode TeraTTSv2 and Piper read the block themselves, while Silero narrates it in full with identifiers and operators spelled out; a mermaid diagram is always replaced with the phrase «Тут мермэйд диаграмма».

The preview dialog (opens when you add text) shows the result before synthesis: the source on the left, what will actually be spoken on the right.

### Steering it

- **Source format** in the preview dialog: «Авто» / Auto, «Обычный текст» / Plain, «Markdown», or «HTML». «Auto» is the default — RuVox detects the format itself: readable text is extracted from HTML, and Markdown markup (headings, lists, code blocks) is processed by meaning instead of being read symbol by symbol. HTML markup is detected only when the text both starts and ends with a tag — so a pasted changelog and technical prose with angle brackets (`Vec<T>`, `<type>(<module>): <desc>`) stay plain text or Markdown. If detection gets it wrong, pick the format manually.
- **Code block narration** in Settings: «Кратко» / Brief (the default) replaces a code block with a "далее следует пример кода на <язык>" sentence; «Читать полностью» / Read fully hands the block to the engine: TeraTTSv2 and Piper read the code themselves, Silero narrates it in full with identifiers, operators and brackets normalized. The setting applies immediately, without restarting the app.

## Requirements

- **OS:** Windows 10 22H2+ / 11 (x86_64) or Linux (X11 or Wayland; Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch).
- **Nix** (for building from source on Linux): recommended — the entire toolchain (Rust, Node, Python, Tauri deps) is built from `flake.nix` (dev shell lives in `nix/devshell.nix`).
- **Without Nix** (building from source on Linux): a distribution that ships `webkit2gtk-4.1` (Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch). Detailed step-by-step build guide: [docs/install.md](docs/install.md). Python 3.12 + `uv` are only required for the Python Silero engine (the `ttsd` sidecar) — TeraTTSv2, GigaEdge TTS (Rust/ONNX), Piper and the native Silero engine need neither.

## Dev environment

```bash
# Interactive shell
nix develop
pnpm install
pnpm tauri dev

# Or run a single command without entering the shell
nix develop -c pnpm install
nix develop -c pnpm tauri dev
```

All commands in the docs assume execution inside `nix develop` (or via `nix develop -c ...`).

## Production build

```bash
# Default (slim) — TeraTTSv2 + Piper + native Silero, no Python/torch in the closure.
nix build .#ruvox
./result/bin/ruvox

# Opt-in (full) — additionally bundles the ttsd sidecar, so the Python
# Silero engine is also available.
nix build .#ruvox-with-silero
./result/bin/ruvox
```

Both variants build the Tauri release binary and wrap it via `wrapProgram` (runtime `LD_LIBRARY_PATH` + `GIO_EXTRA_MODULES`) with `mpv` in `PATH`. `.#ruvox-with-silero` additionally puts the `ttsd` (Silero Python subprocess) binary in `PATH`; `.#ruvox` does not, and the Settings dialog greys the Python Silero engine out at runtime. TeraTTSv2, GigaEdge TTS and the native Silero engine work in both variants: their ONNX bundles — ~410 MB for TeraTTSv2 (the default engine, offered on first launch), ~220 MB for GigaEdge TTS and ~230 MB for Silero Native — are downloaded on demand from Settings → Engine and voice → Models and voices.

The Windows installer and the Linux packages (`.deb`, `.AppImage`) are built in CI on a `v*` tag push (see [.github/workflows/release.yml](.github/workflows/release.yml)).

> **First `nix build` run:** the `frontend` derivation uses `pnpm.fetchDeps` with `lib.fakeHash` — Nix will fail with a hash mismatch and print the real hash; substitute it into `flake.nix` and re-run the build. This is the standard pnpm2nix procedure.

## Tests

All commands below run inside `nix develop` (or via `nix develop -c ...`).

```bash
just lint                                                       # all static checks (fmt, clippy, cargo-deny, eslint, knip, tsc, ruff)
just test                                                       # all tests (Rust + TypeScript + Python)
pnpm typecheck                                                  # TypeScript
pnpm test:unit                                                  # TS unit tests
cargo test --manifest-path src-tauri/Cargo.toml                 # Rust (incl. pipeline golden tests)
cargo test --manifest-path src-tauri/Cargo.toml --test golden   # golden tests only
cargo test --manifest-path silero-native/Cargo.toml             # native Silero engine (bundle-gated tests skip without SILERO_NATIVE_BUNDLE)
cargo test --manifest-path teratts/Cargo.toml                   # TeraTTSv2 engine (bundle-gated tests skip without TERATTS_BUNDLE)
cargo test --manifest-path gigaedge/Cargo.toml                  # GigaEdge TTS engine (bundle-gated tests skip without GIGAEDGE_BUNDLE)
cd ttsd && uv run python -m pytest                              # Python subprocess
```

## Documentation

| File | Description |
|------|-------------|
| [docs/user-guide.md](docs/user-guide.md) | User guide (Russian): first launch, queue, playback, settings, dictionary, tray, hotkeys |
| [docs/index.md](docs/index.md) | Documentation index: architecture, behavior specs, development process |
| [AGENTS.md](AGENTS.md) | Development rules, project structure, conventions |
| [docs/install.md](docs/install.md) | Building from source on Linux without Nix (Ubuntu 24.04+) |
| [docs/development.md](docs/development.md) | Dev environment, commands, debugging |
| [docs/contributing.md](docs/contributing.md) | Contributing: dictionaries, commit and style rules |
| [silero-native/](silero-native/) | Native Silero v5 engine crate (ONNX Runtime): architecture, bundle export, parity tests |
| [teratts/](teratts/) | TeraTTSv2 engine crate (ONNX Runtime, 44.1 kHz): bundle export, versioning and update procedure, licenses |
| [gigaedge/](gigaedge/) | GigaEdge TTS engine crate (ONNX Runtime, 24 kHz): text and acoustic stage port, bundle export, licenses |
| [openspec/specs/](openspec/specs/) | Behavior specs (OpenSpec): IPC, storage, pipeline, UI, playback |
| [CHANGELOG.md](CHANGELOG.md) | Change history |

## License

Application code is GPL-3.0 — see [LICENSE.md](LICENSE.md).

> **Important:** the Silero Native voice model is distributed under the CC BY-NC-SA 4.0 license and may be used for non-commercial purposes only. See [silero-native/NOTICE](silero-native/NOTICE) for details. For use without license restrictions, choose the Piper engine — both Piper itself and its voice models are MIT-licensed.

> **TeraTTSv2:** the model is distributed under the TeraTTSv2 Model License (Open RAIL-M with a commercial attribution condition) and the BigScience Open RAIL-M License; commercial use is allowed when the attribution condition is met. Public use must carry the attribution "Text-to-speech powered by TeraTTSv2 by TeraSpace" with a link to the [model](https://huggingface.co/TeraSpace/TeraTTSv2). See [teratts/NOTICE](teratts/NOTICE) for details.

> **GigaEdge TTS:** the model is distributed under MIT (the voice graphs), the first BERT layer under Apache-2.0 and the `ё` dictionary under CC BY-SA 4.0; the license texts ship in the bundle. Public use must carry the attribution "Text-to-speech powered by GigaEdge TTS by Giga" with a link to the [model](https://huggingface.co/ai-sage/GigaEdge-Models). See [gigaedge/NOTICE](gigaedge/NOTICE) for details.
