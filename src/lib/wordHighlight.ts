import type { WordTimestamp } from './tauri';
import { cpLen } from './wordSpans';
import { hasHighlightApi } from './highlightSupport';

const HIGHLIGHT_CLASS = 'word-highlight';

/** Registry name of the painted word (CSS Custom Highlight API). */
export const HIGHLIGHT_NAME = 'ruvox-current-word';

/**
 * Binary search: find the index of the timestamp active at `positionSec`
 * (active when `start <= positionSec < end`).
 *
 * `timestamps` MUST be sorted by `start` ascending and non-overlapping —
 * the search silently misses matches otherwise. All producers (ttsd,
 * silero-native, teratts, gigaedge) emit sorted, contiguous lists; the sorted
 * invariant is asserted in dev builds where timestamps are loaded (see
 * {@link debugAssertSortedTimestamps}).
 *
 * A position in a gap between words resolves to the closest upcoming word:
 * by the loop invariant every word before `lo` has `end <= positionSec`
 * and every word from `lo` on has `start > positionSec`, so the next word
 * lights up ahead of its interval instead of the highlight blinking out
 * during the pause. Returns -1 only when the position is at or past the
 * last word's `end` (or the list is empty).
 */
export function findActiveTimestamp(
  timestamps: WordTimestamp[],
  positionSec: number,
): number {
  if (timestamps.length === 0) return -1;

  let lo = 0;
  let hi = timestamps.length - 1;

  while (lo <= hi) {
    const mid = (lo + hi) >>> 1;
    const ts = timestamps[mid];
    if (positionSec < ts.start) {
      hi = mid - 1;
    } else if (positionSec >= ts.end) {
      lo = mid + 1;
    } else {
      return mid;
    }
  }

  // Gap between words — highlight the closest upcoming word.
  return lo < timestamps.length ? lo : -1;
}

/**
 * Dev-only assertion of the sorted-by-`start` half of the invariant
 * {@link findActiveTimestamp} relies on (the other half — non-overlapping
 * intervals — is guaranteed by all current producers and not checked here).
 * Logs a console assertion for every
 * out-of-order pair; no-op in production builds. Call once per timestamp
 * load — the list does not change between `playback_position` events, so
 * checking per event would be waste.
 */
export function debugAssertSortedTimestamps(
  timestamps: WordTimestamp[],
): void {
  if (!import.meta.env.DEV) return;
  for (let i = 1; i < timestamps.length; i++) {
    console.assert(
      timestamps[i].start >= timestamps[i - 1].start,
      `word timestamps must be sorted by start; ` +
        `entry at index ${i} starts at ${timestamps[i].start} ` +
        `after ${timestamps[i - 1].start}`,
    );
  }
}

/**
 * One rendered word: its codepoint range in the original text plus the text
 * node positions a `Range` can be built from. A word split across inline
 * elements (e.g. `**cur**rent`) still yields one segment, spanning nodes.
 */
interface WordSegment {
  cpStart: number;
  cpEnd: number;
  startNode: Text;
  startOffset: number;
  endNode: Text;
  endOffset: number;
  /** Element that carries the anchor (the class fallback paints it). */
  anchor: HTMLElement;
}

export type WordIndex = WordSegment[];

/**
 * Build the word index for a rendered content generation.
 *
 * The renderers emit `data-orig-start` / `data-orig-end` anchors over the runs
 * they can locate in the source exactly. An anchor whose text is as long as
 * its codepoint range is a *run*: its words are derived by scanning the text
 * (this is where plain-mode lines and markdown text tokens land, which keeps
 * the DOM small). Any other anchor is a single word carrying its own range
 * (an HTML-mode word span, an entity-expanded markdown token, or a per-word
 * anchor emitted for the class fallback).
 *
 * Call once per content generation; the returned segments are invalidated by
 * any DOM replacement. One `querySelectorAll` happens here, on the render
 * path, never on the playback path.
 */
export function buildWordIndex(container: HTMLElement): WordIndex {
  const segments: WordIndex = [];
  const anchors = container.querySelectorAll<HTMLElement>('[data-orig-start]');
  for (const anchor of anchors) {
    const startCp = Number(anchor.dataset.origStart);
    const endCp = Number(anchor.dataset.origEnd);
    if (!Number.isFinite(startCp) || !Number.isFinite(endCp) || endCp <= startCp) {
      continue;
    }
    const nodes = textNodesIn(anchor);
    if (nodes.length === 0) continue;
    const textCp = nodes.reduce((sum, node) => sum + cpLen(node.data), 0);
    const isAtom = anchor.dataset.origAtom === 'true';
    if (!isAtom && textCp === endCp - startCp) {
      appendRunSegments(segments, nodes, startCp, anchor);
      continue;
    }
    // One word per anchor: the text length cannot be used to derive offsets
    // (whitespace collapsed, entity expanded), so the anchor's range is the
    // word's range.
    const first = nodes[0];
    const last = nodes[nodes.length - 1];
    segments.push({
      cpStart: startCp,
      cpEnd: endCp,
      startNode: first,
      startOffset: 0,
      endNode: last,
      endOffset: last.data.length,
      anchor,
    });
  }
  return segments;
}

/**
 * Codepoint range -> painted `Range`.
 *
 * Binary-search the first segment that overlaps `[startCp, endCp)` and extend
 * to the last overlapping one, so a timestamp covering several rendered words
 * (`1 000`, `т. д.`) paints all of them. Returns null when nothing overlaps
 * (text past the last word, a run without anchors).
 */
export interface WordLocation {
  range: Range;
  /** Anchor element of the first covered word (class fallback target). */
  anchor: HTMLElement;
}

export function findWordRange(
  index: WordIndex,
  startCp: number,
  endCp: number,
): WordLocation | null {
  if (index.length === 0 || endCp <= startCp) return null;

  let lo = 0;
  let hi = index.length - 1;
  let first = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >>> 1;
    if (index[mid].cpEnd > startCp) {
      first = mid;
      hi = mid - 1;
    } else {
      lo = mid + 1;
    }
  }
  if (first < 0 || index[first].cpStart >= endCp) return null;

  let last = first;
  while (last + 1 < index.length && index[last + 1].cpStart < endCp) {
    last += 1;
  }

  const start = index[first];
  const end = index[last];
  const range = document.createRange();
  range.setStart(start.startNode, start.startOffset);
  range.setEnd(end.endNode, end.endOffset);
  return { range, anchor: start.anchor };
}

/**
 * Painter of the active word.
 *
 * With the CSS Custom Highlight API the painter owns one registry entry and one
 * long-lived `Range` inside it: a word change only moves the range's boundaries,
 * so no node, attribute or class of the rendered content is written, and a range
 * whose nodes were replaced by a re-render paints nothing. `clear()` collapses
 * that range and drops the entry; the next `paint()` registers a fresh one. It is
 * idempotent, so every reset path can call it blindly.
 *
 * Without the API the painter falls back to the `word-highlight` class on the
 * word's anchor, remembering the painted element itself (not an index into a
 * reloaded timestamp list) and clearing before every repaint.
 */
export interface WordPainter {
  paint(location: WordLocation): void;
  clear(): void;
}

export function createWordPainter(): WordPainter {
  if (hasHighlightApi()) {
    // One long-lived Range inside one registered Highlight. WebKit repaints a
    // live range when its boundaries move (bug 262168), but replacing the
    // registry entry with a fresh Highlight on every word leaves the previous
    // word painted: "set()" on an already registered name invalidates neither
    // the replaced range nor the new one
    // (https://bugs.webkit.org/show_bug.cgi?id=321567).
    let range: Range | null = null;
    let highlight: Highlight | null = null;
    return {
      paint(location) {
        const next = location.range;
        if (!range || !highlight) {
          range = document.createRange();
          range.setStart(next.startContainer, next.startOffset);
          range.setEnd(next.endContainer, next.endOffset);
          highlight = new Highlight(range);
          CSS.highlights.set(HIGHLIGHT_NAME, highlight);
          return;
        }
        if (CSS.highlights.get(HIGHLIGHT_NAME) !== highlight) {
          // The entry was removed or replaced under us: restore it, but never
          // call set() on a live name — that is the broken repaint path.
          range.collapse(true);
          CSS.highlights.delete(HIGHLIGHT_NAME);
          CSS.highlights.set(HIGHLIGHT_NAME, highlight);
        }
        // Moving the boundaries of the already registered range is the path
        // that invalidates both the old and the new word.
        range.setStart(next.startContainer, next.startOffset);
        range.setEnd(next.endContainer, next.endOffset);
      },
      clear() {
        // Collapse first: the live-range change repaints the word it covered,
        // then the registry entry goes away so the cleared state is visible to
        // callers. Deleting alone can leave the painted pixels behind
        // (https://bugs.webkit.org/show_bug.cgi?id=305649).
        range?.collapse(true);
        CSS.highlights.delete(HIGHLIGHT_NAME);
        range = null;
        highlight = null;
      },
    };
  }
  let painted: HTMLElement | null = null;
  return {
    paint(location) {
      if (painted && painted !== location.anchor) {
        painted.classList.remove(HIGHLIGHT_CLASS);
      }
      location.anchor.classList.add(HIGHLIGHT_CLASS);
      painted = location.anchor;
    },
    clear() {
      painted?.classList.remove(HIGHLIGHT_CLASS);
      painted = null;
    },
  };
}

/**
 * Scroll the painted word into view when it is outside the viewport.
 * `block: 'nearest'` keeps a word that is already visible from moving.
 */
export function scrollToRange(range: Range): void {
  if (typeof range.getBoundingClientRect !== 'function') return;
  const rect = range.getBoundingClientRect();
  if (rect.width === 0 && rect.height === 0) return;
  const viewportHeight =
    window.innerHeight || document.documentElement.clientHeight;
  if (rect.top >= 0 && rect.bottom <= viewportHeight) return;
  const start = range.startContainer;
  const element =
    start.nodeType === Node.ELEMENT_NODE
      ? (start as Element)
      : start.parentElement;
  element?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
}
function isHiddenMathText(node: Text): boolean {
  let parent: Node | null = node.parentNode;
  while (parent) {
    if (parent instanceof Element && parent.classList.contains('katex-mathml')) {
      return true;
    }
    parent = parent.parentNode;
  }
  return false;
}

function textNodesIn(root: Element): Text[] {
  const nodes: Text[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node = walker.nextNode();
  while (node) {
    if (node.nodeValue && !isHiddenMathText(node as Text)) nodes.push(node as Text);
    node = walker.nextNode();
  }
  return nodes;
}

interface TextPosition {
  node: Text;
  offset: number;
  cp: number;
}

/** Split a length-consistent run anchor into word segments. */
function appendRunSegments(
  segments: WordIndex,
  nodes: Text[],
  startCp: number,
  anchor: HTMLElement,
): void {
  let cp = startCp;
  let wordStart: TextPosition | null = null;
  let wordEnd: TextPosition | null = null;

  const flush = (): void => {
    if (wordStart && wordEnd) {
      segments.push({
        cpStart: wordStart.cp,
        cpEnd: wordEnd.cp,
        startNode: wordStart.node,
        startOffset: wordStart.offset,
        endNode: wordEnd.node,
        endOffset: wordEnd.offset,
        anchor,
      });
    }
    wordStart = null;
    wordEnd = null;
  };

  for (const node of nodes) {
    const data = node.data;
    let offset = 0;
    while (offset < data.length) {
      const codePoint = data.codePointAt(offset) as number;
      const char = String.fromCodePoint(codePoint);
      if (/\s/.test(char)) {
        flush();
      } else {
        if (!wordStart) wordStart = { node, offset, cp };
        wordEnd = { node, offset: offset + char.length, cp: cp + 1 };
      }
      cp += 1;
      offset += char.length;
    }
  }
  flush();
}
