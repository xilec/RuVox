---
name: normalization-audit
description: >-
  Audit how the RuVox text pipeline (tts-normalize) reads a given text: run the
  real pipeline for every engine profile, show the source and both normalized
  variants, see what the engine actually receives, and report every misreading
  as a numbered table (inline for ≤3 rows, as an .xlsx file otherwise) — current
  reading, correct reading, suspected cause, fix or the reason not to fix, and a
  10-point confidence. Use when asked to check or re-check normalization,
  explain why a phrase sounds wrong, verify a TTS reading, or after a
  text-normalization fix to validate the full source text.
whenToUse: Use when asked to check or re-check how normalization reads a text, how a fragment will sound, why a phrase is pronounced wrong, or after a text-normalization fix to validate the full source text.
---

# Normalization audit

"Как это читается?" has three different answers, and mixing them up is how
audits go wrong:

1. **Pipeline text** — what `tts-normalize` emits (`ProcessedText::text`).
2. **Engine input** — what survives the engine's own frontend filter (Silero
   keeps only its alphabet; the accentor then adds `+` and `ё`).
3. **Audio** — what a listener hears.

An audit is evidence, not opinion: every row of the report is backed by a run
that actually happened. "Looks wrong" is not a finding.

This skill is **read-only diagnostics**. Do not edit the pipeline while
auditing: proposals go into the report, implementation goes through OpenSpec
afterwards.

## After a normalization fix — mandatory validation

The audit itself is read-only; the fix lives in its own step. That step still
owns this pass: **a text-normalization change is not done when its tests pass.
Validate it on the full original source text before reporting it as done.**

The preview's unreadable-character gate reports only the **first** character
the engine cannot read. Fixing it exposes the next one: after the `~$5` fix the
same source still reached GigaEdge as `4.пять эм` for `4.5M`. Checking only the
reported row cannot see that.

1. Take the full source text from the report (`bug-reports/*.txt`) and run
   `norm-audit.sh` on it into a fresh `--out`, with at least the engine from the
   report (all profiles by default). If the probe cannot build in your
   environment, run an equivalent probe against the same profiles and source
   and say in the report that the prepared script was replaced — never skip the
   full-text pass.
2. Read the whole normalized text and `candidates.md` for that engine: the
   reported reading is fixed and **no digit, Latin letter or out-of-alphabet
   character remains in the narrated text**. Native code/identifier spans that
   a Latin-reading engine (TeraTTS) reads itself are the only exception. The
   Silero-filtered `model-input.txt` is only a hint for other engines: check
   the engine's own alphabet (GigaEdge: the voice's `supported_characters`
   after the engine's formatting).
3. If anything remains, it is another bug in the same task: fix it and repeat
   from step 1. Do not report the fix as done while an unexplained
   digit/Latin/out-of-alphabet candidate remains.
4. Record the source file, engine(s), command and clean result in the report or
   PR. Passing tests, corpus cases and golden fixtures do not replace this
   pass.

The pass is required even when the fix was not requested through an audit and
even when the reported character is the only one mentioned in the issue.

## Scripts — use them, never retype them

The orchestrator and filters live next to this file; the probe is a workspace
binary so the audit never builds `ruvox-tauri`:

| File | Role |
|---|---|
| `scripts/norm-audit.sh` | orchestrator: normalizes the text for the whole profile matrix, extracts the model input, scans for suspicious fragments |
| `tts-audit` (`bin/normdump`) | the probe itself — resolves the engine profiles directly and builds without the Tauri app |
| `scripts/norm-scan.mjs` | Silero model-input filter (`model-input`) and the candidate scanner (`candidates`) |
| `scripts/norm-table.mjs` | converts the markdown table into an `.xlsx` workbook (via LibreOffice) for long reports |

The probe prints the normalized text on **stdout** and the spans on **stderr**;
the orchestrator relies on that split. It is a workspace binary compiled by
`cargo test -p tts-audit` and `just lint`, so a public API change fails the
normal gates; fix `tts-audit/src/bin/normdump.rs`, do not skip the run.

## One command

```bash
.agents/skills/normalization-audit/scripts/norm-audit.sh \
  --text ./tmp/norm-source.txt \
  --out ./tmp/norm-audit
```

It writes, under `--out` (default `<repo>/tmp/norm-audit`, gitignored):

| File | Content |
|---|---|
| `source.txt` | snapshot of the audited text |
| `<engine>.<reading>.text.txt` | normalized text (probe stdout) |
| `<engine>.<reading>.spans.txt` | profile header and spans (probe stderr) |
| `model-input.txt` | what Silero's frontend keeps of the narrated text |
| `candidates.md` | numbered fragments worth verifying |
| `summary.txt` | the summary printed at the end |

Options: `--engines` (default `teratts,silero_native,piper,gigaedge`),
`--reading auto|native|narrated`, `--repo`, `--cargo`,
`--text -` (read stdin). The default matrix answers the two questions that
matter: what the shipped default hears (`teratts`) and what a Russian-only
engine hears.

Toolchain: run the whole script inside the dev shell. In the agent sandbox
`nix develop` works with its caches redirected under the checkout:

```bash
XDG_CACHE_HOME="$PWD/tmp/xdg-cache" NIX_CACHE_HOME="$PWD/tmp/nix-cache" \
  nix develop -c .agents/skills/normalization-audit/scripts/norm-audit.sh \
    --text ./tmp/norm-source.txt --out ./tmp/norm-audit
```

Do not pass `--cargo "nix develop -c cargo"`: the script rejects it because
the dev-shell hook prints its banner on stdout, which would corrupt the probe
text. The probe is a workspace binary that depends on the text and engine
profile crates, not on `src-tauri`; it builds without Tauri/WebKit libraries and
costs seconds once those crates are warm.

The script writes only under `--out` and leaves the tree untouched. If the tree
was dirty before the audit, say so in the report: the result describes the local
tree, not `origin/main`.

## Reading the artefacts

1. **`summary.txt`** — profiles, their hashes (equal hash = identical text) and
   the candidate count. `silero_native`, `piper` and `gigaedge` often come out
   byte-identical for plain prose; state which ones actually matched instead of
   assuming it.
2. **`<engine>.<reading>.text.txt`** — the normalized text. TeraTTS reads Latin
   natively, so its text keeps Latin and most narration errors **do not appear
   there**; the narrated profiles are where they show.
3. **`model-input.txt`** — the engine layer. Compare it with the narrated text:
   a character that vanished between two letters has glued them into one word
   (`фит/квалити` → `фитквалити`). This file mirrors Silero; other engines
   filter their own alphabet, so for them treat it as a hint, not as their real
   input.
4. **`candidates.md`** — numbered **questions**, not findings. Verify each one
   with a micro-probe and drop the ones that are fine. Never copy a candidate
   into the report without a run behind it.

## Micro-probes

The same command, one engine, one line per fragment:

```bash
printf 'width\nWidth\nscrollWidth\npnpm\n50c6792\n' > ./tmp/norm-probe.txt
.agents/skills/normalization-audit/scripts/norm-audit.sh \
  --text ./tmp/norm-probe.txt --out ./tmp/norm-probe --engines silero_native
```

Two probes that disagree are a finding by themselves — e.g. the same word read
differently in prose and inside an identifier violates the spec ("a word part
sounds the same inside an identifier and in prose").

## Classify every deviation

- **Pipeline bug** — the reading contradicts `openspec/specs/text-pipeline/spec.md`
  or glues words. Fix belongs to the pipeline.
- **Dictionary gap** — the rules are fine, the word is missing from `IT_TERMS`,
  `ENGLISH_WORDS` or `CODE_WORDS`.
- **Pinned behaviour** — a test or a spec scenario locks the current reading
  (bare filenames keep their dot: `pipeline_schemeless_false_positive_guards`
  asserts `file.txt` → «файл.тэкст»). Report as known, propose a separate
  change, never as a quick fix.
- **Source-text issue** — typo or UI wording (`Tauri- IPC`; «Доступно
  обновлений: 1»). Fix the text, not the pipeline.
- **Not an error** — an acceptable reading (`фит`, `пайпер`, `томл`), the
  engine's native route, or punctuation with no sound (em dash, quotes).

## Every fix ships with a regression case

A fix without a pinned case is not done: the next refactor brings the same
misreading back silently. Every row accepted for implementation adds its exact
phrase to the test surface, and the expected text of that case is copied from
the row's «Как правильно» — the `Как исправить` cell names the case it adds.

- **Golden fixture** — `src-tauri/tests/fixtures/pipeline/<slug>.input.txt`,
  `<slug>.expected.txt`, `<slug>.char_map.json`. This is the corpus for pipeline
  and dictionary readings; `docs/contributing.md` has the recipe.
- **Number/date corpus** — `tts-normalize/tests/corpus/<category>.toml`: one
  `[[case]]` with a unique `id`, the full `expected` text and `status = "locked"`
  once the fix lands, so `corpus_locked_matches_current_behavior` guards it.

Write the case **before** the fix and watch it fail: a fixture generated from
the fixed output pins whatever the code does, not what the row promises
(`ai/rules/code-quality.md` — a pipeline bug fix first adds a fixture
reproducing the bug). "Исправлено" without a fixture slug or corpus id does not
count as fixed.

## Report template

The report is written in Russian (chat language); the skill stays English.
Keep the prose short — the table and the two texts are the deliverable.

1. **How it was checked** — one or two lines: pipeline, profiles, the Silero
   alphabet filter; name the engine(s) the findings apply to.
2. **Исходный пример** — fenced `text` block, byte-exact.
3. **После нормализации** — two fenced blocks:
   - A. TeraTTS (default, Latin kept);
   - B. the narrated profiles (Silero Native / Piper / GigaEdge).
4. **What the engine receives** — a short quote of the pathological fragments,
   not the whole text.
5. **Ошибки** — the numbered table. It is inline only when it has **≤ 3 rows**.
   A longer table goes to a file: write the same markdown table to
   `<out>/errors.md`, run `scripts/norm-table.mjs --md <out>/errors.md`, and
   link `<out>/errors.xlsx`. In chat, after the link, keep 2–4 bullets with the
   most severe rows, numbered as in the file. Columns, for the inline table and
   for `errors.md` alike:

| № | Фраза в исходнике | Как читается сейчас | Как правильно | Предполагаемая причина(ы) | Как исправить | Почему не надо исправлять | Уверенность |
|---|---|---|---|---|---|---|---|
| 1 | `feat/quality-metrics-ui` | «фит/квалити метрикс уи», у Silero «фитквалити…» | «фит квалити метрикс ю ай» | «/» не в алфавите модели, `ui` нет в `IT_TERMS` | «/» между латинскими словами → пробел; `ui` → «ю ай» | — | 8/10 — склейка доказана |
6. **Причины** — the systemic root causes, not a repetition of the rows.
7. **Рядом** (optional) — defects found while probing that are outside the
   audited text, one line each.

Number the rows from 1 in severity order: gluing and wrong-word readings first,
dictionary taste last. Keep the numbers stable once shown — the user refers to
«п. 7». Exactly one of **Как исправить** / **Почему не надо исправлять** is
filled per row; the other is «—». The table holds errors only: an acceptable
reading stays in the prose analysis and never takes a row.

## The confidence column

10-point scale, printed as `N/10 — one-line reason`:

- **9–10** — mechanical fix, pinned by spec or tests, no adjacent risk.
- **7–8** — clear defect, local fix, some taste in the wording.
- **5–6** — heuristic (a new detector) or a debatable reading; needs a spec
  delta and corpus fixtures before implementation.
- **≤4** — speculative; say so instead of shipping the guess.

For a row whose recommendation is "don't fix", the score is the confidence in
the **refusal**, not in a hypothetical fix.

## What the scanner cannot judge

`candidates.md` covers the mechanical part (hashes, slashes, filenames,
vowel-less abbreviations, Latin/digits left in the narrated text, characters
that vanish inside Silero). These need a direct probe or a known status:

- **camelCase parts with a capital letter** fall to letter-by-letter spelling
  (`Width` → «видтх») while prose reads «видт»; the spec requires the same
  reading (`transliterate_parts` checks `is_ascii_lowercase` on the original
  case).
- **A token starting with a dot eats the preceding space**:
  `файл .gitignore` → `файл.гитигноур`.
- **Numerals cannot agree with an unknown noun** (`1` → «один», not «одно»):
  refusal, fix the source string instead.
- **Known dictionary gaps** — check before reporting as new: `preview` →
  «превив», `tauri` → «тори», `pnpm`/`npm`/`npx` → «пнпм»/«нпм»/«нпкс»,
  `md` → «мд», lowercase `ui` inside an identifier → «уи», `width` →
  «видт»/«видтх», `changelog` → «чанджелог», `rules` → «рулс», `conventions` →
  «конвеншнс», `typecheck` → «типечек», `qmetrics` → «кметрикс».
- **Not errors**: em dash → `-`, «» → `"`, cardinal expansions (`18` →
  «восемнадцать», `1266` → «тысяча двести шестьдесят шесть»), `feat` → «фит».

Root cause behind most gluing: `Charset::ModelAlphabet` is declared in
`tts-normalize/src/profiles.rs` but nothing reads it. Silero drops any
character outside its alphabet **without a pause**, so `/`, `&`, `|`, `=`
left in the text glue the neighbours (`и/или` → «иили»). The fix belongs to
the pipeline (separator → space); do not touch the engine frontend, it is
pinned to ttsd parity. Likewise `re_path` in `pipeline/mod.rs` matches only
rooted paths (`/…`, `~…`, `./…`, `../…`), so relative paths and branch names
fall through to the English phase, which leaves the `/`.

## Rules

- Every row is reproducible: keep the command that produced it.
- Quote the source in backticks and the readings in «ёлочки»; never mix the
  two.
- A "correct" reading must be one the pipeline could plausibly produce by
  transliteration, not a translation — the pipeline transliterates (`function`
  → «фанкшин», not «функция»).
- Check the spec (`openspec/specs/text-pipeline/spec.md`) before calling
  something a bug; check the corpus and tests before calling it new.
- Do not "fix while auditing". If the user asks for the fix in the same turn,
  it is a separate step: OpenSpec change where behaviour changes, tests for
  every accepted row.
- A fix is not done until the phrase is in the corpus: `src-tauri/tests/fixtures/`
  for pipeline and dictionary readings, `tts-normalize/tests/corpus/` for numbers,
  ordinals and dates. Write the case first, then the code.
- After a fix, run the mandatory validation above. It is part of the fix, and
  passing tests and corpus cases do not replace it.
