import { cpLen, escapeHtml, origAnchor, wrapWordsWithOrigPos } from './wordSpans';
import { hasHighlightApi } from './highlightSupport';

/**
 * Render plain text as verbatim HTML for the viewer's "plain" mode.
 *
 * Markdown-like markup (`#`, `**`, backticks, …) is NOT interpreted — every
 * character is HTML-escaped and shown as-is. Lines are joined with <br>. With
 * the CSS Custom Highlight API a line is one run anchor (the index derives the
 * words from its text); without it every word gets its own anchor so the class
 * painter has an element to paint. Offsets track each line's position within
 * the original source text, in codepoints.
 */
export function plainToWordHtml(s: string): string {
  const lines = s.split('\n');
  const api = hasHighlightApi();
  const parts: string[] = [];
  let offset = 0;
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const end = offset + cpLen(line);
    if (line.length > 0) {
      parts.push(
        api
          ? origAnchor(escapeHtml(line), offset, end)
          : wrapWordsWithOrigPos(line, offset),
      );
    }
    offset = end + 1; // +1 for the consumed \n
    if (i < lines.length - 1) parts.push('<br>');
  }
  return parts.join('');
}
