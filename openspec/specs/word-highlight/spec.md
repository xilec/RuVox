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

The system SHALL locate the active timestamp's `original_pos` codepoint range in the
rendered content through the index described in «Locating the active word in rendered
content» and paint that range by registering it as a `Range` under the
`ruvox-current-word` name in `CSS.highlights`. Painting and clearing MUST NOT add,
remove or edit any node, attribute or class in the rendered content. When the
timestamp's range covers several rendered runs, the registered range SHALL span all of
them. The `data-orig-start` / `data-orig-end` attributes SHALL be expressed in Unicode
codepoints, matching the codepoint-based `char_map` contract of the position-mapping
spec — an astral-plane character (occupying two UTF-16 code units) SHALL advance the
offsets by exactly 1. The highlight SHALL be styled by a `::highlight
(ruvox-current-word)` rule using the `--ruvox-highlight-bg` token; the rule is
document-wide because the registry is document-wide and only the viewer registers
ranges. Only the properties a highlight pseudo-element accepts apply, so the mark has
no border radius and no color transition. Clearing SHALL delete the registry entry,
which is a no-op when the entry is absent.

#### Scenario: Highlight moves to the next word

- GIVEN word N is highlighted
- WHEN playback advances into word N+1
- THEN the registry holds exactly one range, covering word N+1, and word N is no
  longer covered

#### Scenario: Offsets after an astral character

- GIVEN the source text "Привет 🌍 мир" rendered for the viewer
- WHEN the rendered anchors are computed
- THEN the content exposes offset 7 / 8 for "🌍" and 9 / 12 for "мир"
  (codepoints), so a timestamp whose `original_pos` points at "мир" resolves to it
  exactly

### Requirement: Auto-scroll

When the active word's painted range lies outside the visible viewport, the system
SHALL scroll it into view (`scrollIntoView`, nearest block, smooth behavior) using the
element that contains the range's start. Words already visible MUST NOT trigger
scrolling.

#### Scenario: Active word off-screen

- GIVEN a long entry and playback reaching a word below the fold
- WHEN that word becomes active
- THEN the viewer scrolls so the highlighted word is visible

### Requirement: Highlight lifecycle

The system SHALL delete the registry entry and reset the cached timestamps when
playback stops or finishes, when a different entry is selected, when the display mode
is switched, when `playback_started` arrives (start and resume), and on unmount.
Clearing SHALL be idempotent, so any sequence of those events leaves at most one
painted range and none after stop or finish. Pausing SHALL keep the current highlight
visible. After an entry or mode switch the viewer SHALL re-subscribe to playback events
so highlighting resumes for the new context. Highlighting SHALL work in `plain` and
`markdown` modes and in `html` mode when the entry has stored markup: there every word
carries its own anchor whose offsets are in the extracted text (`original_text`), the
same coordinate space as the timestamps' `original_pos`. An HTML entry whose source was
inferred from content has no stored markup, so its whitespace-collapsed anchors do not
match `original_pos`; the viewer SHALL not paint it rather than paint the wrong word.

#### Scenario: Pause keeps the highlight

- GIVEN a word is highlighted during playback
- WHEN the user pauses
- THEN the highlight remains on the current word

#### Scenario: Stop clears the highlight

- GIVEN a word is highlighted
- WHEN playback stops or finishes
- THEN the registry holds no `ruvox-current-word` entry

#### Scenario: HTML mode highlights the spoken word

- GIVEN an HTML-ingested entry is playing and the viewer is in HTML mode
- WHEN a `playback_position` event arrives
- THEN the word whose anchor matches the active timestamp's `original_pos` is painted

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

### Requirement: Locating the active word in rendered content

The viewer SHALL build an index of the rendered word ranges once per content
generation: walk the `data-orig-*` anchors in document order, derive one segment per
word (codepoint start, codepoint end, text node, node offsets), and keep it sorted by
start. A run anchor whose offset span equals its codepoint length SHALL be split into
words by accumulating positions; any other anchor SHALL be treated as one word with its
own range. A word change SHALL be resolved by binary search over the segments and MUST
NOT run `querySelectorAll` on the position path. Anchors SHALL cover the narrated text
of the renderers: inline code spans, fenced code blocks and raw inline HTML
(`html: false`) carry anchors when their verbatim source text can be located, and
markdown tokens containing HTML entities or backslash escapes SHALL be located through
a decoded source skeleton (a per-render copy of the source with entities decoded and
escapes removed, plus a skeleton-to-source codepoint table), so those words are painted
instead of silently skipped. Code spans and fenced blocks are located in the raw source
because their text is kept verbatim. A mermaid fence is replaced by the rendered
diagram and keeps no anchors; an indented code block whose source text cannot be
recovered is rendered without anchors rather than with wrong ones; a multi-line fence
nested in a blockquote or list is not a contiguous source slice and stays anchor-free
(a single-line body is still located). A timestamp whose
range covers several whitespace-separated rendered words SHALL paint all of them.

#### Scenario: Inline code and code blocks are painted

- GIVEN a markdown entry with an inline code span and a fenced code block
- WHEN playback reaches a word inside either of them
- THEN the word is painted, because those runs carry anchors too

#### Scenario: Text with HTML entities is painted

- GIVEN a markdown line `Привет &amp; мир` whose rendered text decodes the entity
- WHEN playback reaches the word after the entity
- THEN the word is painted at its source offsets, with no shift caused by the entity

#### Scenario: Timestamp spanning two rendered words

- GIVEN a spoken token whose `original_pos` covers `1 000` as one range
- WHEN that timestamp becomes active
- THEN one painted range covers both rendered words

### Requirement: Paint never mutates the rendered content

The viewer MUST NOT add, remove or edit a node, attribute or class in the rendered
content while painting, clearing or rebuilding the index. The index SHALL be rebuilt
after every content generation, and a registered range from the previous generation
SHALL be deleted first. A range whose text nodes were replaced by a re-render paints
nothing; the next position event SHALL paint the correct word.

#### Scenario: Re-render while playing

- GIVEN a word is painted and the entry content is re-rendered (display-mode switch)
- WHEN the next `playback_position` event arrives
- THEN exactly one word of the new content is painted and no mark survives from the
  previous content

#### Scenario: No mutation during playback

- GIVEN a MutationObserver over the viewer content
- WHEN playback paints successive words
- THEN the observer records no added, removed or edited node in the rendered text

### Requirement: Fallback without the CSS Custom Highlight API

When `CSS.highlights` or `Highlight` is unavailable, the renderers SHALL emit one
anchor per word and the viewer SHALL paint by adding the `word-highlight` class to the
active word's anchor, removing it from the previously painted element by reference.
Every reset path SHALL clear the class before rebuilding, so the fallback leaves no
stale mark for any exit sequence of the lifecycle requirement.

#### Scenario: Fallback paints and clears

- GIVEN an engine without `CSS.highlights`
- WHEN a word is painted and playback is then paused, resumed, stopped and the entry
  is switched
- THEN at most one anchor carries `word-highlight` at any moment and none after stop

### Requirement: Rendered math is one highlight atom

The word index SHALL treat an anchor carrying `data-orig-atom="true"` as one
segment regardless of its visible text length. It SHALL ignore text nodes
inside `.katex-mathml` so hidden MathML is not indexed as narrated text. A
timestamp range overlapping a math atom SHALL paint the whole formula's
visible KaTeX HTML, and the class fallback SHALL paint the atom's wrapper
element. The index SHALL continue to treat a non-atom anchor with a text
length equal to its source range as a run and split it into words.

#### Scenario: Formula anchor is one segment

- GIVEN a `data-orig-atom="true"` anchor over the range 5-20 whose visible
  text has several words
- WHEN the word index is built
- THEN it contains one segment for 5-20 and a timestamp range inside the
  formula resolves to that whole wrapper

#### Scenario: Hidden MathML is not indexed

- GIVEN a KaTeX formula with a MathML block and visible `.katex-html` text
- WHEN the word index is built
- THEN it does not contain text nodes from `.katex-mathml`, and the painted
  range targets the visible KaTeX HTML

#### Scenario: Class fallback paints the formula wrapper

- GIVEN an engine without the CSS Custom Highlight API and a math atom
- WHEN a timestamp overlaps the formula
- THEN the atom's wrapper element receives the `word-highlight` class and
  the class is removed again when playback clears

