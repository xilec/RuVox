// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { WordTimestamp } from './tauri';
import {
  buildWordIndex,
  createWordPainter,
  debugAssertSortedTimestamps,
  findActiveTimestamp,
  findWordRange,
  scrollToRange,
  HIGHLIGHT_NAME,
} from './wordHighlight';

const HIGHLIGHT_CLASS = 'word-highlight';

function ts(start: number, end: number, origStart = 0, origEnd = 0): WordTimestamp {
  return { word: 'w', start, end, original_pos: [origStart, origEnd] };
}

describe('findActiveTimestamp', () => {
  const severalIntervals = [ts(0, 1), ts(1, 2), ts(2, 3), ts(3, 4), ts(4, 5)];

  it.each([
    {
      name: 'returns -1 for an empty timestamp list',
      list: [] as WordTimestamp[],
      pos: 0,
      expected: -1,
    },
    {
      name: 'before the first timestamp, highlights the upcoming first word',
      list: [ts(1, 2)],
      pos: 0,
      expected: 0,
    },
    {
      name: 'returns -1 when position is after the last timestamp',
      list: [ts(0, 1)],
      pos: 5,
      expected: -1,
    },
    {
      name: 'matches the interval start (inclusive lower bound)',
      list: [ts(1, 2)],
      pos: 1,
      expected: 0,
    },
    {
      name: 'matches strictly inside the interval',
      list: [ts(1, 2)],
      pos: 1.5,
      expected: 0,
    },
    {
      name: 'at the interval end of the last word, no upcoming word remains',
      list: [ts(1, 2)],
      pos: 2,
      expected: -1,
    },
    {
      name: 'at a contiguous boundary, attributes the shared instant to the later interval',
      list: [ts(0, 1), ts(1, 2)],
      pos: 1,
      expected: 1,
    },
    {
      name: 'in a gap between intervals, highlights the closest upcoming word',
      list: [ts(0, 1), ts(2, 3)],
      pos: 1.5,
      expected: 1,
    },
    {
      name: 'in a gap among several intervals, picks the immediate next word',
      list: [ts(0, 1), ts(2, 3), ts(4, 5)],
      pos: 1.5,
      expected: 1,
    },
    {
      name: 'finds the interval at the start among several intervals',
      list: severalIntervals,
      pos: 0,
      expected: 0,
    },
    {
      name: 'finds the interval in the middle among several intervals',
      list: severalIntervals,
      pos: 2.5,
      expected: 2,
    },
    {
      name: 'finds the interval at the end among several intervals',
      list: severalIntervals,
      pos: 4.999,
      expected: 4,
    },
    {
      name: 'never matches a zero-duration interval (start === end is unreachable)',
      list: [ts(1, 1)],
      pos: 1,
      expected: -1,
    },
    {
      // findActiveTimestamp is a binary search: it assumes timestamps are
      // sorted ascending by start. If that invariant is violated, the real
      // match can be missed entirely — here index 2 genuinely contains
      // position 0.5, but the search prunes it away and falls through to
      // the upcoming-word fallback, returning index 0 (also wrong: word
      // 0 is 100+ seconds away).
      // This case pins down current (surprising) behavior; it does not
      // assert that 0 is the "right" answer.
      name: 'documents current behavior when timestamps are not sorted ascending',
      list: [ts(100, 101), ts(102, 103), ts(0, 1), ts(104, 105)],
      pos: 0.5,
      expected: 0,
    },
  ])('$name', ({ list, pos, expected }) => {
    expect(findActiveTimestamp(list, pos)).toBe(expected);
  });
});

describe('debugAssertSortedTimestamps', () => {
  // Without this a failing expect would leak the console.assert mock into
  // the rest of the file (vitest restoreMocks defaults to false).
  afterEach(() => {
    vi.restoreAllMocks();
  });

  /** console.assert(condition, …) fires per pair — count the failing ones. */
  function failedAssertions(spy: ReturnType<typeof vi.spyOn>) {
    return spy.mock.calls.filter(([condition]) => condition === false);
  }

  it('stays silent on sorted timestamps', () => {
    const assertSpy = vi.spyOn(console, 'assert').mockImplementation(() => {});
    debugAssertSortedTimestamps([ts(0, 1), ts(1, 2), ts(2, 3)]);
    expect(failedAssertions(assertSpy)).toHaveLength(0);
  });

  it('tolerates equal starts (non-decreasing order is enough)', () => {
    const assertSpy = vi.spyOn(console, 'assert').mockImplementation(() => {});
    debugAssertSortedTimestamps([ts(0, 1), ts(0.5, 2), ts(2, 3)]);
    expect(failedAssertions(assertSpy)).toHaveLength(0);
  });

  it('flags every out-of-order pair', () => {
    const assertSpy = vi.spyOn(console, 'assert').mockImplementation(() => {});
    debugAssertSortedTimestamps([ts(0, 1), ts(5, 6), ts(2, 3), ts(1, 4)]);
    expect(failedAssertions(assertSpy)).toHaveLength(2);
  });
});

describe('buildWordIndex / findWordRange', () => {
  let container: HTMLElement;

  beforeEach(() => {
    document.body.innerHTML = '';
    container = document.createElement('div');
    document.body.appendChild(container);
  });

  function addAnchor(start: number, end: number, html: string): HTMLElement {
    const span = document.createElement('span');
    span.dataset.origStart = String(start);
    span.dataset.origEnd = String(end);
    span.innerHTML = html;
    container.appendChild(span);
    return span;
  }

  it('splits a length-consistent run anchor into words with codepoint offsets', () => {
    addAnchor(0, 10, 'привет мир');
    const index = buildWordIndex(container);
    expect(index.map((segment) => [segment.cpStart, segment.cpEnd])).toEqual([
      [0, 6],
      [7, 10],
    ]);
  });

  it('treats a length-mismatched anchor as one word with its own range', () => {
    // Entity-expanded anchor: five source codepoints of markup, one character.
    addAnchor(7, 12, '&amp;');
    const index = buildWordIndex(container);
    expect(index).toHaveLength(1);
    expect([index[0].cpStart, index[0].cpEnd]).toEqual([7, 12]);
  });

  it('builds one range covering several rendered words', () => {
    addAnchor(5, 10, '1 000');
    const index = buildWordIndex(container);
    expect(findWordRange(index, 5, 10)?.range.toString()).toBe('1 000');
  });

  it('returns null past the last word and for an empty range', () => {
    addAnchor(0, 5, 'привет');
    const index = buildWordIndex(container);
    expect(findWordRange(index, 5, 8)).toBeNull();
    expect(findWordRange(index, 2, 2)).toBeNull();
  });

  it('keeps a word split across inline elements as one segment', () => {
    const anchor = addAnchor(0, 6, '');
    anchor.innerHTML = 'пе<b>ре</b>ход';
    const index = buildWordIndex(container);
    expect(index).toHaveLength(1);
    expect(findWordRange(index, 0, 6)?.range.toString()).toBe('переход');
  });

  it('skips anchors without a finite or ascending range', () => {
    addAnchor(Number.NaN, 3, 'x');
    addAnchor(5, 5, 'y');
    expect(buildWordIndex(container)).toHaveLength(0);
  });

  it('treats a data-orig-atom anchor as one segment even when its text matches the range', () => {
    const anchor = addAnchor(5, 8, 'x y');
    anchor.dataset.origAtom = 'true';
    const index = buildWordIndex(container);
    expect(index).toHaveLength(1);
    expect([index[0].cpStart, index[0].cpEnd]).toEqual([5, 8]);
    expect(findWordRange(index, 6, 7)?.anchor).toBe(anchor);
  });

  it('ignores hidden KaTeX MathML when locating the visible formula text', () => {
    const anchor = addAnchor(0, 5, '');
    anchor.dataset.origAtom = 'true';
    anchor.innerHTML =
      '<span class="katex-mathml"><math><mi>x</mi><annotation>x</annotation></math></span>' +
      '<span class="katex-html">y</span>';
    const index = buildWordIndex(container);
    expect(findWordRange(index, 0, 5)?.range.toString()).toBe('y');
  });
});

describe('createWordPainter', () => {
  function makeLocation(html: string, start: number, end: number) {
    const container = document.createElement('div');
    container.innerHTML = html;
    document.body.appendChild(container);
    const index = buildWordIndex(container);
    const location = findWordRange(index, start, end);
    if (!location) throw new Error('location not found');
    return location;
  }

  beforeEach(() => {
    document.body.innerHTML = '';
  });

  it('paints through the highlight registry and clears it', () => {
    const location = makeLocation(
      '<span data-orig-start="0" data-orig-end="5">привет</span>',
      0,
      5,
    );
    const painter = createWordPainter();
    painter.paint(location);
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(true);
    painter.clear();
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(false);
  });

  it('moves one registered range between words instead of replacing the entry', () => {
    const location1 = makeLocation(
      '<span data-orig-start="0" data-orig-end="5">привет</span>',
      0,
      5,
    );
    const location2 = makeLocation(
      '<span data-orig-start="0" data-orig-end="4">миру</span>',
      0,
      4,
    );
    const painter = createWordPainter();
    painter.paint(location1);
    const entry = CSS.highlights.get(HIGHLIGHT_NAME) as unknown as { ranges: Range[] };
    expect(entry.ranges[0].toString()).toBe('привет');
    painter.paint(location2);
    // WebKit only repaints a highlight through the live range inside it; a
    // fresh registry entry per word leaves the previous word painted.
    expect(CSS.highlights.get(HIGHLIGHT_NAME)).toBe(entry);
    expect(entry.ranges[0].toString()).toBe('миру');
  });

  it('restores the registry entry when it is removed under the painter', () => {
    const location = makeLocation(
      '<span data-orig-start="0" data-orig-end="5">привет</span>',
      0,
      5,
    );
    const painter = createWordPainter();
    painter.paint(location);
    const entry = CSS.highlights.get(HIGHLIGHT_NAME);
    CSS.highlights.delete(HIGHLIGHT_NAME);
    painter.paint(location);
    expect(CSS.highlights.get(HIGHLIGHT_NAME)).toBe(entry);
  });

  it('collapses the painted range before dropping the registry entry', () => {
    const location = makeLocation(
      '<span data-orig-start="0" data-orig-end="5">привет</span>',
      0,
      5,
    );
    const painter = createWordPainter();
    painter.paint(location);
    const entry = CSS.highlights.get(HIGHLIGHT_NAME) as unknown as { ranges: Range[] };

    // The order is load-bearing: delete() alone leaves the painted pixels
    // behind (webkit #305649), so the collapse must repaint first.
    const calls: string[] = [];
    const registry = CSS.highlights as Map<string, Highlight>;
    const originalDelete = registry.delete;
    const originalCollapse = Range.prototype.collapse;
    registry.delete = function (key: string) {
      calls.push(`delete:${key}`);
      return originalDelete.call(registry, key);
    };
    Range.prototype.collapse = function (
      this: Range,
      ...args: Parameters<Range['collapse']>
    ) {
      calls.push('collapse');
      return originalCollapse.apply(this, args);
    };
    try {
      painter.clear();
    } finally {
      registry.delete = originalDelete;
      Range.prototype.collapse = originalCollapse;
    }

    expect(calls).toEqual(['collapse', `delete:${HIGHLIGHT_NAME}`]);
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(false);
    expect(entry.ranges[0].collapsed).toBe(true);
  });

  it('clears without a previous paint', () => {
    const painter = createWordPainter();
    expect(() => painter.clear()).not.toThrow();
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(false);
  });

  it('falls back to the anchor class without the API and leaves no stale mark', () => {
    const location1 = makeLocation(
      '<span data-orig-start="0" data-orig-end="5">привет</span>',
      0,
      5,
    );
    const location2 = makeLocation(
      '<span data-orig-start="0" data-orig-end="4">миру</span>',
      0,
      4,
    );
    const registry = (CSS as unknown as { highlights?: unknown }).highlights;
    const HighlightCtor = (globalThis as { Highlight?: unknown }).Highlight;
    delete (CSS as unknown as { highlights?: unknown }).highlights;
    delete (globalThis as { Highlight?: unknown }).Highlight;
    try {
      const painter = createWordPainter();
      painter.paint(location1);
      expect(document.querySelectorAll(`.${HIGHLIGHT_CLASS}`)).toHaveLength(1);
      painter.paint(location2);
      expect(document.querySelectorAll(`.${HIGHLIGHT_CLASS}`)).toHaveLength(1);
      painter.clear();
      expect(document.querySelectorAll(`.${HIGHLIGHT_CLASS}`)).toHaveLength(0);
    } finally {
      (CSS as unknown as { highlights?: unknown }).highlights = registry;
      (globalThis as { Highlight?: unknown }).Highlight = HighlightCtor;
    }
  });

  it('paints a math atom wrapper through the class fallback', () => {
    const location = makeLocation(
      '<span data-orig-start="5" data-orig-end="20" data-orig-atom="true">' +
        '<span class="katex-mathml"><math><mi>x</mi></math></span>' +
        '<span class="katex-html">x y</span></span>',
      6,
      16,
    );
    const registry = (CSS as unknown as { highlights?: unknown }).highlights;
    const HighlightCtor = (globalThis as { Highlight?: unknown }).Highlight;
    delete (CSS as unknown as { highlights?: unknown }).highlights;
    delete (globalThis as { Highlight?: unknown }).Highlight;
    try {
      const painter = createWordPainter();
      const anchor = document.querySelector('[data-orig-atom="true"]');
      painter.paint(location);
      expect(anchor?.classList.contains(HIGHLIGHT_CLASS)).toBe(true);
      painter.clear();
      expect(anchor?.classList.contains(HIGHLIGHT_CLASS)).toBe(false);
    } finally {
      (CSS as unknown as { highlights?: unknown }).highlights = registry;
      (globalThis as { Highlight?: unknown }).Highlight = HighlightCtor;
    }
  });
});

describe('scrollToRange', () => {
  const originalRect = Range.prototype.getBoundingClientRect;
  const originalScroll = Element.prototype.scrollIntoView;

  beforeEach(() => {
    document.body.innerHTML = '';
  });

  afterEach(() => {
    Range.prototype.getBoundingClientRect = originalRect;
    Element.prototype.scrollIntoView = originalScroll;
  });

  function wordRange(): Range {
    const container = document.createElement('div');
    const span = document.createElement('span');
    span.dataset.origStart = '0';
    span.dataset.origEnd = '5';
    span.textContent = 'привет';
    container.appendChild(span);
    document.body.appendChild(container);
    const index = buildWordIndex(container);
    const location = findWordRange(index, 0, 5);
    if (!location) throw new Error('location not found');
    return location.range;
  }

  it('scrolls the containing element when the range is outside the viewport', () => {
    const range = wordRange();
    Range.prototype.getBoundingClientRect = () =>
      ({ top: 5000, bottom: 5020, width: 60, height: 20 }) as DOMRect;
    const spy = vi.fn();
    Element.prototype.scrollIntoView = spy;

    scrollToRange(range);

    expect(spy).toHaveBeenCalledWith({ block: 'nearest', behavior: 'smooth' });
  });

  it('keeps a range that is already visible from moving', () => {
    const range = wordRange();
    Range.prototype.getBoundingClientRect = () =>
      ({ top: 10, bottom: 30, width: 60, height: 20 }) as DOMRect;
    const spy = vi.fn();
    Element.prototype.scrollIntoView = spy;

    scrollToRange(range);

    expect(spy).not.toHaveBeenCalled();
  });
});
