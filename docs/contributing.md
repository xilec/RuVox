# Contributing

Guide to contributing to RuVox.

## Language

Development happens in English: write issues, PRs, and commit messages in English
(this also feeds the generated release-notes draft, see
[Release notes & CHANGELOG](#release-notes--changelog)). The user-facing `README.md`
is Russian with an English mirror (`README.en.md`); the repository short
description is Russian. Full policy: [Repository language policy](../AGENTS.md#repository-language-policy).

## Ways to help

1. **Extending dictionaries** — adding IT terms, abbreviations, operators.
2. **Fixing pronunciation** — correcting existing transliterations.
3. **Bug reports** — concrete failures with a minimal reproduction.
4. **New features** — discuss via an issue first, then send a PR.
5. **Documentation** — improving descriptions, keeping them up to date after changes.

## Extending dictionaries

The normalization pipeline lives in `tts-normalize/src/pipeline/normalizers/`. Each normalizer is a separate Rust file with its own substitution table. A golden test is **required** when extending a dictionary.

### Adding an IT term

**1. File:** `tts-normalize/src/pipeline/normalizers/english.rs`

An entry is a pronunciation fix, not a translation, and it must do work.
`transliterate_simple` is a context-aware spelling-rule layer: silent/magic
`e`, vowel digraphs, soft `c`/`g`, voiced `s`, `-tion`/`-sion`/`-ture`/
`-cial`/`-tial`, `th`, and `ck`/`qu`/`x`/`-le` are already handled. Add an
entry only when those rules read the word wrong (`kubernetes`, `nginx`,
`queue`), when it keeps an all-caps token from being spelled letter by letter
(`TEST`, `DATA`, `APP`), or when it supplies a stem whose inflected forms
would otherwise degrade (`living`, `use`, `package`). If
`transliterate_simple` already produces the right Cyrillic (`class`, `index`),
do not add an entry — it would only repeat the fallback. A word with an English reading is never replaced by a
Russian translation: `function` reads "фанкшин", not "функция".

The rule layer is deliberately approximate; vowel reduction and stress
placement are out of scope, so irregular English words stay curated.

Find the `IT_TERMS` table and add an entry (keep alphabetical order within each section):

```rust
m.insert("kubernetes", "кубернетис");
```

**2. Golden fixture:** `src-tauri/tests/fixtures/pipeline/`

```bash
# Create input and reference output
echo "Используем Kubernetes и Terraform" > src-tauri/tests/fixtures/pipeline/it_kubernetes.input.txt
echo "Используем кубернетис и терраформ" > src-tauri/tests/fixtures/pipeline/it_kubernetes.expected.txt
```

> The easiest way to produce the `char_map.json` for a new case is to write it by hand or copy the structure from a similar fixture in this directory.

**3. Run:**

```bash
nix develop -c cargo test --manifest-path src-tauri/Cargo.toml --test golden -- it_kubernetes
```

**4. Commit:**

```bash
git checkout -b feat/it-term-kubernetes
git add tts-normalize/src/pipeline/normalizers/english.rs src-tauri/tests/fixtures/pipeline/it_kubernetes.*
git commit -m "feat(pipeline): add 'kubernetes' to IT_TERMS dictionary"
```

### Adding an abbreviation

File: `tts-normalize/src/pipeline/normalizers/abbreviations.rs`.

- **As a word** — the `AS_WORD` table (`"json" → "джейсон"`).
- **Letter by letter** — no need to add: anything not in `AS_WORD` is read letter by letter via `LETTER_MAP` by default.

### Adding an operator / symbol

File: `tts-normalize/src/pipeline/normalizers/symbols.rs` or `tts-normalize/src/pipeline/constants.rs` (for GREEK_LETTERS, MATH_SYMBOLS, ARROW_SYMBOLS).

Multi-character operators (`===`, `=>`, `>=`) are handled in `pipeline/mod.rs::TRACKED_OPERATOR_KEYS` — the "longest before shortest" order is mandatory.

## Bug reports

### What to include

1. **Input text** — what was being processed (a minimal example).
2. **Expected result** — how it should sound.
3. **Actual result** — what came out (`normalized_text` from `~/.local/share/ruvox/history.json`).
4. **Version** — `git log -1 --oneline`.
5. **Environment** — OS, Nix (`nix develop`) or manual install.

### Example

```markdown
**Input:**
`Версия >= 2.0`

**Expected:**
"Версия больше или равно два точка ноль"

**Actual:**
"Версия >= два точка ноль"

**Version:** abc1234
**Environment:** NixOS 24.11, nix develop
```

## Code style

See full rules in [development.md](development.md#code-rules). In short:

- Rust: edition 2024 (MSRV 1.90 for the app crate, 1.85 for the library crates), `tracing` + `thiserror`, no `unwrap` in production paths, `cargo fmt` + `cargo clippy`.
- TypeScript: `strict: true`, no `React.FC`, no `any`, functional components + hooks.
- Mantine 8: CSS Modules + `classNames` prop. No `sx`, `createStyles`, `emotion`, or Mantine 6/7 legacy.
- Python (ttsd): 3.12, uv-managed, clean `ruff check`, JSON over stdin/stdout, logs to stderr.

### Commits

```
feat(pipeline): add 'kubernetes' term to IT_TERMS
fix(player): mask mpv seek latency to prevent slider snap-back
docs(ipc-contract): add add_text_entry command
test(pipeline): golden fixture for size_units
refactor(commands): extract spawn_synthesis helper
chore(deps): bump tauri to 2.10
```

- No emoji.
- **Forbidden:** "Co-Authored-By: Claude …".
- `git push` to `main` — only with explicit approval (see CLAUDE.md).

## Pull request

### Checklist

- [ ] `nix develop -c cargo test --manifest-path src-tauri/Cargo.toml` is green.
- [ ] `nix develop -c cargo test --manifest-path tts-normalize/Cargo.toml` is green (pipeline, dictionary, reference profile).
- [ ] `nix develop -c pnpm typecheck` is green.
- [ ] `nix develop -c pnpm lint` is green.
- [ ] If the pipeline was touched — a golden fixture has been added/updated.
- [ ] If ttsd was touched — `cd ttsd && uv run python -m pytest` is green.
- [ ] Documentation (`docs/`) is updated if behavior changed.
- [ ] If the change is user-visible **and meaningful** — a note has been added
  to `## [Unreleased]` in `CHANGELOG.md`; trivial tweaks need no entry
  (see [Release notes & CHANGELOG](#release-notes--changelog)).
- [ ] Commit messages follow the `<type>(<module>): <desc>` format.

### PR description

```markdown
## Summary

Add the term "kubernetes" to the English-normalization `IT_TERMS` dictionary.

## Why

It shows up often in technical docs and was previously transliterated as
«кьюбернетес» via fallback, which is unacceptable.

## Test plan

- Added a golden case `it_kubernetes`.
- All existing golden tests pass.
- Smoke in `pnpm tauri dev`: paste a string with Kubernetes into the clipboard,
  synthesis is correct.
```

## Local E2E pre-release run

The browser-driven suite (real app + test bridge, headless Chrome, Xvfb, local
model/import fixtures) is a local pre-release gate:

```bash
nix develop -c just e2e
```

The run builds the app with `--features e2e-bridge` once, executes every
scenario, validates each manifest's screenshots/sha256, and writes
`artifacts/e2e/<commit-or-label>/` with `index.html` (human gallery) and
`llm.md` (compact review index). Scenarios, environment overrides, ports and the
isolation/rendering limits are described in
[`e2e/README.md`](../e2e/README.md); the verified user-guide coverage and
explicit gaps are in [`e2e/COVERAGE.md`](../e2e/COVERAGE.md).

CI currently runs only the Node-level E2E tests (`pnpm test:e2e:unit`); the live
run and its gallery are not wired into CI yet and must be run locally before a
release that touches the UI or the bridge. Screenshots are Chromium capturing
the real frontend over CDP, not WebKitGTK/mpv captures.


## Release notes & CHANGELOG

Release notes exist for end users reading the update prompt and the release
page. The single source of truth is `CHANGELOG.md` (Keep a Changelog);
`release.yml` extracts the matching `## [X.Y.Z]` section as the draft release
body on tag push.

### Write the note when the feature lands

As soon as a change that is both user-visible and meaningful is merged, add one
or two lines under `## [Unreleased]`. Do not wait for the release: the important
context — what the change means for the user, implicit consequences that no
issue or PR title captures — is freshest right after implementation. Minor or
trivial fixes may leave no trace at all.

### Format

Model your entries on the 0.3.x sections: Keep-a-Changelog headings, each entry
a bold essence followed by a short explanation:

```markdown
## [Unreleased]

### Added
- **"Silero (native)" engine** — Silero v5 runs in-process on ONNX Runtime,
  no Python sidecar. The model bundle downloads on first use.
```

- Sections in order: `Added`, `Changed`, `Fixed`, `Removed`.
- Highlight only what a user should notice; internals stay out (they remain
  visible on the GitHub release page via its auto-generated PR list).
- Prose is optional: a minor release consisting of small fixes needs no manual
  description — the generated commit skeleton is enough.

### Generating the skeleton

`nix develop -c just release-notes` writes a grouped per-PR draft of everything
since the last version tag to `tmp/release-notes-draft.md` (git-cliff,
configured by `cliff.toml`). It never writes to `CHANGELOG.md`: merge it by
hand, or run the `release-notes` agent skill, which reads issues/PRs behind the
entries and proposes highlight prose for approval.

### Release flow

1. Notes accumulate in `## [Unreleased]` during development (see above).
2. Before tagging: polish `[Unreleased]`, move it under `## [X.Y.Z] — YYYY-MM-DD`,
   and bump all four copies of the app version: `src-tauri/tauri.conf.json`
   (the Nix flake reads it directly), `src-tauri/Cargo.toml`, the `ruvox-tauri`
   entry in the root `Cargo.lock`, and `package.json`. Verify with
   `bash scripts/guard-tag-version.sh vX.Y.Z` — the same check runs in both
   release jobs and fails the build on any mismatch. The `ttsd` sidecar has its
   own version (`ttsd/pyproject.toml`, `flake.nix`), bumped only with it.
3. Push the `vX.Y.Z` tag → `release.yml` builds the artifacts and opens a draft
   release with the extracted section; publish manually after the VM checklist.
4. Before publishing, complete the draft body to the established shape (see
   v0.3.0): after the curated section add `---`, then GitHub's generated notes
   as a `## What's Changed` block (one `* <title> (<PR>) by @<author> in <url>`
   line per PR merged since the previous tag), ending with
   `**Full Changelog**: <compare-prev-tag>...<new-tag>`. Do not hand-write the
   list — fetch it with:

   ```bash
   gh api --method POST repos/xilec/RuVox/releases/generate-notes \
     -f tag_name=vX.Y.Z -f previous_tag_name=vPREV --jq .body
   ```

   The draft written by `release-notes.sh` contains only the curated section
   because `release.yml` sets `body_path` without `generate_release_notes`; if
   that flag is added to both release steps, the action prepends the curated
   body to GitHub's generated notes and this manual step disappears.

5. Model bundles are published as **pre-release** (`silero-models-*`,
   `teratts-models-*`, `gigaedge-models-*`, `ruaccent-nn-*`): GitHub's
   `releases/latest` must keep resolving to the application release, because
   that is where the updater's `latest.json` lives. The bundle exporters and
   `.github/workflows/export-silero-bundle.yml` set the flag; mark any bundle
   release created otherwise with `gh release edit <tag> --prerelease`.

## Questions

If something is unclear — open an issue with the `question` tag.
