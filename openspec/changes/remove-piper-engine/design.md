## Context

Piper is wired into RuVox as the always-available in-process fallback: `EngineKind::Piper`, a `piper-engine` path dependency in `src-tauri` and the benchmark crate, a workspace member, voice download IPC, a Settings/model-dialog row, a dictionary scope, packaging environment for `espeak-ng`, and 15 OpenSpec capabilities that mention its behavior. The original promise — a working engine with no download — does not hold: voices are fetched from release URLs. The deterministic quality run gives Piper `signal = 36/100` against 66–73 for the other engines, and `piper-rs` pulls `espeak-rs-sys` into the build.

This change is implemented on a dedicated branch from fresh `origin/main` so the model-dialog work in `feat/quality-metrics-ui` stays separate.

## Goals / Non-Goals

**Goals:**

- Remove Piper from every user-visible engine selection path and from the default build graph.
- Keep existing history entries and their audio files intact and playable.
- Give persisted `engine: "piper"` configurations a deterministic, non-destructive fallback.
- Keep the repository history and source of `piper-engine` available without compiling it.
- Keep the quality benchmark and generated UI summary consistent with the remaining engines.

**Non-Goals:**

- Delete user voice files or history audio.
- Replace Piper with a new offline engine.
- Change quality/speed scoring for TeraTTSv2, GigaEdge or Silero Native.
- Touch the concurrent model-dialog/metrics branch.

## Decisions

1. **Keep `piper-engine/` as an unbuilt standalone crate.**
   Remove it from the workspace `members` and from the `src-tauri` and benchmark path dependencies. Keeping the directory preserves the implementation for reference and possible future revival; removing the dependency edges is what actually saves build time. Rejected: deleting the crate outright — destructive and unnecessary for the build goal.

2. **Treat `piper` as a legacy value, not an engine.**
   The Rust `EngineKind` keeps the variant only for deserializing old entries/config and for display names; availability, selection and synthesis paths no longer accept it. A persisted `engine: "piper"` is coerced on load and surfaced through the existing one-shot alert pattern. Rejected: rewriting history entries — destructive and risks breaking existing audio references.

3. **Fallback order becomes `teratts → gigaedge → silero_native`, with `silero` only in debug/dev.**
   `ttsd` Silero is appended last only when the debug/dev toolchain is present; release builds do not ship `ttsd`, so they never select it. A fresh install must download one bundle; no engine works fully offline. Rejected: keeping Piper as fallback — it still needs a downloaded voice and has the worst signal score. Rejected: no fallback — the Settings form requires a selectable value.

4. **Remove Piper from benchmark measurements and regenerate the UI summary.**
   The benchmark crate drops the Piper adapter, corpus row and committed voice data; `score`/`generate` produce a summary with four→three engines, and the model dialog loses the Piper row and its note. Rejected: keeping Piper as a benchmark baseline — the product no longer exposes the engine, so the dialog would advertise an unavailable option.

5. **Drop Piper-only runtime packaging.**
   Remove `PIPER_ESPEAKNG_DATA_DIRECTORY`, `espeak-ng-data` staging and the `piper-rs`/espeak build inputs from flake/CI/justfile. Rejected: leaving the environment in place — dead configuration invites regression tests that no longer describe shipped behavior.

6. **Prompt decline opens the model inventory.**
   The first-run prompt's secondary action closes the dialog and opens Settings with the «Модели и голоса» dialog, where TeraTTSv2 or Silero Native can be downloaded. No config value is changed by the decline; the prompt reappears on the next launch while the bundle is missing. Rejected: staying on Piper — the engine no longer exists. Rejected: continuing with no engine — the user would have no visible path forward.


## Risks / Trade-offs

- **Fresh offline install has no usable engine** → onboarding must state that one bundle download is required; the download prompt is the only path forward.
- **Users with `engine: "piper"` are silently moved** → reuse the existing coercion alert so the change is visible once, without overwriting the saved preference on every launch.
- **Historical entries reference `piper` as their engine id** → display helpers and storage parsing must still recognize the id; synthesis must never select it.
- **Removing a workspace member alone does not reduce build time** → verify with `cargo metadata` that neither `src-tauri` nor the benchmark crate references `piper-engine`.
- **CI timing budgets and per-engine test matrices change** → update workflows and budgets in the same branch, then confirm the green pipeline before merge.

## Migration Plan

1. Rust: drop the dependency and workspace member, remove the TTS adapter/download/commands, keep legacy deserialization and display support, update availability and fallback.
2. Frontend: remove Piper from selectors, settings, dictionary scopes and i18n; keep legacy display names for old entries.
3. Tooling: update flake/nix/CI/justfile/deny config; regenerate Cargo.lock and the benchmark summary.
4. Specs and docs: apply the deltas in `specs/`, update `docs/user-guide.md` and README where needed; archive the change so main specs reflect the removal.
5. Verify `cargo metadata`, `just test`, `just lint`, then run the manual onboarding pass with a clean data directory. Rollback is a revert of the merge commit; no data migration is applied to user directories.

## Open Questions

- None blocking. The fallback order and legacy-id handling above are the decisions to confirm during proposal review.
