## Context

The previous fallback kept a badge for `error` entries with no `error_message`
because otherwise the card had no status cue. The user prefers a generic
failure message instead, so the red failure block becomes the single source of
status for every error card.

## Goals / Non-Goals

**Goals:**

- Render a red failure block with a localized generic message for reason-less
  errors, with the same retry action.
- Keep the status badge limited to `ready`/`playing`/`cancelled`.

**Non-Goals:**

- Inventing a reason or changing storage.

## Decisions

**Let `failureTone` classify by status first.**
`status === 'error'` returns the hard-error tone regardless of
`error_message`; only playable entries need a stored reason to show the amber
regeneration note. `FailureNote` receives `error_message ?? ''` as its locale-
independent identity and selects the generic catalog key when the reason is
absent.

*Alternatives considered:* keeping the badge fallback (rejected — inconsistent
badge rule and a weaker status cue); rendering a synthetic stored reason
(rejected — invents data and mutates the entry contract).

## Risks / Trade-offs

- [A generic message is less specific than a stored one] → it is shown only
  when the entry genuinely has no stored reason.

## Migration Plan

Presentation-only; no data migration.

## Open Questions

(none)
