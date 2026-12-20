import MarkdownIt from 'markdown-it';
import type { RuleInline } from 'markdown-it/lib/parser_inline.mjs';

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

type MathMarkdownOptions = ConstructorParameters<typeof MarkdownIt>[0];

export function createMathMarkdown(options: MathMarkdownOptions = {}): MarkdownIt {
  const md = new MarkdownIt({ html: false, breaks: true, linkify: true, ...options });
  md.inline.ruler.before('escape', 'math_inline', mathInlineRule);
  return md;
}

// Detection and rendering must recognize the same spans; the probe uses the
// same parser setup as the viewer, so code spans, fenced blocks and escapes
// stay literal for both.
const mathProbe = createMathMarkdown();

function isMathToken(type: string): boolean {
  return type === 'math_inline' || type === 'math_display';
}

export function hasLatexMath(text: string): boolean {
  if (!text.includes('\\') && !text.includes('$')) return false;
  return mathProbe.parse(text, {}).some(
    (token) =>
      isMathToken(token.type) ||
      token.children?.some((child) => isMathToken(child.type)) === true,
  );
}
