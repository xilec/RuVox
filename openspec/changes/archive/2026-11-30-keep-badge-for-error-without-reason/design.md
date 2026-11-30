## Context

`error_message` is optional in the persisted schema (`#[serde(default)]`), so
older history files can carry `status: "error"` with no reason. The previous
badge removal assumed every error card renders a failure block; that assumption
fails for those entries, and `openspec/specs/ui/spec.md` requires reason-less
cards to render exactly as before.

## Goals / Non-Goals

**Goals:**

- Keep a visible status cue for every error card, including reason-less ones.
- Leave normal error cards (with a stored reason) badge-free and compact.

**Non-Goals:**

- Backfilling missing reasons in storage or changing the synthesis error path.
- Touching badges for other statuses.

## Decisions

**Add one fallback arm to the badge whitelist.**
`error && error_message === null` joins `ready`/`playing`/`cancelled` as a
badge-bearing state. The condition stays local to `QueueItem`; no new component
or helper is introduced. The reason-less entry still gets no failure block and
no red tone, so its badge is the only indicator, matching the existing spec.

*Alternatives considered:* accepting a status-less card and rewriting the spec
(rejected — loses information for stored legacy entries); rendering a synthetic
failure text for missing reasons (rejected — invents data and changes the
failure-block contract).

## Risks / Trade-offs

- [A reason-less error card keeps one extra row] → accepted: this is the
  pre-existing rendering required by the spec and the only available status cue.

## Migration Plan

Presentation-only; no data migration.

## Open Questions

(none)
