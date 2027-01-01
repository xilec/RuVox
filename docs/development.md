# Development

Guide to setting up the environment and working on RuVox.

## Requirements

- **Linux** (X11 or Wayland). macOS/Windows are not supported.
- **Nix** (recommended) — provides a fully reproducible environment: Rust toolchain, Node, pnpm, Python 3.12, uv, libmpv, webkit2gtk, and Tauri's system libraries.
- **Without Nix** — you'll have to manually install Rust stable + Node 20 + Python 3.12 + system deps (see `buildInputs` in `nix/devshell.nix`: `webkitgtk_4_1`, `libsoup_3`, `gtk3`, `libmpv`, `pipewire`/`pulseaudio`, `libappindicator-gtk3`, `librsvg`, `pkg-config`).

## Environment

```bash
# Interactive shell
nix develop
pnpm install
pnpm tauri dev

# Or run a single command without entering the shell
nix develop -c pnpm install
nix develop -c pnpm tauri dev
```

> **Important:** all commands (`cargo`, `pnpm`, `uv`, `tauri`, `ruff`, `pytest`) are only available inside `nix develop`. Don't run commands from an "already open" `nix develop` session after editing `nix/devshell.nix` — `shellHook` (including `XDG_DATA_DIRS`, `GIO_EXTRA_MODULES`, `WEBKIT_DISABLE_DMABUF_RENDERER`) is only executed when entering the shell. Each `nix develop -c "..."` forks a fresh subshell and gets the up-to-date env.

## Project structure

```
/
├── src/                    # React + TypeScript frontend (Vite + Mantine 8)
│   ├── components/         # AppShell, QueueList, Player, TextViewer, icons
│   ├── dialogs/            # PreviewDialog (FF 1.1), Settings
│   ├── lib/                # tauri.ts (typed wrappers), markdown, html, mermaid, wordHighlight, errors
│   └── stores/             # Zustand store selectedEntry
├── src-tauri/              # Rust backend
│   ├── src/
│   │   ├── pipeline.rs     # Re-export of the tts-normalize pipeline
│   │   ├── storage/        # JSON history + audio files (schema in storage/schema.rs)
│   │   ├── tts/            # TTS engines: teratts, gigaedge, silero_native, ttsd subprocess manager
│   │   ├── player/         # tauri-plugin-mpv wrapper (ensure_mpv_alive, seek-suppress)
│   │   ├── commands/       # Tauri commands (#[tauri::command])
│   │   ├── tray/           # System tray (close-to-tray, "Выход")
│   │   ├── state.rs        # AppState
│   │   └── lib.rs          # Tauri::Builder entry point
│   └── tests/
│       ├── fixtures/pipeline/          # Golden corpus; <profile>/ pins a profile
│       ├── fixtures/transliteration/   # dictionary_baseline.csv + inflected_forms.csv
│       ├── golden.rs                   # Golden integration test (profile-aware)
│       ├── golden_profiles.rs          # Corpus classifier per text profile
│       ├── span_invariants.rs          # Span invariants across the corpus
│       ├── dictionary_baseline.rs      # Vocabulary snapshot (UPDATE_BASELINE=1)
│       └── inflected_forms.rs          # Curated inflected-form readings
├── ttsd/                   # Python subprocess (Silero TTS sidecar)
│   ├── pyproject.toml
│   └── ttsd/
│       ├── silero.py       # SileroEngine: load, synthesize
│       ├── timestamps.py   # Word timestamp estimation
│       ├── protocol.py     # Request/response types
│       └── main.py         # Main stdin→stdout JSON loop
├── silero-native/          # Native Silero v5 engine (ONNX Runtime, no Python)
├── teratts/                # TeraTTSv2 engine (ONNX Runtime, 44.1 kHz) + bundle exporter
├── gigaedge/               # GigaEdge TTS engine (ONNX Runtime, 24 kHz) + bundle exporter
├── tts-contract/           # Shared text contract: profile types + chunker (data only)
├── tts-engine/             # Shared engine contract: StreamingEngine trait, runtime types, conformance
├── tts-normalize/          # Normalization pipeline, user dictionary, reference profile
├── tts-audit/              # Normalization-audit probe (engine profiles, no Tauri app)
├── Cargo.toml              # Cargo workspace root: app + engine/text crates, one lockfile
├── docs/                   # Documentation (this directory)
├── scripts/                # Utilities (launch-prod, rebuild_prod)
├── nix/
│   └── devshell.nix        # Nix dev environment (Rust + Node + Python + Tauri deps)
└── flake.nix               # Flake (for nix build .#ruvox and nix develop)
```

## Commands

### Run

```bash
nix develop -c pnpm tauri dev               # dev mode with hot reload
nix build .#ruvox && ./result/bin/ruvox     # production binary
```

### Concurrent dev variants

Several test builds can run side by side without touching the main profile.
`scripts/dev-variant.sh <name>` (or `just dev-variant <name>`) starts one:

```bash
nix develop -c just dev-variant feature-a          # auto port from 1440
nix develop -c just dev-variant feature-b 1445     # explicit Vite port
```

Each variant gets:

- its own profile under `tmp/dev-variants/<name>/` — `RUVOX_DATA_DIR`
  (config, history, audio, logs, preview), XDG data/config/state/cache roots
  (WebKit cache included), and a symlink `data/voices` to the main profile's
  model bundles (override with `RUVOX_DEV_VOICES_ROOT`); delete the profile
  directory to reset it;
- its own Vite port (auto-picked from 1440, reused on the next launch, never
  shared with a live variant even from another worktree) and the `devUrl`
  that points Tauri at it;
- a distinct Tauri identifier `com.ruvox.app.dev.<name>` and version
  `<base>-dev.<name>` (shown in Settings), and `RUVOX_DISABLE_UPDATER=1` so
  a variant never updates itself to a release;
- a window title `RuVox — <name> · <branch>` (the branch or worktree name is
  taken from the current checkout, override with `RUVOX_VARIANT_CONTEXT`) and
  ` [<name>]` in the tray tooltip, so parallel sessions can tell their
  instance apart;
- an active log file `RuVox-<name>.log` (archives `RuVox-<name>_<date>.log`)
  inside its own log directory (`RUVOX_VARIANT=<name>`).

A new profile copies the host `config.json` and `user_dictionary.toml` so it
starts with the usual engine/theme/language instead of the first-run prompt
(`RUVOX_DEV_SEED=0` disables the seed). The cargo target directory defaults to
the current worktree's `target`, shared between its variants; set
`CARGO_TARGET_DIR` to give a variant its own build tree.

### Tests

```bash
nix develop -c cargo test --manifest-path src-tauri/Cargo.toml                  # all Rust tests
nix develop -c cargo test --manifest-path tts-contract/Cargo.toml               # shared contract crate
nix develop -c cargo test --manifest-path tts-engine/Cargo.toml                 # engine contract crate (conformance harness)
nix develop -c cargo test --manifest-path tts-normalize/Cargo.toml              # normalization pipeline + dictionary
nix develop -c cargo test --manifest-path tts-audit/Cargo.toml                  # normalization-audit probe
nix develop -c cargo test --manifest-path teratts/Cargo.toml                   # TeraTTSv2 engine (bundle-gated tests skip without TERATTS_BUNDLE)
nix develop -c cargo test --manifest-path gigaedge/Cargo.toml                  # GigaEdge engine (bundle-gated tests skip without GIGAEDGE_BUNDLE)
nix develop -c cargo test --manifest-path src-tauri/Cargo.toml --test golden    # golden tests only
nix develop -c pnpm typecheck                                                   # TypeScript strict
nix develop -c bash -c "cd ttsd && uv run python -m pytest"                     # Python subprocess
```

### Golden fixtures and text profiles

Every `tests/fixtures/pipeline/*.input.txt` has an expected text and a char map.
Shared cases are profile-invariant: they run under every profile listed in
`RUVOX_GOLDEN_PROFILES` (default: all known ones). A case inside
`tests/fixtures/pipeline/<profile>/` pins that profile and runs only there.
Each profile is declared next to its engine's text code — an engine crate, or
an application adapter module for engines without a Rust crate — and the
application registry (`src-tauri/src/tts/profiles.rs`) re-exports them for the
harness.
When a pipeline change alters a shared case under some profile, the classifier
reports the split:

```bash
nix develop -c cargo test --manifest-path src-tauri/Cargo.toml --test golden_profiles -- --ignored --nocapture
```

Move the reported cases into the `<profile>/` folder they belong to; the move
list is reproducible.

### Production build

```bash
nix build .#ruvox
./result/bin/ruvox
```

`.#ruvox` builds the slim Tauri release binary with the in-process ONNX engines, wraps it via `wrapProgram` (runtime `LD_LIBRARY_PATH` + `GIO_EXTRA_MODULES`), and puts `mpv` in `PATH`. The `.#ruvox-with-silero` variant additionally links `ttsd` (the Python Silero subprocess) into `PATH`.

> **First `nix build` run:** the `frontend` derivation uses `pnpm.fetchDeps` with `lib.fakeHash` — Nix will fail with a hash mismatch and print the real hash; substitute it into `flake.nix` and rerun the build. This is the standard pnpm2nix procedure.

## Code rules

### General

- Identifiers and comments are in English. User-facing strings (UI, notifications) are in Russian.
- No emoji in code or commit messages.
- Commit format: `<type>(<module>): <short desc>`, `type ∈ {feat, fix, chore, refactor, docs, test, build}`.
- **Forbidden:** "Co-Authored-By: Claude …" or any mention of Claude in a commit.
- Comments only when **WHY** is non-obvious (a hidden invariant, a workaround for a known bug). Don't comment **WHAT**.

### Rust

- Edition 2024 (MSRV 1.90 for the app crate, 1.85 for the library crates).
- `tracing` for logs, `thiserror` for domain errors, `anyhow::Result` only at boundaries.
- `unwrap` is forbidden in production paths — use `?` + typed errors.
- `cargo fmt` and `cargo clippy` must be clean.

### TypeScript / React

- `strict: true` in tsconfig. No `any` unless absolutely necessary.
- Functional components only. Don't use `React.FC`.
- Hooks-first. No class components.
- Prettier for formatting.

### Mantine 8

- Styling via **CSS Modules** and the `classNames` prop.
- **Forbidden:** `sx`, `createStyles`, `emotion`, any Mantine 6/7 legacy.
- Forms: `@mantine/form` (not react-hook-form, not Formik).
- Notifications: `@mantine/notifications`.
- Hooks: `@mantine/hooks`.
- Modals: `@mantine/modals` (`modals.openConfirmModal`, etc.).

### State

- No Redux. Global state — Zustand or React context. By default — props + `useState`.
- React Query is not needed — Tauri invoke fits well with `useEffect` + `useState`.

### Routing

- No router. Dialogs go through `@mantine/modals` or non-modal floating windows (`react-rnd`, see PreviewDialog).

### Python (ttsd)

- Python 3.12, `uv`-managed.
- Logs to stderr, JSON requests on stdin, JSON responses on stdout.
- `ruff check` and `pytest` must be green.

## Debugging

### Logs

- **Tauri (Rust)** — via `tracing` to the process's stderr. In dev mode they're visible in the terminal where `pnpm tauri dev` is running.
- **ttsd** — Python logs go to stderr → Rust proxies them to `tracing::info!("ttsd: ...")`.
- **Frontend** — webview DevTools (right click → Inspect Element in the application window).

### Webview DevTools

In debug builds Tauri's webview enables DevTools. For prod builds you have to either explicitly allow them in `tauri.conf.json` or build with the `devtools` feature.

### Reading the data directory

Storage lives in two per-user roots on Linux (on Windows both coincide with
`%LOCALAPPDATA%\com.ruvox.app\` — the bundle identifier dir, so the NSIS
uninstaller's "Delete the application data" checkbox can remove it):
- `~/.local/share/ruvox/history.json` — list of `TextEntry`. You can open it manually.
- `~/.local/share/ruvox/audio/{uuid}.opus` — Ogg-Opus audio (32 kbps VOIP, mono). Plays in any modern player (mpv, VLC, browsers, ...).
- `~/.local/share/ruvox/audio/{uuid}.timestamps.json` — word timings.
- `~/.config/ruvox/config.json` — `UIConfig`.

Installs from before 2026-08 keep their files in `~/.cache/ruvox/`; the first
launch of a current build migrates them automatically (issue #222).

See [Storage schema](../openspec/specs/storage/spec.md) for details.

## Workflow

```bash
git checkout -b feat/short-description     # separate branch
# ... edits ...
nix develop -c cargo test ...              # run tests
git commit -m "feat(<module>): <desc>"     # commit
git push -u origin feat/short-description  # push (after approval)
```

New features and fixes follow the standard feature-branch flow.

### Git hooks (lefthook)

`lefthook install` runs from the devshell `shellHook`. Fast checks (fmt, ruff) gate the commit; heavy checks (clippy, typecheck, eslint, knip) gate the push.

Known upstream quirk: lefthook v2 computes pre-push files via `git diff HEAD @{push}`, and on the **first push of a branch** (no upstream yet) falls back to diffing against the *local* branch named by `origin/HEAD` — i.e. local `main`. If local `main` is absent (deleted, or checked out in another worktree/clone), every pre-push hook exits 128 and the push is rejected. The devshell `shellHook` keeps a local `main` ref around as a workaround — if you ever run the hooks outside `nix develop` and hit `fatal: ambiguous argument 'main'`, create it manually: `git branch --no-track main origin/main`. Do **not** "fix" this with `--no-verify`.

