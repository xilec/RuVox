## Context

The queue already supports selection, a context menu, a per-entry status badge
and a search filter. The task adds an important flag that the user can set on
any entry (including one still synthesizing) and, optionally, a duplicated
block of important entries at the top of the list.

## Goals / Non-Goals

**Goals:**

- Mark/unmark an entry as important from the card and from the context menu.
- Show important entries first as a duplicated block, behind a setting that is
  on by default.
- Keep the star visually separate from Play (Play top-right, star bottom-right).
- Persist the flag without a history migration.

**Non-Goals:**

- Moving important entries out of the general list.
- Changing playback, synthesis, search or deletion behavior.

## Decisions

### Flag on TextEntry, command through patch_entry

`important: bool` with `#[serde(default)]` keeps old `history.json` files
readable. `set_entry_important` goes through the existing `patch_entry` helper,
so it applies under the storage lock and emits `entry_updated` — the same path
as title, note and display mode. Rejected: storing the flag in `UIConfig` — it
is per-entry data, not a global preference.

### Star at the bottom-right, Play at the top-right

The user asked for the star in the bottom-right corner and the Play button in
the top-right, with a visible gap between them. The card keeps Play in its
right-hand actions column and renders the star in a separate bottom row; the
star is dimmed (opacity) until hover/selection or when the entry is important.

### Duplicated block behind a setting

With `important_entries_on_top` on, the queue renders the «Важное» caption,
the important cards, a divider, and then the full list (important entries
stay in it, so their usual position is not lost). The setting lives in
«Интерфейс» and defaults to `true`. Rejected: moving important entries to the
top — it would break the newest-first order the user expects for the rest.

### Same card component for both placements

Important entries appear twice; `QueueItem` receives the entry and renders the
same controls. React keys are prefixed (`important-`) for the top copy so the
two lists do not collide.

## Risks / Trade-offs

- [Duplicate cards can confuse keyboard navigation] → the list order and
  selection handlers are unchanged; the selected id highlights both copies.
- [A star click could select or play] → the star calls `stopPropagation()` and
  never triggers `onSelect`/`onPlay`.
- [Old histories] → the field defaults to `false` and round-trips.

## Migration Plan

Additive only: the new field defaults on read, no storage migration is needed.
Rollback is a revert of the component, command, settings and docs.

## Open Questions

None.
