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
 * A decoded view of the markdown source used to locate rendered tokens.
 *
 * markdown-it hands the renderer decoded text (`&amp;` -> `&`) and unescaped
 * backslashes, so a plain `source.indexOf(content)` misses those tokens and the
 * word-highlight anchors were silently dropped for them. The skeleton is the
 * source with entities decoded and escapes removed; `map` translates a UTF-16
 * index of the skeleton into a codepoint offset of the original source,
 * including one trailing entry for the end offset.
 */
interface SourceSkeleton {
  text: string;
  map: number[];
  /** Search cursor: tokens render in source order, so a match cannot repeat. */
  cursor: number;
}

const ENTITY = /^&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z][a-zA-Z0-9]{1,31});/;
const ESCAPABLE = /[!-/:-@[-`{-~]/;

let activeSkeleton: SourceSkeleton | null = null;

function decodeEntity(entity: string): string {
  const host = document.createElement('textarea');
  host.innerHTML = entity;
  return host.value;
}

function buildSkeleton(source: string): SourceSkeleton {
  const parts: string[] = [];
  const map: number[] = [];
  let i = 0;
  let cp = 0;

  while (i < source.length) {
    const char = source[i];
    if (char === '&') {
      const match = ENTITY.exec(source.slice(i));
      if (match) {
        const decoded = decodeEntity(match[0]);
        if (decoded && decoded !== match[0]) {
          for (let k = 0; k < decoded.length; k += 1) map.push(cp);
          parts.push(decoded);
          cp += cpLen(match[0]);
          i += match[0].length;
          continue;
        }
      }
    }
    if (char === '\\' && i + 1 < source.length && ESCAPABLE.test(source[i + 1])) {
      const escaped = source[i + 1];
      parts.push(escaped);
      map.push(cp + 1); // the escaped character itself, not the backslash
      cp += 2;
      i += 2;
      continue;
    }
    const codePoint = source.codePointAt(i) as number;
    const symbol = String.fromCodePoint(codePoint);
    parts.push(symbol);
    for (let k = 0; k < symbol.length; k += 1) map.push(cp);
    cp += 1;
    i += symbol.length;
  }
  map.push(cp);
  return { text: parts.join(''), map, cursor: 0 };
}

interface LocatedRun {
  startCp: number;
  endCp: number;
  /** Skeleton index of the run's first UTF-16 unit. */
  contentStart: number;
}

function locateRun(skeleton: SourceSkeleton, content: string): LocatedRun | null {
  if (content.length === 0) return null;
  const index = skeleton.text.indexOf(content, skeleton.cursor);
  if (index < 0) return null;
  const contentEnd = index + content.length;
  const startCp = skeleton.map[index];
  const endCp = skeleton.map[contentEnd];
  skeleton.cursor = contentEnd;
  return { startCp, endCp, contentStart: index };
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
    const startCp = skeleton.map[located.contentStart + wordStart];
    const endCp = skeleton.map[located.contentStart + i];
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
  const skeleton = activeSkeleton;
  if (!skeleton) {
    return defaultTextRule
      ? defaultTextRule(tokens, idx, options, env, self)
      : escapeHtml(content);
  }
  const located = locateRun(skeleton, content);
  if (!located) {
    return defaultTextRule
      ? defaultTextRule(tokens, idx, options, env, self)
      : escapeHtml(content);
  }
  return renderAnchoredRun(skeleton, content, located);
};

// Inline code is narrated (as English words) but never produced anchors, so it
// could not be highlighted. The content sits between backticks in the source,
// which makes it length-consistent and safe to anchor.
md.renderer.rules.code_inline = (tokens, idx) => {
  const content = tokens[idx].content;
  const skeleton = activeSkeleton;
  if (skeleton) {
    const located = locateRun(skeleton, content);
    if (located) return `<code>${renderAnchoredRun(skeleton, content, located)}</code>`;
  }
  return `<code>${escapeHtml(content)}</code>`;
};

// Override fence renderer to emit plain <div class="mermaid"> for mermaid blocks.
// Default markdown-it wraps highlight() output in <pre><code> which breaks mermaid.run().
md.renderer.rules.fence = (tokens, idx) => {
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
  const skeleton = activeSkeleton;
  let body = highlighted;
  if (skeleton) {
    const located = locateRun(skeleton, token.content);
    const anchorable =
      located !== null &&
      located.endCp - located.startCp === cpLen(token.content);
    if (located && anchorable) {
      body = origAnchor(highlighted, located.startCp, located.endCp);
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

/**
 * Render markdown source to HTML with data-orig-start/data-orig-end anchors on
 * inline text (and, where the source slice is recoverable, inline code and code
 * blocks) so word highlighting can map a timestamp's codepoint range onto the
 * rendered DOM.
 *
 * Tokens are located through a decoded skeleton of the source and a cursor
 * shared across the render, so repeated identical fragments map to distinct,
 * non-overlapping source positions.
 */
export function renderMarkdown(source: string): string {
  activeSkeleton = buildSkeleton(source);
  try {
    return md.render(source);
  } finally {
    activeSkeleton = null;
  }
}
