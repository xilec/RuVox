/**
 * Split a text fragment into anchors carrying data-orig-start/data-orig-end
 * codepoint offsets, so word highlighting can map a timestamp's
 * `original_pos` onto the rendered DOM.
 *
 * Two layouts exist and both are understood by the word index:
 *
 * - a *run anchor* wraps a text run whose codepoint length equals its offset
 *   span (a plain-mode line, a markdown text token); the index derives the
 *   words inside it by scanning the text, which keeps the node count low;
 * - a *word anchor* wraps exactly one word whose offsets cannot be derived
 *   from the text length (whitespace-collapsed HTML words, entity-expanded
 *   markdown tokens, and every word in the class fallback, where the painter
 *   needs an element per word).
 *
 * `startOffset` is the position of `text[0]` within the original source
 * document (so the caller can still use a cursor when identical fragments
 * appear more than once).
 *
 * All offsets — `startOffset` and the emitted data-orig-* values — are in
 * Unicode codepoints, matching the Rust pipeline's char_map contract
 * (position-mapping spec). JS string indices are UTF-16 code units, so we
 * track a codepoint cursor alongside the UTF-16 index; astral characters
 * (emoji, …) count as 1, not 2.
 */
export function wrapWordsWithOrigPos(text: string, startOffset: number): string {
  let out = '';
  let i = 0;
  let cp = 0; // codepoint cursor mirroring the UTF-16 index i
  const len = text.length;

  while (i < len) {
    // Run through whitespace as-is (still escaped) — highlighting skips it.
    const wsStart = i;
    while (i < len && /\s/.test(text[i])) i += 1;
    if (i > wsStart) {
      const ws = text.slice(wsStart, i);
      out += escapeHtml(ws);
      cp += cpLen(ws);
    }
    if (i >= len) break;

    const wordStart = i;
    while (i < len && !/\s/.test(text[i])) i += 1;
    const word = text.slice(wordStart, i);
    // Whitespace boundaries are always BMP, so surrogate pairs are never split.
    const origStart = startOffset + cp;
    cp += cpLen(word);
    const origEnd = startOffset + cp;
    out += origAnchor(escapeHtml(word), origStart, origEnd);
  }

  return out;
}

/** Codepoint length (astral characters count as one, not two). */
export function cpLen(text: string): number {
  return Array.from(text).length;
}

/** Wrap already-escaped HTML in a `data-orig-*` anchor. */
export function origAnchor(html: string, start: number, end: number): string {
  return `<span data-orig-start="${start}" data-orig-end="${end}">${html}</span>`;
}

export function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}
