# RuVox — Development Guide

> **NOTE:** Always reply in Russian when communicating with the user (assistant
> instruction; the documentation itself is in English).

## Project overview

**RuVox 2.0** is a desktop application for fast narration of Russian-language texts and articles.

**Stack:**
- **Shell:** Tauri 2 (Rust-based desktop shell with native webview)
- **Frontend:** React 18 + TypeScript 5 + Mantine 8
- **Backend:** Rust (text normalization pipeline, storage, TTS subprocess manager, player wrapper)
- **TTS engines:** TeraTTSv2 in-process on ONNX Runtime (`teratts` crate, default, ~410 MB on-demand bundle), GigaEdge TTS in-process on ONNX Runtime (`gigaedge` crate, 24 kHz, two voices, ~220 MB on-demand bundle), Silero v5 in-process on ONNX Runtime (`silero-native` crate, faster/lighter alternative, ~230 MB on-demand bundle), optional Python subprocess `ttsd` wrapping Silero TTS (fallback). Every selectable engine needs an on-demand model bundle.

**Goal:** fast, lightweight, fully local narration of Russian-language texts and articles where quickly understanding the content comes first and the beauty of the generated speech is secondary — technical articles are a typical example. The job to be done: give the eyes a partial break from a day of heavy reading (work texts, social feeds, news). Normalization is the enabling layer, not the product: fast lightweight engines (Silero) cannot read English terms, code, numbers, or URLs, so the pipeline rewrites those fragments into sounding Russian — imitating a competent reading instead of skipping, because skipping drops information. The in-app text with per-word highlighting is the fallback for unclear spots.

### Problem → Solution

```
"Вызови getUserData() через API"
        ↓
"Вызови гет юзер дата через эй пи ай"
```

## Documentation

| File / Section | Description |
|----------------|-------------|
| [openspec/](openspec/) | Behavior specs (`specs/`, source of truth) and change proposals — see "Spec-driven workflow" |
| [ai/rules/](ai/rules/) | Hard rules ([conventions](ai/rules/conventions.md)) and craft standard ([code-quality](ai/rules/code-quality.md)) — pulled on demand by skills and the reviewer |
| [docs/install.md](docs/install.md) | Building from source without Nix |
| [docs/development.md](docs/development.md) | Dev environment, commands, debugging |
| [docs/contributing.md](docs/contributing.md) | Contribution rules (dictionaries, style) |
| [docs/index.md](docs/index.md) | Documentation index |
| [docs/user-guide.md](docs/user-guide.md) | User guide (Russian): first launch, queue, playback, settings, dictionary, tray, hotkeys; UI changes must update it — see [the user-guide rule](ai/rules/conventions.md#user-guide) |

## Quick start

> **All commands must be run via `nix develop -c "..."`** — `cargo`, `pnpm`, `uv` and other tooling are only available inside the dev shell (defined in `nix/devshell.nix`, exposed as `devShells.default` in `flake.nix`).
>
> **Do not run commands from an "already open" `nix develop` session** after editing `nix/devshell.nix`. The `shellHook` (including `XDG_DATA_DIRS` / `GIO_EXTRA_MODULES` / `WEBKIT_DISABLE_DMABUF_RENDERER` — required for WebKit2GTK in Tauri to read GSettings correctly and avoid `devicePixelRatio`=negative, see [tauri #7354](https://github.com/tauri-apps/tauri/issues/7354)) only runs on shell entry. Each `nix develop -c "..."` forks a fresh subshell and always picks up the up-to-date env. Running `pnpm tauri dev` "bare" in the current session breaks fonts and window metrics.

```bash
nix develop -c pnpm install                                                # frontend deps
nix develop -c pnpm tauri dev                                              # run the app
nix develop -c just dev-variant <name> [port]                              # run an isolated dev variant
nix develop -c just test                                                   # all tests (Rust + TS + Python)
nix develop -c just lint                                                   # all static checks
```

**Concurrent dev variants.** Several test builds can run at once: `just dev-variant <name>` (`scripts/dev-variant.sh`) gives each its own profile under `tmp/dev-variants/<name>/` (`RUVOX_DATA_DIR` + XDG roots), its own Vite port, Tauri identifier `com.ruvox.app.dev.<name>`, version `<base>-dev.<name>`, window title `RuVox — <name> · <branch>`, ` [<name>]` in the tray tooltip and `RUVOX_VARIANT` log prefix (`RuVox-<name>.log`); the updater is disabled for variants. Delete `tmp/dev-variants/<name>/` to reset.

`justfile` is the single entry point for routine commands (`just --list`); inside
the shell call `just <recipe>` directly. Git hooks (lefthook) run fmt and ruff
pre-commit, clippy and typecheck pre-push — commit and push from inside
`nix develop` so they find the
toolchain.

### rust-analyzer MCP server

The repo ships a project-level MCP config (`.kimi-code/mcp.json`) exposing
rust-analyzer via the `rust-analyzer-mcp` server (tools: definition, references,
hover, diagnostics, code actions, …). Prerequisites on the machine: `cargo
install rust-analyzer-mcp` and `rust-analyzer` in `PATH`. The server starts with
the repository root as its workspace (passed as a CLI arg), which after the
cargo-workspace extraction covers the application and every engine/text crate
in one index. If a genuinely separate cargo workspace appears in the repo, add
a second named server entry to `.kimi-code/mcp.json` with that workspace's path
as its CLI arg (the server accepts exactly one workspace). Cold indexing of the dependency tree takes ~1 minute; if the first
tool call returns an empty result, indexing is still in progress — wait and
retry the call.

## Project layout

```
/
├── src/              # React + TypeScript frontend (Vite + Mantine 8)
├── src-tauri/        # Rust backend
│   ├── src/
│   │   ├── storage/  # JSON history + audio files
│   │   ├── tts/      # ttsd subprocess manager
│   │   ├── player/   # tauri-plugin-mpv wrapper
│   │   ├── commands/ # Tauri commands (#[tauri::command])
│   │   └── tray/     # System tray
│   └── tests/        # Rust integration tests (golden pipeline fixtures)
├── ttsd/             # Python subprocess (Silero TTS sidecar)
│   ├── pyproject.toml
│   └── ttsd/
│       ├── silero.py      # SileroEngine: load, synthesize
│       ├── timestamps.py  # Word-level timestamp estimation
│       ├── protocol.py    # request/response types
│       └── main.py        # main stdin→stdout JSON loop
├── silero-native/    # Native Silero v5 engine (ONNX Runtime, no Python) — third TTS engine
│   ├── src/          #   engine crate (frontend port + synthesis pipeline)
│   ├── export/       #   maintainer exporter: upstream .pt → ONNX bundle (uv)
│   ├── tests/        #   unit tier + bundle-gated parity suite
│   └── docs/         #   architecture.md (pipeline, debugging), benchmarks.md
├── teratts/          # TeraTTSv2 engine (ONNX Runtime, 44.1 kHz) — default TTS engine
│   ├── src/          #   engine crate (ONNX sessions, text frontend, chunking, timestamps)
│   ├── export/       #   maintainer exporter + bundle versioning/update procedure (uv)
│   ├── examples/     #   runnable synthesis example
│   ├── tests/        #   unit tier + bundle-gated parity suite
│   └── NOTICE        #   model licence and attribution (OpenRAIL-M)
├── gigaedge/         # GigaEdge TTS engine (ONNX Runtime, 24 kHz) — two voices
│   ├── src/          #   engine crate (text stage, ONNX pipeline, streaming, timings)
│   ├── export/       #   maintainer exporter + bundle release procedure (uv)
│   ├── examples/     #   runnable synthesis example
│   ├── tests/        #   unit tier + bundle-gated engine suite
│   └── NOTICE        #   model licence and attribution (per-file licenses)
├── piper-engine/     # Retired standalone crate, kept as source; not a workspace member
├── tts-contract/     # Shared text contract crate: profile types and the chunker
├── tts-engine/       # Shared engine contract crate: StreamingEngine trait, runtime types, conformance suite
├── tts-normalize/    # Normalization pipeline, user dictionary, EngineKind, reference profile
├── tts-audit/        # Normalization-audit probe binary (engine profiles, no Tauri app)
├── Cargo.toml        # Cargo workspace root: app + engine/text crates, one lockfile
├── ai/rules/         # conventions.md + code-quality.md — hard rules & craft standard
├── docs/             # Project documentation (process docs; behavior specs live in openspec/)
├── openspec/         # OpenSpec: specs/ (behavior source of truth), changes/ (proposals), config.yaml
├── scripts/          # Utility scripts
├── nix/
│   └── devshell.nix  # Nix dev environment (Rust + Node + Python), wired into flake.nix
├── justfile          # Task runner (single entry point for routine commands)
├── lefthook.yml      # Git hooks (fmt/ruff pre-commit, clippy/typecheck pre-push)
└── flake.nix         # Production build: `.#ruvox` (slim, TeraTTSv2 + native Silero, on-demand ONNX bundles) and `.#ruvox-with-silero` (full, adds the ttsd Python sidecar)
```

## Spec-driven workflow (OpenSpec)

This repo uses [OpenSpec](https://github.com/Fission-AI/OpenSpec). `openspec/specs/` is the **single source of truth** for current behavior; `openspec/changes/` holds in-flight proposals; `openspec/changes/archive/` is the audit history (it replaces the old ADR log — tooling/architecture rationale lives in `openspec/config.yaml` `context`).

- Any non-trivial behavior change goes through OpenSpec: proposal → delta spec → implement → archive. Trivial fixes (typos, one-liners) may go directly.
- **Primary path is the CLI:** `nix develop -c pnpm dlx @fission-ai/openspec <cmd>` (`list`, `show`, `validate`, `new`, `archive`, …). Slash commands (`/opsx:*` in Claude Code, `/skill:openspec-*` in Kimi Code, `/openspec-*` in ZCode) are convenience wrappers around the same CLI.
- Before changing behavior, read the relevant spec in `openspec/specs/`. Specs are updated by archiving a change with delta specs — do not edit `openspec/specs/` directly.
- Project context and per-artifact rules for artifact generation live in `openspec/config.yaml`.
- **Archive before PR:** the PR carries the implementation + the archived change + the synced specs together (see Branch & merge workflow below).
- The `openspec-*` skills are generated by the CLI (into `.claude/skills/`) but carry repo-specific notes (the `nix develop -c pnpm dlx` invocation path, links to `ai/rules/`) — re-apply those notes after regenerating skills via an openspec CLI update. Tool-adapted copies live in `.agents/skills/` (Kimi Code; `/skill:` invocations, `TodoList`) and `.zcode/skills/` (ZCode; `/`-invocations, `when_to_use` frontmatter) — the ZCode copies shadow the `.agents` ones in ZCode sessions, so update both alongside the Claude originals.

## Branch & merge workflow

General branch/workspace rules live in the global `~/.agents/AGENTS.md` (work in the current workspace by default; one branch per task off fresh `origin/main`; never commit directly to `main`; worktree — `tmp/wt/<task>/` — only when isolation is needed, e.g. parallel agents). The project layer on top:

1. **Full OpenSpec cycle on the branch.** Propose → implement → **archive** the change (archiving syncs the delta specs into `openspec/specs/`). **Archiving is autonomous:** once implementation is done and the manual pass (if any) has confirmed the behavior, sync the delta specs, move the change to `archive/`, and commit the archive without asking for step-by-step confirmation — the draft-approval rules do NOT apply to the archive commit message (they still apply to every other GitHub-bound text).
2. **Implementation → autonomous commit → reviewer → then the user.** When the implementation is ready, the agent works autonomously through the review pass and only reports back once the branch is review-clean:
   1. **Commit autonomously.** The agent commits the implementation (including any OpenSpec change artifacts) without drafting the commit message for approval — messages still follow the `<type>(<module>): <desc>` conventions and carry no AI attribution. `git push` remains separately confirmation-gated.
   2. **Run `ruvox-reviewer`** (read-only, non-blocking) over the branch's diff vs. the merge base on `origin/main` — skip it for docs-only diffs or diffs under ~50 changed lines (the gate stays where the risk is); **and** — *only if `tasks.md` carries a manual-test task* — start the app and hand the user a checklist for the manual pass.
      **Reduced gate for small but risky diffs.** Size does not exempt release-critical workflow changes (`.github/workflows/release.yml`, `scripts/release-*.sh`) or user-facing claims (README, `docs/`, `CHANGELOG` highlights, the landing page): they get one reviewer shard with the *content & facts* brief below and a 10-call budget.
      **Reviewer model.** Where the harness allows choosing it, use DeepSeek so the review comes from a model other than the one that wrote the code: in DSH, check `list_subagent_models` and pass the available DeepSeek entry as `provider`/`model` to override the `model: opus` pin in `.claude/agents/ruvox-reviewer.md`. Harnesses without that override keep the agent definition.
      **Over ~50 changed files, shard the review before launching.** One wide reviewer stops being a review: the diff no longer fits its context, reads get truncated, and the tail is skimmed. Instead:
      - **Partition by subsystem, disjointly** — every changed file belongs to exactly one shard: `src/` (frontend), `src-tauri/src/{commands,tray,lib}` (Tauri glue), `src-tauri/src/{pipeline,storage,tts,player}`, `tts-normalize/` + `tts-audit/` + `tts-contract/` + `tts-engine/`, `silero-native/`, `ttsd/`, `teratts/`, `scripts/` + `.github/` + `nix/`, `openspec/` + `docs/`. A shard still over ~15 changed files is split one level deeper (crate → directory → module): an agent cannot review what it cannot read.
      - **Launch the shards in one message, in parallel**, each with the *Shard brief* from `.claude/agents/ruvox-reviewer.md` — same findings schema, the same `BASE` sha, a disjoint `PATHS` list, a hard tool-call budget (default 50). Homogeneous briefs are what makes the reports mergeable.
      - **Merge the reports yourself** — dedupe rows naming the same seam, keep the higher priority, re-sort globally by severity, and fold cross-shard halves (an IPC shape reimplemented on both sides, a rule mirrored across crates) into one `reuse` finding.
      - **A shard with uncovered files leaves the branch not review-clean.** Re-run that shard narrower or with a bigger budget, or carry the gap explicitly into the report to the user — never call the branch clean over a declared coverage gap.
      **Content & facts shard.** Add it whenever the diff changes what the project promises a user (README, `docs/`, `CHANGELOG` highlights, landing-page text). The shard verifies claims, it does not edit prose: every added or changed sentence that promises behavior becomes a row `claim → source of truth → ok | no source | stale`, where the source is a line in `openspec/specs/`, the engine/feature list in the code, or the `[Unreleased]` entry for that change. A claim with no source is a finding even when the wording is good, and the shard never audits features outside the diff.
      **Review-loop discipline.**
      - **An edit from the user is a rule.** When the user rewrites a user-facing sentence, record the underlying rule in the same session — the content repo's `.agents/redpolitika.md`, or project memory for the rest — so the next draft starts from it instead of rediscovering it.
      - **More than two rounds on one artifact is a checklist bug.** Fix the artifact, then extend the rule or checklist that should have caught the class of error; polishing the same text over and over is the signal, not the work.
   3. **Fix loop.** Fold accepted findings into the same branch as further autonomous commits (same rules as 2.1), rerun the test/lint gates; note deferrals as issues.
   4. **Report to the user.** Only after steps 2–3 present a summary of what was built and what the review found. Drafting the PR description and opening the PR remain draft-approved (step 4 below).
3. **Merge method: merge commit** (not squash, not rebase).
4. **Who merges.** The agent opens the PR (title/body via draft approval). Once the user has verified and accepted the task's result (manual pass completed, "ok" on the outcome), the rest is autonomous: the agent pushes, opens the PR, and merges it once CI is green without asking further questions. Before that acceptance, `git push` remains separately confirmation-gated.
5. **Autonomy default.** Outside the gates explicitly reserved for the user above (PR/issue/comment drafts, pre-acceptance push), do not ask the user intermediate questions — proceed through the established pipeline and report at its milestones. Ask a question only when a critical blocker appears (failing gate that cannot be resolved from context, destructive operation, ambiguous requirement with real consequences) or when the user has temporarily changed the workflow themselves.
6. **Lightweight paths:**
   - **CI/tooling changes** go through a PR but may skip the OpenSpec change. The pre-PR gate still applies.
   - **Trivial docs / typo fixes** may skip both the OpenSpec change and the PR: push the task branch straight to remote `main` via `git push origin HEAD:main` (fast-forward only). If rejected because `origin/main` moved, rebase the task branch onto fresh `origin/main` and push again.
7. **Post-merge cleanup (autonomous).** A successfully merged task is not done until its traces are gone — tidy up without asking:
   - **Worktree task** → remove the worktree (`tmp/wt/<task>/`), delete the local branch and the remote one.
   - **Workspace task** → delete the merged branch locally and on the remote.
   - **Refs and scratch** → `git fetch --prune` to drop stale remote-tracking refs, stop background jobs/dev servers the task started, and remove its leftovers under `tmp/`.
   - **Never** clean other agents' worktrees or uncommitted changes in the shared workspace — those are not yours.

The only sanctioned ways anything reaches `main` are a PR (points 2–4) or the fast-forward branch push for trivial fixes (point 6). Every merged task is followed by the cleanup in point 7.

## Development rules

Hard rules and the craft standard live in `ai/rules/` and are **pulled on demand** (the OpenSpec skills read them while proposing/implementing; `ruvox-reviewer` enforces them while reviewing) instead of being duplicated here:

- [ai/rules/conventions.md](ai/rules/conventions.md) — language, toolchain, architecture boundaries, the TTS constraint, Rust/TS/Mantine/Python hard rules, testing gates.
- [ai/rules/code-quality.md](ai/rules/code-quality.md) — craft standard: file layout, tests, duplication, idiom, security, correctness.

The load-bearing summary: code and comments in English, user-facing UI strings in Russian; no emoji; commits `<type>(<module>): <desc>` in English with no AI attribution; task-branch implementation commits are made autonomously (review-first workflow, point 2 above), while every other GitHub-bound text (PR, issue, comment) and the PR title itself is drafted and approved first; all GitHub-bound texts of one task (release body, PR title/body, issue comments, closing notes) are collected into a single draft and shown at once, never with unfilled placeholders; after the user accepts a task's result, push/PR/merge proceed autonomously (points 4–5); all tooling via `nix develop -c`; a significant user-visible change adds a 1–2-line `[Unreleased]` note to `CHANGELOG.md` in the task branch ([ai/rules/conventions.md](ai/rules/conventions.md#changelog)).

When a CI step, script flag, or workaround exists because of a specific incident, leave a comment explaining why it is load-bearing (see the slim/full gate in `.github/workflows/ci.yml`, the `shellHook` comments in `nix/devshell.nix`).

## UI mockups in issues and discussions

When an issue, discussion, or PR description concerns a screen or a layout
change, show the UI as an ASCII wireframe in a fenced `text` block instead of
long prose — agreeing on placement before coding is cheaper than reworking it
afterwards:

```text
┌─ RuVox ─────────────────────────────┐
│ [Добавить текст]   [Настройки]      │
├─ История ─┬─ Текст ─────────────────┤
│ • Статья  │ Вызови гет юзер дата…   │
│ • Заметка │                         │
└───────────┴─────────────────────────┘
```

Keep the mockup schematic — window chrome, panes, controls — with the real
Russian UI labels, and under ~80 columns so it stays readable in the GitHub web
UI, in review tools, and in a terminal. Screenshots may supplement the mockup
when pixel detail matters, but the ASCII sketch is the artifact that survives in
text: it can be diffed, grepped, and edited in place.

## Repository language policy

RuVox targets Russian-speaking end users but is developed in English. The split is
by **audience**, not by file type:

- **User-facing entry (Russian, primary):** the repository short description and
  `README.md` (Russian). `README.en.md` is the English mirror.
- **Developer-facing (English, canonical):** code, comments, issues, PRs, commit
  messages, `CHANGELOG.md`, and release notes. Hand-written highlights
  accumulate under `[Unreleased]` in `CHANGELOG.md` as changes land
  ([ai/rules/conventions.md](ai/rules/conventions.md#changelog)); only the
  release-time per-PR skeleton is generated, so PR/commit titles **must stay in
  English** to keep it coherent.

Translation between the two is cheap (LLMs), so there is no obligation to
localize deep docs by hand. If the audience grows, user docs move to a dedicated
site; the repo stays English-canonical for developers.

The authoritative hard rule lives in
[ai/rules/conventions.md](ai/rules/conventions.md#language). When you edit
`README.md`, regenerate `README.en.md` from it — do not hand-maintain both.

## Tests

```bash
nix develop -c just test                                                   # everything
nix develop -c cargo test --manifest-path src-tauri/Cargo.toml             # Rust (incl. golden pipeline fixtures)
nix develop -c cargo test --manifest-path silero-native/Cargo.toml         # native Silero engine (bundle-gated tests skip without SILERO_NATIVE_BUNDLE)
nix develop -c cargo test --manifest-path teratts/Cargo.toml               # TeraTTSv2 engine (bundle-gated tests skip without TERATTS_BUNDLE)
nix develop -c cargo test --manifest-path gigaedge/Cargo.toml              # GigaEdge engine (bundle-gated tests skip without GIGAEDGE_BUNDLE)
nix develop -c cargo test --manifest-path tts-contract/Cargo.toml          # shared profile types and chunker
nix develop -c cargo test --manifest-path tts-engine/Cargo.toml            # engine contract: conformance harness self-check
nix develop -c cargo test --manifest-path tts-normalize/Cargo.toml         # normalization: pipeline, dictionary, reference profile
nix develop -c cargo test --manifest-path tts-audit/Cargo.toml             # normalization-audit probe (profile mapping)
nix develop -c pnpm typecheck                                              # TS typecheck
nix develop -c pnpm test:unit                                              # TS unit tests
nix develop -c bash -c "cd ttsd && uv run python -m pytest"                # Python subprocess tests
```
