## Context

The Markdown phase (`tts-normalize/src/pipeline`, phase 6) already unwraps
`![alt](url)` into its alt text. The unwrapping is done with
`strip_markdown_markers`, which queues two removals — `![` and `](url "title")` —
and relies on `TrackedText` to reject a range that overlaps an already-replaced
region. The whitespace phase (phase 4) collapses a run of two or more spaces
into one and records that replacement. A Habr export ends both the alt and the
title with two spaces, so the title's collapsed space sits inside the queued
`](url "title")` range; the tracker rejects the whole range and the address is
narrated. The same shape leaks a link's address.

The app currently has one fixed image behavior. `UIConfig` already carries
`code_block_mode` with canonicalization, live application through
`update_config`, and a generation-snapshot field, which is the pattern to mirror.

## Goals / Non-Goals

**Goals:**

- Make the image behavior a global three-way setting with the `describe` default
  and the spoken shapes from the proposal.
- Remove an image (or link) construct even when its range contains an
  already-replaced inner fragment.
- Keep the alt text editable by the later phases and the address editable by the
  URL phase.
- Carry the setting through config, live pipeline update, generation snapshot and
  the two UI surfaces.

**Non-Goals:**

- HTML `<img>` handling and reference-style images — out of scope, documented in
  the proposal.
- Reordering the fixed pipeline phases.
- Per-entry overrides.

## Decisions

**`ImageMode` lives in the pipeline crate and mirrors `CodeBlockMode`.**
`tts-normalize/src/pipeline/normalizers/images.rs` defines the enum
(`Skip`, `Describe`, `DescribeLink`), `from_config` (unknown → `Describe`) and
`as_config_str`, and the image pass. A dedicated pass replaces the
`strip_markdown_markers(re_md_image())` call. Rejected alternative: keep the
regex strip and post-process the address; it cannot express `skip`, the marker
phrases, or retaining the address.

**The image pass parses the construct instead of replacing it whole.** It takes
the image match, keeps the alt characters live, and keeps the destination
characters live in `describe_link`. The phrase «Картинка с описанием: » (or
«Картинка без описания») is queued as a protected replacement before the alt;
the title is dropped. Rejected alternative: replace the whole match with the
phrase plus alt in one replacement — `TrackedText` skips replaced regions, so
the alt would never reach the identifier or English phases (the reason the
current code unwraps in separate passes). The destination is parsed by taking
the parenthesized content, unwrapping an optional `<…>` destination, and
splitting the first whitespace-delimited token from an optional quoted or
parenthesized title; a `)` inside the destination or title stays a known limit
of the existing regex, as before.

**The overlap rule lives in `TrackedText`.** A new read-only helper returns the
sub-ranges of `[start, end)` not covered by committed replacements;
`strip_markdown_markers` and the image pass queue those sub-ranges and leave the
replacement fragment (a collapsed space) in place. Rejected alternative: force
the deletion by dropping committed replacement entries — it would touch the
mapping index and `CharMapping` invariants for a structural marker. Rejected
alternative: move the whitespace phase after the Markdown phase — the phase
order is fixed by the spec and the change is not worth the regression surface.

**The marker phrases are Russian pipeline output, not UI strings.** Narration is
Russian regardless of the UI language, and the pipeline is the single place that
produces both synthesis and preview text. The phrases are inserted as protected
replacements, so the later phases do not touch them; the alt after the phrase is
left editable.

**Config and live application mirror `code_block_mode`.** `UIConfig.image_mode`
is a `String` with a `describe` default and a canonicalizer; `UIConfigPatch`
gains the optional field; `update_config` calls `pipeline.set_image_mode` in the
same block that applies the code-block and English settings, and the synthesis
captures the applied mode in the same critical section for the snapshot.
Rejected alternative: resolve the mode only at synthesis time from the config —
it duplicates the live-update path and lets a racing config change falsify the
snapshot.

**The snapshot field is optional and the dialog falls back to a dash.** Old
snapshots deserialize with `image_mode: null`; the recording-parameters dialog
uses the existing absent-value placeholder. Rejected alternative: a required
field — it would reject every history file written by older builds.

**The Settings control is a `SegmentedControl` in «Чтение текста».** Values
`skip | describe | describe_link`, labels «Пропускать», «Описание», «Описание и
ссылка», hint stating the spoken shape. The row is added to the settings search
index with Russian and English synonyms. Rejected alternative: a `Select` —
three short options are a segmented control, consistent with the code-block row.

## Risks / Trade-offs

- [Leftover inner fragments when a range is split] → the common fragment is a
  collapsed space (or a quote); the whitespace/trim passes absorb it. Tests pin
  that the address and title never survive; a pathological non-space fragment is
  an accepted gap.
- [The default `describe` adds «Картинка с описанием:» before every image] →
  intended by the request; the changelog names it as a behavior change and
  `skip` is one click away.
- [Long address in `describe_link`] → explicit opt-in; the full address goes
  through the existing URL normalizer.
- [Live change during a synthesis] → the in-flight run may finish on the old
  mode, exactly like `code_block_mode`; documented in the spec.
- [Regex limits with `)` inside URLs/titles] → unchanged from the current
  behavior; the parser does not widen the accepted syntax.
- [Old snapshots and configs] → optional fields with defaults; no migration.

## Migration Plan

No disk migration: `image_mode` defaults to `describe` on load for configs that
lack it, and the snapshot field is optional. Older builds ignore the unknown
config key, so a rollback is safe. Old audio is untouched; a regeneration
re-runs normalization with the current mode.

## Open Questions

None.
