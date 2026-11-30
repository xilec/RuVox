## Context

The previous change removed the status badge from `pending`/`processing` cards
because the stage line already stated their status. The same argument applies
to `error`: the card is red, the failure block prints «Ошибка синтеза: …», and
the badge repeats that fact while adding a row below an already tall message.

## Goals / Non-Goals

**Goals:**

- Render the status badge only for `ready`, `playing` and `cancelled` cards.
- Keep `error` cards badge-free; the red tone and failure text carry the status.
- Pin the new scope in tests and align both the queue specs and user docs.

**Non-Goals:**

- Changing the failure block, its localized text, the retry control or card tone.
- Touching `pending`/`processing` presentation or the viewer header badge.

## Decisions

**Whitelist the badge statuses instead of extending the exclusion list.**
`QueueItem` renders the badge when the status is `ready`, `playing` or
`cancelled`. A whitelist makes a future status default to no badge instead of
silently inheriting one, and it makes the intended scope explicit at the point
of rendering. The failure block on `error` cards already names the status and
is the card's dominant visual cue.

*Alternatives considered:* keeping the badge for errors with a neutral label
(rejected — the red card and the message already say «Ошибка»); dropping the
localized «Ошибка синтеза» prefix from the message instead (rejected — the
prefix is the explicit status cue for screen readers and for translated
catalogs, and changing it affects storage-independent copy).

**Update the existing CHANGELOG note instead of adding a trivia entry.**
The earlier `[Unreleased]` line already describes compact active cards; adding
`error` to that line keeps one curated note for the same user-visible change.

## Risks / Trade-offs

- [A failed card loses its explicit status pill] → the red card treatment and
  the «Ошибка синтеза: …» text remain, and the viewer header still shows the
  localized status badge.
- [A non-error status added later would have no badge by default] → accepted;
  the status must be added to the whitelist deliberately, with a spec and test.

## Migration Plan

Presentation-only change; reverting the commit restores the previous badge.

## Open Questions

(none)
