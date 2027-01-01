## Context

The viewer header (#353) has three stacked rows: title, note, and a metadata
row that also holds the viewer controls (#354/#357). The metadata row repeats
the status shown on the queue card (a ready entry shows «Готово» in both
places). The chosen direction is a compact metadata chip at the right of the
title line with a popover for the date and voice, while the note area and the
viewer controls share the second row.

## Goals / Non-Goals

**Goals:**

- Keep the base header to two rows (title line plus controls row).
- Keep every metadata value (date, status, engine, voice) reachable from the
  header.
- Stop duplicating the ready status from the queue card.
- Let the title keep as much width as possible: the chip is compact and does
  not grow with the date or voice.

**Non-Goals:**

- Changing queue cards, IPC or stored data.
- Restyling the viewer controls or reading typography.
- Changing title/note edit semantics.

## Decisions

### Metadata chip at the right end of the title line

The chip is a `UnstyledButton` summarising the engine (placeholder «не
озвучено» without a snapshot) and, for non-ready statuses, the localized
status in front of it (a spinner while `processing`, red text for `error`).
Its accessible name carries the same summary. Activating the chip opens a
Mantine `Popover` with two labelled rows: date added and voice (placeholder
«—» without a snapshot). Rejected: one long metadata line opposite the title
— it kept everything visible at once but took about 300 px from the title on
the default 900 px window (viewer pane about 620 px); the chip is much
narrower. Rejected: moving «Добавить заметку» into the title line — the
metadata row would still exist and the note action would compete with the
title's edit affordances.

### Ready status omitted

The queue card already has the «Готово» badge and the player signals
readiness; the header shows the status only for non-ready states, and the
popover does not repeat it either. Rejected: keeping the status in the
popover for completeness — it would reintroduce the duplication the owner
asked to remove.

### Note area and controls share the controls row

The second row is a wrapping flex row: the note area (affordance, clamped
note or editor) takes the left with `flex: 1 1 220px`, the controls sit at
the right end with `margin-left: auto` and wrap below the note when they do
not fit. Rejected: keeping the note on its own row — the base state would
stay three rows. The note still renders under the title, so reading order is
unchanged.

### Popover, not inline disclosure

Mantine `Popover` with `position="bottom-end"`, an arrow, `withinPortal` and
a zero-duration transition, so opening it never shifts the header layout or
the reading area.

## Risks / Trade-offs

- [Long engine name plus non-ready status plus a long title exceeds the pane]
  → the chip stays `flex-shrink: 0` and single-line; the title truncates first.
- [Users miss the date and voice now behind a click] → the chip is a visible
  button with a chevron and the accessible name «Метаданные записи», and the
  popover carries localized row labels.
- [The ready status disappears from the header] → the queue card badge and
  the player remain; this is the intended de-duplication.
- [Narrow panes wrap the controls below the note] → the row keeps the
  existing wrap behavior; the no-note row still fits at the default window
  width.

## Migration Plan

UI-only: no stored data, config or IPC changes. Rollback is a revert of the
component, CSS, tests and docs; old and new entries render through the same
fields.

## Open Questions

None.
