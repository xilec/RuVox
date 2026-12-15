## Context

The E2E path is a manually started local suite: Node runners drive headless
Chrome over CDP, the real Tauri backend through a loopback HTTP bridge, and real
frontend code through Vite. The runner used to require the caller to launch and
stop every service and produced manifests without captions; the gallery was a
simple renderer. Rust bridge arguments were parsed mostly with `unwrap_or(false)`
and a few camelCase-only lookups.

## Goals / Non-Goals

**Goals:**
- Make a full local run one command with deterministic service ownership and
  clean artifacts.
- Make the bridge reject malformed arguments instead of silently choosing a
  default, while keeping the frontend's wire names working.
- Make every gallery entry traceable to a validated screenshot and human
  caption.
- Keep the production build and release behavior untouched.

**Non-Goals:**
- CI integration, Windows/macOS runners, or parallel scenario execution.
- Replacing Chrome-CDP with WebKitGTK, mpv or a nested compositor.
- Filling the remaining user-guide coverage gaps (native pickers, tray, mpv
  playback).

## Decisions

- **Strict boolean parser.** `bool_arg` returns `Result<bool, CommandError>`;
  only "absent", `null` and a JSON boolean are accepted. A string/number error
  names the offending argument. This replaces silent `false` coercion.
  *Rejected:* keeping the default and documenting it — the bridge exists to
  catch real contract mismatches, and a wrong type is exactly such a mismatch.
- **Aliases are explicit per command.** `set_entry_display_mode` uses
  `aliased_arg(&["displayMode", "display_mode"])`; we did not add a global
  snake/camel-case fallback because it would hide future naming drift.
- **One production emitter.** The supervisor emitter is constructed by
  `event_emitter(app)`, with the feature-gated recorder inside. The bridge test
  calls that function, so the tap cannot drift from the real emission path.
- **Manifest is the source of truth.** The runner adds `title`/`description` to
  the scenario manifest and every step. The gallery fails hard if a caption,
  screenshot file name, file or sha256 is missing/mismatched; stale artifacts
  cannot masquerade as evidence.
- **Gallery scripts are generated together.** `renderGallery({ root })` writes
  `index.html` and `llm.md` from the same validated scenario list. The CLI stays
  a thin wrapper around `renderGallery(defaultArtifactsRoot())`.
- **Runner owns services.** Each scenario uses `Services` to launch Xvfb (waits
  for the X socket), Vite, headless Chrome and the bridge-enabled app, then
  stops everything with SIGTERM → SIGKILL. Xvfb gets a minimal environment and
  its own display; Chrome uses a scratch profile. `run-all.mjs` builds once and
  passes `E2E_APP_BIN` to child scenarios. Chrome runs with a scratch
  `HOME`/`XDG_*` tree and a short `TMPDIR` under the system temp: it never
  touches the user's Chromium/NSS profile, and its process-singleton socket
  stays under the Linux path limit.
- **Chromium screenshots stay.** Headless Chrome over CDP is fast and isolates
  cursor/focus/clipboard; the tradeoff is that screenshots are Chromium
  rendering of the real frontend, not WebKitGTK/mpv captures. Nested Niri was
  rejected after checking its headless test backend (no render) and winit
  backend (visible host window).
- **Modal scroll lock and Settings readiness.** A fresh data root shows the
  Mantine first-run prompt, whose `react-remove-scroll` listener cancels wheel
  events on the whole page; scenarios that scroll dismiss it through the shared
  `dismissFirstRunPrompt` helper. The Settings dialog marks the form with
  `data-settings-loaded` after its asynchronous config load, so a reopened
  dialog is not read or edited while defaults are still in flight.
- **Preview assertions follow the active engine profile.** The default TeraTTS
  engine reads Latin natively, so `API` stays Latin while `IPv6` is still
  normalized; the use-case check asserts UI/backend agreement without assuming
  every abbreviation is spelled out.
- **Preview path semantics.** `preview_root()` returns the already-resolved
  `<data>/preview`; consumers use `state.preview_dir` directly. Adding another
  `preview` produced `<data>/preview/preview`.

## Risks / Trade-offs

- [Gallery fails on old manifests without captions] → run `just e2e` to
  regenerate the artifact root; the failure message names the missing field.
- [Bridge strictness breaks a caller that sent a bad type] → that is the intended
  signal; tests pin both the accepted aliases and the typed error.
- [Xvfb/Chrome still share session D-Bus/audio] → documented as a limit; tests
  that would depend on those services remain gaps.
- [Rust E2E tests can need a display/toolchain] → live run uses the same
  `nix develop` environment; Node unit tests remain CI-safe.

## Migration Plan

1. Implement bridge/emitter changes and tests.
2. Update runners/manifests/gallery and unit tests.
3. Run `cargo fmt`, Rust tests with `e2e-bridge`, Node tests, then `just e2e`.
4. Update docs/coverage and archive this change once the live run passes.

Rollback is a normal revert of the branch; no data migration is involved.

## Open Questions

- None for this change. Wiring the live suite into CI is intentionally deferred
  to a separately approved issue.
