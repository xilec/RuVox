import MarkdownIt from 'markdown-it';
import hljs from 'highlight.js';
import { cpLen, escapeHtml, origAnchor } from './wordSpans';
import { hasHighlightApi } from './highlightSupport';

function escapeMermaidCode(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

const md = new MarkdownIt({
  html: false,
  breaks: true,
  linkify: true,
  highlight(str, lang) {
    if (lang && hljs.getLanguage(lang)) {
      try {
        return hljs.highlight(str, { language: lang, ignoreIllegals: true }).value;
      } catch {
        return '';
      }
    }
    return '';
  },
});

/**
 * A decoded view of the markdown source used to locate rendered inline text.
 *
 * markdown-it hands the renderer decoded text (`&amp;` -> `&`) and unescaped
 * backslashes, so a plain `source.indexOf(content)` misses those tokens and the
 * word-highlight anchors would be silently dropped for them. The skeleton is the
 * source with entities decoded and escapes removed; `map` translates a UTF-16
 * index of the skeleton into a UTF-16 index of the original source, including
 * one trailing entry for the end offset. `astral` records the source positions
 * of astral codepoints so a UTF-16 index can be converted to a codepoint offset.
 *
 * Code spans and fenced blocks are *not* searched in the skeleton: markdown
 * keeps their text verbatim, so those are located in the raw source from
 * `rawCursor`, and the skeleton cursor is skipped past the code region so a
 * later text token cannot match inside it.
 */
interface SourceSkeleton {
  text: string;
  map: number[];
  astral: number[];
  /** Skeleton index to continue searching inline text from. */
  cursor: number;
  /** Source index to continue searching code spans and fences from. */
  rawCursor: number;
}

const ENTITY = /&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z][a-zA-Z0-9]{1,31});/y;
const ESCAPABLE = /[!-/:-@[-`{-~]/;

function decodeEntity(entity: string): string {
  const host = document.createElement('textarea');
  host.innerHTML = entity;
  return host.value;
}

function buildSkeleton(source: string): SourceSkeleton {
  const parts: string[] = [];
  const map: number[] = [];
  const astral: number[] = [];

  function pushVerbatim(start: number, end: number): void {
    if (end <= start) return;
    parts.push(source.slice(start, end));
    for (let k = start; k < end; ) {
      const codePoint = source.codePointAt(k) as number;
      if (codePoint > 0xffff) {
        map.push(k, k);
        astral.push(k);
        k += 2;
      } else {
        map.push(k);
        k += 1;
      }
    }
  }

  let i = 0;
  let runStart = 0;
  while (i < source.length) {
    if (source[i] === '&') {
      ENTITY.lastIndex = i;
      const match = ENTITY.exec(source);
      if (match) {
        const decoded = decodeEntity(match[0]);
        if (decoded && decoded !== match[0]) {
          pushVerbatim(runStart, i);
          parts.push(decoded);
          for (let unit = 0; unit < decoded.length; unit += 1) map.push(i);
          i += match[0].length;
          runStart = i;
          continue;
        }
      }
    }
    if (source[i] === '\\' && i + 1 < source.length && ESCAPABLE.test(source[i + 1])) {
      pushVerbatim(runStart, i);
      parts.push(source[i + 1]);
      map.push(i + 1); // the escaped character itself, not the backslash
      i += 2;
      runStart = i;
      continue;
    }
    i += 1;
  }
  pushVerbatim(runStart, source.length);
  map.push(source.length);
  return { text: parts.join(''), map, astral, cursor: 0, rawCursor: 0 };
}

/** Codepoint offset of a source UTF-16 index. */
function cpOffset(skeleton: SourceSkeleton, utf16: number): number {
  let lo = 0;
  let hi = skeleton.astral.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (skeleton.astral[mid] < utf16) lo = mid + 1;
    else hi = mid;
  }
  return utf16 - lo;
}

interface LocatedRun {
  startCp: number;
  endCp: number;
  /** Skeleton index of the run's first UTF-16 unit. */
  contentStart: number;
}

/** Locate decoded inline text in the skeleton and advance both cursors. */
function locateText(skeleton: SourceSkeleton, content: string): LocatedRun | null {
  if (content.length === 0) return null;
  const index = skeleton.text.indexOf(content, skeleton.cursor);
  if (index < 0) return null;
  const contentEnd = index + content.length;
  skeleton.cursor = contentEnd;
  skeleton.rawCursor = skeleton.map[contentEnd];
  return {
    startCp: cpOffset(skeleton, skeleton.map[index]),
    endCp: cpOffset(skeleton, skeleton.map[contentEnd]),
    contentStart: index,
  };
}

/**
 * Locate verbatim code text in the raw source from the raw cursor. Markdown
 * keeps code content byte-for-byte, while the skeleton decodes entities and
 * removes escapes, so searching the skeleton would miss code like `a\*b` or
 * `&amp;`. Advancing the skeleton cursor past the region keeps later inline
 * text from matching inside the code block.
 */
function locateCode(
  source: string,
  skeleton: SourceSkeleton,
  content: string,
): { startCp: number; endCp: number } | null {
  if (content.length === 0) return null;
  const start = source.indexOf(content, skeleton.rawCursor);
  if (start < 0) return null;
  const end = start + content.length;
  skeleton.rawCursor = end;
  let lo = 0;
  let hi = skeleton.map.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (skeleton.map[mid] < end) lo = mid + 1;
    else hi = mid;
  }
  skeleton.cursor = lo;
  return {
    startCp: cpOffset(skeleton, start),
    endCp: cpOffset(skeleton, end),
  };
}

/**
 * Render a located run as anchors.
 *
 * A length-consistent run (rendered codepoints == source codepoints) becomes a
 * single run anchor and the word index derives its words. A run whose rendered
 * length differs (an entity expanded to one character) is split into per-word
 * anchors whose ranges come from the skeleton map, so the words around the
 * entity cannot shift. Without the CSS Custom Highlight API every word gets its
 * own anchor, because the class fallback paints an element per word.
 */
function renderAnchoredRun(
  skeleton: SourceSkeleton,
  content: string,
  located: LocatedRun,
): string {
  if (hasHighlightApi() && located.endCp - located.startCp === cpLen(content)) {
    return origAnchor(escapeHtml(content), located.startCp, located.endCp);
  }

  let out = '';
  let i = 0;
  while (i < content.length) {
    const spaceStart = i;
    while (i < content.length && /\s/.test(content[i])) i += 1;
    if (i > spaceStart) out += escapeHtml(content.slice(spaceStart, i));
    if (i >= content.length) break;

    const wordStart = i;
    while (i < content.length && !/\s/.test(content[i])) i += 1;
    const word = content.slice(wordStart, i);
    const startCp = cpOffset(skeleton, skeleton.map[located.contentStart + wordStart]);
    const endCp = cpOffset(skeleton, skeleton.map[located.contentStart + i]);
    out += origAnchor(escapeHtml(word), startCp, endCp);
  }
  return out;
}

const defaultTextRule = md.renderer.rules.text;

// Locate every inline text token in the decoded skeleton instead of searching
// the raw source: a token containing an entity or an escape used to miss the
// search and render without anchors, which made its words unhighlightable.
md.renderer.rules.text = (tokens, idx, options, env, self) => {
  const content = tokens[idx].content;
  const { skeleton } = env as SkeletonEnv;
  if (!skeleton) {
    return defaultTextRule
      ? defaultTextRule(tokens, idx, options, env, self)
      : escapeHtml(content);
  }
  const located = locateText(skeleton, content);
  if (!located) {
    return defaultTextRule
      ? defaultTextRule(tokens, idx, options, env, self)
      : escapeHtml(content);
  }
  return renderAnchoredRun(skeleton, content, located);
};

// Inline code is narrated (as English words) but never produced anchors, so it
// could not be highlighted. Its content is verbatim source text, so it is
// located in the raw source, not in the decoded skeleton.
md.renderer.rules.code_inline = (tokens, idx, _options, env) => {
  const content = tokens[idx].content;
  const { skeleton, source } = env as SkeletonEnv;
  if (skeleton) {
    const located = locateCode(source, skeleton, content);
    if (located) {
      return `<code>${origAnchor(escapeHtml(content), located.startCp, located.endCp)}</code>`;
    }
  }
  return `<code>${escapeHtml(content)}</code>`;
};

// Override fence renderer to emit plain <div class="mermaid"> for mermaid blocks.
// Default markdown-it wraps highlight() output in <pre><code> which breaks mermaid.run().
md.renderer.rules.fence = (tokens, idx, _options, env) => {
  const token = tokens[idx];
  const info = token.info.trim();
  if (info === 'mermaid') {
    return `<div class="mermaid">${escapeMermaidCode(token.content)}</div>\n`;
  }
  // The highlight callback returns '' for unknown / missing languages,
  // so a ?? fallback never fires (empty string is not nullish). Use a
  // truthiness check and escape the raw content explicitly when no
  // highlighter result is available.
  const highlightResult = md.options.highlight?.(token.content, info, '');
  const highlighted = highlightResult ? highlightResult : escapeHtml(token.content);
  const langClass = info ? ` class="language-${escapeHtml(info)}"` : '';
  const { skeleton, source } = env as SkeletonEnv;
  let body = highlighted;
  if (skeleton) {
    const located = locateCode(source, skeleton, token.content);
    if (located) {
      const anchorable =
        located.endCp - located.startCp === cpLen(token.content);
      if (anchorable) {
        body = origAnchor(highlighted, located.startCp, located.endCp);
      }
    }
  }
  return `<pre><code${langClass}>${body}</code></pre>\n`;
};

// Wrap tables in a horizontal scroll box: `overflow-x` on the <table> element
// itself does not create a scroll container (WebKitGTK lays the table out at
// its max-content width and lets it overflow the reading pane), so wide tables
// scroll inside their own box while narrow ones still fill the column.
// `tabindex="0"` makes the box reachable and scrollable from the keyboard
// (#364 review); the viewer adds the localized role and aria-label after the
// render, where the active translation is available.
md.renderer.rules.table_open = () => '<div data-scroll-x tabindex="0">\n<table>\n';
md.renderer.rules.table_close = () => '</table>\n</div>\n';

interface SkeletonEnv {
  skeleton: SourceSkeleton;
  source: string;
}

/**
 * Render markdown source to HTML with data-orig-start/data-orig-end anchors on
 * inline text, inline code and fenced code blocks, so word highlighting can map
 * a timestamp's codepoint range onto the rendered DOM.
 *
 * Tokens are located through a decoded skeleton of the source (text) or the raw
 * source (code) and a cursor shared across the render, so repeated identical
 * fragments map to distinct, non-overlapping source positions. The skeleton
 * travels in markdown-it's `env`, which keeps the renderer rules stateless and
 * the render re-entrant.
 */
export function renderMarkdown(source: string): string {
  const env: SkeletonEnv = { skeleton: buildSkeleton(source), source };
  return md.render(source, env);
}
