# Word Highlight Specification

## Purpose

Covers word-level highlighting of the displayed text synchronized with audio
playback: loading word timestamps, mapping playback positions to the active
word, applying and clearing the highlight, auto-scrolling, and the lifecycle
of the highlight across pause, stop, entry switches, and display-mode
switches.
## Requirements
### Requirement: Timestamp loading

When playback of an entry starts, the system SHALL load that entry's
`WordTimestamp[]` via the `get_timestamps` command. The system SHALL also
prefetch timestamps as soon as the selected entry has a `timestamps_path`,
so highlighting works even when the `playback_started` event races the
frontend event subscription. Timestamps SHALL be cached per entry and
refetched when the playing entry changes.

#### Scenario: Highlight starts with autoplay

- GIVEN an entry whose timestamps exist on disk and playback starts
  automatically (read-now add)
- WHEN the first `playback_position` events arrive
- THEN the active word is highlighted without requiring a stop/play cycle

### Requirement: Highlight application and styling

The system SHALL locate the rendered span whose `data-orig-start` /
`data-orig-end` range matches the active timestamp's `original_pos`
(preferring an exact match, falling back to the smallest containing span)
and add the `word-highlight` CSS class to it, removing the class from the
previously highlighted span. The `data-orig-start` / `data-orig-end`
attributes SHALL be expressed in Unicode codepoints, matching the
codepoint-based `char_map` contract of the position-mapping spec — an
astral-plane character (occupying two UTF-16 code units) SHALL advance the
offsets by exactly 1. The highlight background SHALL be
`rgba(255, 213, 0, 0.45)` in light mode and `rgba(255, 213, 0, 0.3)` in dark
mode (via the `--ruvox-highlight-bg` token), with an 80 ms transition.

#### Scenario: Highlight moves to the next word

- GIVEN word N is highlighted
- WHEN playback advances into word N+1
- THEN the `word-highlight` class moves from word N's span to word N+1's
  span

#### Scenario: Offsets after an astral character

- GIVEN the source text "Привет 🌍 мир" rendered for the viewer
- WHEN the span attributes are computed
- THEN the span for "🌍" carries `data-orig-start` / `data-orig-end` = 7 / 8
  and the span for "мир" carries 9 / 12 (codepoints), so a timestamp whose
  `original_pos` points at "мир" matches it exactly

### Requirement: Auto-scroll

When the newly highlighted span lies outside the visible viewport, the
system SHALL scroll it into view (`scrollIntoView`, nearest block, smooth
behavior). Spans already visible MUST NOT trigger scrolling.

#### Scenario: Active word off-screen

- GIVEN a long entry and playback reaching a word below the fold
- WHEN that word becomes active
- THEN the viewer scrolls so the highlighted word is visible

### Requirement: Highlight lifecycle

The system SHALL clear the highlight and reset the cached timestamps when
playback stops or finishes, when a different entry is selected, or when the
display mode is switched. Pausing SHALL keep the current highlight visible.
After an entry or mode switch the viewer SHALL re-subscribe to playback
events so highlighting resumes for the new context. Highlighting SHALL work
in `plain`, `markdown`, and `html` modes: in `html` mode the rendered word
spans carry offsets in the extracted text (`original_text`), which is the
same coordinate space as the timestamps' `original_pos`.

#### Scenario: Pause keeps the highlight

- GIVEN a word is highlighted during playback
- WHEN the user pauses
- THEN the highlight remains on the current word

#### Scenario: Stop clears the highlight

- GIVEN a word is highlighted
- WHEN playback stops or finishes
- THEN all `word-highlight` classes are removed from the viewer

#### Scenario: HTML mode highlights the spoken word

- GIVEN an HTML-ingested entry is playing and the viewer is in HTML mode
- WHEN a `playback_position` event arrives
- THEN the word whose span matches the active timestamp's `original_pos` is highlighted

### Requirement: Approximate word timestamps from an engine without native alignment

An engine that exposes no native word alignment SHALL be allowed to produce
approximate word timestamps, provided the producer guarantees the existing
highlight invariants: the list is sorted by `start` ascending, every word has
`start < end`, consecutive words do not overlap, and the last `end` is at most
the audio duration. Sentence boundaries SHALL be exact (each sentence is
synthesized as its own bounded chunk, so its audio range is known); word
boundaries inside a sentence MAY be approximate, and the producing engine's
capability spec SHALL document the approximation and its typical lag.

A mixed-language utterance SHALL produce one timestamp list for the whole
utterance: the engine offsets each language segment's words by the audio and
codepoint position already produced, so the highlight crosses a language
boundary without a reset, gap or overlap. The mapped `original_pos` ranges
SHALL stay inside the original document.

The highlighting behavior SHALL NOT change: the active word is still found by
binary search over `start`, a position in a gap still resolves to the closest
upcoming word, and a position at or past the last word's `end` still produces
no active word.

#### Scenario: Approximate timestamps drive the highlight

- GIVEN an entry whose timestamps come from an engine without native alignment
- WHEN playback positions arrive
- THEN the active word is highlighted by the same binary search as for exact
  timestamps, and sentence boundaries land on the chunk boundaries

#### Scenario: Producer invariants are asserted on load

- GIVEN a timestamps file whose entries are not sorted or overlap
- WHEN the timestamps are loaded in a development build
- THEN the invariant assertion fails instead of the highlight silently
  missing matches

#### Scenario: Documented lag does not break the highlight

- GIVEN word boundaries that lag the spoken audio by 0.2–0.4 s
- WHEN the position falls inside a word's interval or in the pause after it
- THEN the word stays highlighted while it is spoken, and the next word is
  highlighted ahead of its interval in the pause

#### Scenario: Highlight crosses a language boundary

- GIVEN an entry with Russian, English and Russian segments
- WHEN playback moves from the last Russian word into the English word
- THEN the English word is highlighted at its absolute timestamp and the
  following Russian word continues without a gap or overlap

### Requirement: Timestamp producers exclude Piper
Word timestamps SHALL be produced by the remaining engine adapters. Legacy Piper timestamp files SHALL still load for old entries.

#### Scenario: legacy timestamps still load
- **GIVEN** an old entry with a timestamp file produced by Piper
- **WHEN** the viewer loads timestamps
- **THEN** word highlighting works from that file, and no new synthesis writes Piper timestamps

### Requirement: Active word detection (Piper retired)
On every `playback_position` event the system SHALL binary-search the
timestamp active at `position_sec` (a timestamp `t` is active when
`t.start <= position_sec < t.end`). A position falling in a gap between
words SHALL resolve to the closest upcoming word, so the next word is
highlighted ahead of its interval instead of the highlight blinking out
during a pause; only a position at or past the last word's `end` SHALL
produce no active word. The timestamp list MUST be sorted by `start`
ascending — the binary search silently misses matches otherwise; all
SHALL be asserted in development builds when timestamps are loaded.
Highlighting SHALL update only when the active word index changes, and MUST
be ignored when the event's `entry_id` does not match the displayed entry.

#### Scenario: Word under playback position

- GIVEN timestamps for the playing entry and a `playback_position` event
- WHEN `position_sec` falls inside a word's `[start, end)` interval
- THEN exactly that word's span receives the highlight

#### Scenario: Gap between words highlights the upcoming word

- GIVEN timestamps with a pause between word N and word N+1
- WHEN `position_sec` falls inside that gap
- THEN word N+1's span receives the highlight ahead of its interval

#### Scenario: Position past the last word

- GIVEN timestamps for the playing entry
- WHEN `position_sec` is at or past the last word's `end`
- THEN no span is highlighted

#### Scenario: Unsorted timestamps flagged in development

- GIVEN a development build and a `WordTimestamp[]` that is not sorted by
  `start`
- WHEN the timestamps are loaded for highlighting
- THEN a console assertion flags the violated invariant

#### Scenario: Event for another entry

- GIVEN the viewer displays entry A while entry B is playing
- WHEN a `playback_position` event for entry B arrives
- THEN no highlight changes in the viewer

