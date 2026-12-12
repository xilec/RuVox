# Delta: word-highlight

## MODIFIED Requirements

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

## ADDED Requirements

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
