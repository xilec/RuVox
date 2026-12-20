import MarkdownIt from 'markdown-it';
import type Token from 'markdown-it/lib/token.mjs';
import hljs from 'highlight.js';
import katex from 'katex';
import type { RuleInline } from 'markdown-it/lib/parser_inline.mjs';
import type { RenderRule } from 'markdown-it/lib/renderer.mjs';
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

// The TTS pipeline recognizes single-dollar spans only when they carry one
// of these formula markers; the viewer must not hide a command the narration
// skips.
const DOLLAR_MATH_MARKERS = /[=^_{}]/;

function mathLineLimit(src: string, from: number, max: number): number {
  const newline = src.indexOf('\n', from);
  return newline >= 0 && newline < max ? newline : max;
}

function findMathBackslashClose(
  src: string,
  from: number,
  max: number,
  close: string,
): number {
  const limit = mathLineLimit(src, from, max);
  for (let i = from; i < limit - 1; i += 1) {
    if (src[i] !== '\\') continue;
    if (src[i + 1] === close) return i;
    i += 1;
  }
  return -1;
}

function findMathDisplayDollarClose(src: string, from: number, max: number): number {
  const limit = mathLineLimit(src, from, max);
  for (let i = from; i < limit - 1; i += 1) {
    if (src[i] === '\\') {
      i += 1;
      continue;
    }
    if (src[i] !== '$') continue;
    if (src[i + 1] === '$') return i;
    return -1;
  }
  return -1;
}

function findMathInlineDollarClose(src: string, from: number, max: number): number {
  const limit = mathLineLimit(src, from, max);
  for (let i = from; i < limit; i += 1) {
    if (src[i] === '\\') {
      i += 1;
      continue;
    }
    if (src[i] !== '$') continue;
    if (src[i + 1] === '$') return -1;
    if (i === from) return -1;
    if (/\s/.test(src[i - 1])) return -1;
    const after = src[i + 1];
    if (after !== undefined && after >= '0' && after <= '9') return -1;
    return i;
  }
  return -1;
}

const mathInlineRule: RuleInline = (state, silent) => {
  const { src, pos, posMax } = state;
  const start = pos;
  const first = src[start];
  let display: boolean;
  let content: string;
  let closeEnd: number;
  let markup: string;
  if (first === '\\') {
    const next = src[start + 1];
    if (next !== '(' && next !== '[') return false;
    display = next === '[';
    const close = next === '(' ? ')' : ']';
    const closeStart = findMathBackslashClose(src, start + 2, posMax, close);
    if (closeStart < 0) return false;
    content = src.slice(start + 2, closeStart);
    closeEnd = closeStart + 2;
    markup = src.slice(start, start + 2);
  } else if (first === '$') {
    display = src[start + 1] === '$';
    if (display) {
      const closeStart = findMathDisplayDollarClose(src, start + 2, posMax);
      if (closeStart < 0) return false;
      content = src.slice(start + 2, closeStart);
      closeEnd = closeStart + 2;
    } else {
      const next = src[start + 1];
      if (next === undefined || /\s/.test(next)) return false;
      const closeStart = findMathInlineDollarClose(src, start + 1, posMax);
      if (closeStart < 0) return false;
      content = src.slice(start + 1, closeStart);
      if (!DOLLAR_MATH_MARKERS.test(content)) return false;
      closeEnd = closeStart + 1;
    }
    markup = display ? '$$' : '$';
  } else {
    return false;
  }
  if (content.trim().length === 0) return false;
  if (!silent) {
    const token = state.push(display ? 'math_display' : 'math_inline', 'span', 0);
    token.content = content;
    token.markup = markup;
    token.meta = { raw: src.slice(start, closeEnd) };
  }
  state.pos = closeEnd;
  return true;
};

function locateMathSource(
  env: SkeletonEnv,
  raw: string,
): { startCp: number; endCp: number } | null {
  if (raw.length === 0) return null;
  const skipRanges = skipRangesFor(env);
  // A preceding text token can leave rawCursor on the escaped character
  // of a `\(`/`\[` opener, one unit past its backslash; step back so the
  // formula still starts at or after the cursor.
  let from = Math.max(0, env.skeleton.rawCursor - 1);
  while (from <= env.source.length) {
    const hit = env.source.indexOf(raw, from);
    if (hit < 0) return null;
    if (!inSkipRange(skipRanges, hit)) {
      const end = hit + raw.length;
      const startCp = cpOffset(env.skeleton, hit);
      const endCp = cpOffset(env.skeleton, end);
      skipRegion(env.skeleton, end);
      return { startCp, endCp };
    }
    from = hit + 1;
  }
  return null;
}

const renderMath: RenderRule = (tokens, idx, _options, env) => {
  const token = tokens[idx];
  const meta = token.meta as { raw?: unknown } | null | undefined;
  const raw = typeof meta?.raw === 'string' ? meta.raw : token.content;
  const display = token.type === 'math_display';
  const skeletonEnv = env as SkeletonEnv | undefined;
  const located = skeletonEnv?.skeleton
    ? locateMathSource(skeletonEnv, raw)
    : null;
  let body: string;
  let fallback = false;
  try {
    body = katex.renderToString(token.content, {
      displayMode: display,
      throwOnError: true,
      trust: false,
      strict: 'ignore',
    });
  } catch (error) {
    fallback = true;
    console.warn('katex render error:', error);
    body = escapeHtml(raw);
  }
  const classes = display ? 'math-display' : 'math-inline';
  const className = fallback ? `${classes} math-fallback` : classes;
  const anchor = located
    ? ` data-orig-start="${located.startCp}" data-orig-end="${located.endCp}" data-orig-atom="true"`
    : '';
  return `<span class="${className}"${anchor}>${body}</span>`;
};

md.inline.ruler.before('escape', 'math_inline', mathInlineRule);
md.renderer.rules.math_inline = renderMath;
md.renderer.rules.math_display = renderMath;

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
 * Inline text and code are located differently: text through the decoded
 * skeleton, code through the raw source (markdown keeps code verbatim) and,
 * for fences, from the block's line range so an identical string in a link
 * destination or an indented block cannot capture the anchor.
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

interface SkeletonEnv {
  skeleton: SourceSkeleton;
  source: string;
  lineStarts: number[];
  /** Link destinations and reference definitions, which never render as text. */
  skipRanges?: Array<[number, number]>;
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

/** UTF-16 index of every source line start. */
function buildLineStarts(source: string): number[] {
  const starts = [0];
  for (let i = 0; i < source.length; i += 1) {
    if (source[i] === '\n') starts.push(i + 1);
  }
  return starts;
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

/** First skeleton index whose source position is at or past `rawIndex`. */
function skeletonIndexAt(skeleton: SourceSkeleton, rawIndex: number): number {
  let lo = 0;
  let hi = skeleton.map.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (skeleton.map[mid] < rawIndex) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** Move both cursors past a source region that produced no anchors. */
function skipRegion(skeleton: SourceSkeleton, rawEnd: number): void {
  skeleton.rawCursor = Math.max(skeleton.rawCursor, rawEnd);
  skeleton.cursor = Math.max(skeleton.cursor, skeletonIndexAt(skeleton, rawEnd));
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
  skeleton.rawCursor = Math.max(skeleton.rawCursor, skeleton.map[contentEnd]);
  return {
    startCp: cpOffset(skeleton, skeleton.map[index]),
    endCp: cpOffset(skeleton, skeleton.map[contentEnd]),
    contentStart: index,
  };
}

/**
 * Source spans that never render as text: link destinations and reference
 * definition lines. A backtick run inside one of them can otherwise look like
 * an inline code span because nothing advances the raw cursor past it.
 */
function skipRangesFor(env: SkeletonEnv): Array<[number, number]> {
  if (env.skipRanges) return env.skipRanges;
  const { source, lineStarts } = env;
  const ranges: Array<[number, number]> = [];
  // A destination cannot span lines; keeping the pattern on one line stops a
  // malformed link inside a code fence from swallowing a later code span.
  const destination = /\]\((?:\\.|[^()\\\n]|\((?:\\.|[^()\\\n])*\))*\)/g;
  for (let match = destination.exec(source); match; match = destination.exec(source)) {
    ranges.push([match.index + 2, match.index + match[0].length - 1]);
  }
  // Reference definitions are not rendered and markdown-it keeps no source map
  // for them, so a definition-shaped line (optionally inside a blockquote or a
  // list item) is skipped whole.
  for (let line = 0; line < lineStarts.length; line += 1) {
    const start = lineStarts[line];
    const end = lineStarts[line + 1] ?? source.length;
    if (/^[ \t>]*(?:[-*+][ \t]+)?\[[^\]\n]+\]:/.test(source.slice(start, end))) {
      ranges.push([start, end]);
    }
  }
  env.skipRanges = ranges;
  return ranges;
}

function inSkipRange(ranges: Array<[number, number]>, index: number): boolean {
  return ranges.some(([start, end]) => index >= start && index < end);
}


/**
 * Locate an inline code span by its backtick run: the candidate must be
 * delimited by the token's own markup, which rejects an identical string in a
 * link destination or a reference definition. markdown-it strips one leading
 * and one trailing space from code content, so that padded form is accepted
 * too.
 */
function locateInlineCode(
  source: string,
  skeleton: SourceSkeleton,
  content: string,
  markup: string,
  skipRanges: Array<[number, number]>,
): { startCp: number; endCp: number; startUtf16: number } | null {
  if (content.length === 0) return null;
  const markupLength = markup.length;
  let from = skeleton.rawCursor;
  while (from <= source.length) {
    const open = source.indexOf(markup, from);
    if (open < 0) return null;
    const body = open + markupLength;
    let hit = -1;
    if (source.startsWith(content, body) && source.startsWith(markup, body + content.length)) {
      hit = body;
    } else if (
      source[body] === ' ' &&
      source.startsWith(content, body + 1) &&
      source[body + 1 + content.length] === ' ' &&
      source.startsWith(markup, body + 2 + content.length)
    ) {
      hit = body + 1;
    }
    if (hit >= 0 && !inSkipRange(skipRanges, hit)) {
      const end = hit + content.length;
      skipRegion(skeleton, end + markupLength);
      return {
        startCp: cpOffset(skeleton, hit),
        endCp: cpOffset(skeleton, end),
        startUtf16: hit,
      };
    }
    from = open + 1;
  }
  return null;
}

/**
 * Locate a fenced block body from the block's line range: the body starts on
 * the line after the opening fence and ends where the closing fence line
 * starts, so an identical string elsewhere (an indented block, a mermaid body,
 * a link destination) cannot capture the anchor.
 */
function locateFenceBody(
  source: string,
  skeleton: SourceSkeleton,
  token: Token,
  lineStarts: number[],
  content: string,
): { startCp: number; endCp: number; startUtf16: number } | null {
  const lineRange = token.map;
  if (!lineRange) return null;
  const bodyStart = lineStarts[lineRange[0] + 1];
  // A closed fence ends at its closing line; an unclosed one runs to EOF, and
  // markdown-it then reports the line count as the end line.
  const bodyEnd = lineStarts[lineRange[1]] ?? source.length;
  if (bodyStart === undefined || bodyStart > bodyEnd) return null;
  let hit = -1;
  if (source.startsWith(content, bodyStart) && bodyStart + content.length <= bodyEnd) {
    hit = bodyStart;
  } else {
    const found = source.indexOf(content, bodyStart);
    if (found >= 0 && found + content.length <= bodyEnd) hit = found;
  }
  if (hit < 0) return null;
  const end = hit + content.length;
  skipRegion(skeleton, bodyEnd);
  return {
    startCp: cpOffset(skeleton, hit),
    endCp: cpOffset(skeleton, end),
    startUtf16: hit,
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

/**
 * Per-word anchors over verbatim code text, for the class fallback (the
 * painter needs one element per word). Source codepoints map one to one, so
 * each word's range comes straight from its offset in the code text.
 */
function renderCodeWords(
  content: string,
  startUtf16: number,
  skeleton: SourceSkeleton,
): string {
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
    const startCp = cpOffset(skeleton, startUtf16 + wordStart);
    const endCp = cpOffset(skeleton, startUtf16 + i);
    out += origAnchor(escapeHtml(word), startCp, endCp);
  }
  return out;
}

const defaultTextRule = md.renderer.rules.text;
const defaultCodeBlockRule = md.renderer.rules.code_block;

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
// located through the backticks in the raw source, not in the decoded skeleton.
md.renderer.rules.code_inline = (tokens, idx, _options, env) => {
  const token = tokens[idx];
  const content = token.content;
  const { skeleton, source } = env as SkeletonEnv;
  if (skeleton) {
    const located = locateInlineCode(
      source,
      skeleton,
      content,
      token.markup,
      skipRangesFor(env as SkeletonEnv),
    );
    if (located) {
      if (hasHighlightApi()) {
        return `<code>${origAnchor(escapeHtml(content), located.startCp, located.endCp)}</code>`;
      }
      return `<code>${renderCodeWords(content, located.startUtf16, skeleton)}</code>`;
    }
    }
  return `<code>${escapeHtml(content)}</code>`;
};

// Indented code blocks are rendered verbatim without anchors (markdown strips
// the four-space indent, so the body has no exact source slice); the rule
// exists to move the cursors past the block so a later token cannot match
// inside it.
md.renderer.rules.code_block = (tokens, idx, options, env, self) => {
  const token = tokens[idx];
  const { skeleton, source, lineStarts } = env as SkeletonEnv;
  if (skeleton && token.map) {
    const rawEnd = lineStarts[token.map[1]] ?? source.length;
    skipRegion(skeleton, rawEnd);
  }
  return defaultCodeBlockRule
    ? defaultCodeBlockRule(tokens, idx, options, env, self)
    : `<pre><code>${escapeHtml(token.content)}</code></pre>\n`;
};

// Override fence renderer to emit plain <div class="mermaid"> for mermaid blocks.
// Default markdown-it wraps highlight() output in <pre><code> which breaks mermaid.run().
md.renderer.rules.fence = (tokens, idx, _options, env) => {
  const token = tokens[idx];
  const info = token.info.trim();
  const { skeleton, source, lineStarts } = env as SkeletonEnv;

  const body = skeleton
    ? locateFenceBody(source, skeleton, token, lineStarts, token.content)
    : null;

  if (info === 'mermaid') {
    // The diagram replaces the code text, so the body carries no anchors; the
    // locator still advanced both cursors past it.
    return `<div class="mermaid">${escapeMermaidCode(token.content)}</div>\n`;
  }

  const highlightResult = md.options.highlight?.(token.content, info, '');
  const highlighted = highlightResult ? highlightResult : escapeHtml(token.content);
  const langClass = info ? ` class="language-${escapeHtml(info)}"` : '';
  if (!body || !skeleton) {
    return `<pre><code${langClass}>${highlighted}</code></pre>\n`;
  }
  if (hasHighlightApi()) {
    return `<pre><code${langClass}>${origAnchor(highlighted, body.startCp, body.endCp)}</code></pre>\n`;
  }
  // Fallback: one anchor per word. Splitting the highlighter's HTML is not
  // possible, so the class path renders the code unhighlighted — the spoken
  // word stays paintable, which is the point of the fallback.
  return `<pre><code${langClass}>${renderCodeWords(token.content, body.startUtf16, skeleton)}</code></pre>\n`;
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

/**
 * Render markdown source to HTML with data-orig-start/data-orig-end anchors on
 * inline text, inline code and fenced code blocks, so word highlighting can map
 * a timestamp's codepoint range onto the rendered DOM.
 *
 * Tokens are located through a decoded skeleton (inline text) or the raw source
 * (code) and cursors shared across the render, so repeated identical fragments
 * map to distinct, non-overlapping source positions. The skeleton travels in
 * markdown-it's `env`, which keeps the renderer rules stateless and the render
 * re-entrant.
 */
export function renderMarkdown(source: string): string {
  const env: SkeletonEnv = {
    skeleton: buildSkeleton(source),
    source,
    lineStarts: buildLineStarts(source),
  };
  return md.render(source, env);
}
