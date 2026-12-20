// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';

import { renderMarkdown } from './markdown';

describe('renderMarkdown data-orig-* offsets', () => {
  it('tracks codepoint offsets with astral characters before a word', () => {
    // '🌍' is one codepoint (two UTF-16 units): the run anchor carries the
    // codepoint range, matching the Rust char_map contract.
    expect(renderMarkdown('🌍 мир')).toContain(
      '<span data-orig-start="0" data-orig-end="5">🌍 мир</span>',
    );
  });

  it('keeps distinct codepoint positions for repeated fragments after an astral char', () => {
    // Codepoints: 🌍(0) space(1) мир(2-5) \n(5) \n(6) мир(7-10).
    const html = renderMarkdown('🌍 мир\n\nмир');
    expect(html).toContain('<span data-orig-start="0" data-orig-end="5">🌍 мир</span>');
    expect(html).toContain('<span data-orig-start="7" data-orig-end="10">мир</span>');
  });

  it('counts astral characters in the skipped region between tokens', () => {
    // Codepoints before "мир": ```(3) \n(1) 🌍(1) \n(1) ```(3) \n\n(2) = 11,
    // so "мир" starts at 11 (a UTF-16 count would give 12).
    const html = renderMarkdown('```\n🌍\n```\n\nмир');
    expect(html).toContain('<span data-orig-start="11" data-orig-end="14">мир</span>');
  });

  it('anchors inline code, which is narrated but used to be unhighlightable', () => {
    const html = renderMarkdown('Вызови `getUserData()` через');
    expect(html).toContain(
      '<code><span data-orig-start="8" data-orig-end="21">getUserData()</span></code>',
    );
  });

  it('anchors a fenced code block body', () => {
    const html = renderMarkdown('```\nconst x = 1;\n```');
    expect(html).toContain('data-orig-start="4" data-orig-end="17"');
  });

  it('locates text through a decoded entity and keeps the following words aligned', () => {
    // Source: Привет(0-5) space(6) &amp;(7-11) space(12) мир(13-15).
    // The rendered token decodes the entity, so per-word anchors carry source
    // ranges and "мир" keeps its real position instead of drifting by 4.
    const html = renderMarkdown('Привет &amp; мир');
    expect(html).toContain('<span data-orig-start="0" data-orig-end="6">Привет</span>');
    expect(html).toContain('<span data-orig-start="7" data-orig-end="12">&amp;</span>');
    expect(html).toContain('<span data-orig-start="13" data-orig-end="16">мир</span>');
  });

  it('locates text through backslash escapes and keeps positions aligned', () => {
    // Source: a(0) space(1) \(2) *(3) b(4) \(5) *(6) space(7) c(8).
    // markdown-it merges the escaped run into one text token, so the skeleton
    // map is what keeps the anchors on the real source positions.
    const html = renderMarkdown('a \\*b\\* c');
    expect(html).toContain('<span data-orig-start="3" data-orig-end="7">*b*</span>');
    expect(html).toContain('<span data-orig-start="8" data-orig-end="9">c</span>');
  });

  it('anchors inline code verbatim, including escapes', () => {
    // Code content keeps its backslashes, so it must be located in the raw
    // source: the decoded skeleton would miss it and drop the anchors.
    const html = renderMarkdown('см. `a\\*b` дальше');
    expect(html).toContain(
      '<code><span data-orig-start="5" data-orig-end="9">a\\*b</span></code>',
    );
  });

  it('anchors a fenced block that contains an entity and keeps later offsets aligned', () => {
    const html = renderMarkdown('```\na &amp; b\n```\n\nмир');
    expect(html).toContain('data-orig-start="4" data-orig-end="14"');
    expect(html).toContain('<span data-orig-start="19" data-orig-end="22">мир</span>');
  });
  it('does not anchor code inside a link destination', () => {
    // The destination is not rendered as text, so a raw substring search would
    // take "foo" there instead of the code span that follows it.
    expect(renderMarkdown('[x](foo)`foo`')).toContain(
      '<code><span data-orig-start="9" data-orig-end="12">foo</span></code>',
    );
  });

  it('does not anchor code inside a reference definition', () => {
    expect(renderMarkdown('[ref]: foo\n\n`foo`')).toContain(
      '<code><span data-orig-start="13" data-orig-end="16">foo</span></code>',
    );
  });

  it('locates a fence from its own line range, not from an earlier indented block', () => {
    const html = renderMarkdown('    x = 1\n\n```\nx = 1\n```');
    expect(html).toContain('data-orig-start="15" data-orig-end="21"');
  });

  it('skips a mermaid body when locating the next identical fence', () => {
    const html = renderMarkdown('```mermaid\ngraph TD\n```\n\n```\ngraph TD\n```');
    expect(html).toContain('data-orig-start="29" data-orig-end="38"');
  });
  it('skips a backticked link destination', () => {
    expect(renderMarkdown('[x](`foo`)`foo`')).toContain(
      '<code><span data-orig-start="11" data-orig-end="14">foo</span></code>',
    );
  });

  it('skips a backticked reference-definition URL', () => {
    expect(renderMarkdown('[r]: `foo`\n\n`foo`')).toContain(
      '<code><span data-orig-start="13" data-orig-end="16">foo</span></code>',
    );
  });

  it('anchors an unclosed fence that runs to the end of the source', () => {
    expect(renderMarkdown('```\ncode')).toContain('data-orig-start="4" data-orig-end="8"');
  });

  it('skips a reference definition nested in a blockquote', () => {
    expect(renderMarkdown('> [r]: `foo`\n\n`foo`')).toContain(
      '<code><span data-orig-start="15" data-orig-end="18">foo</span></code>',
    );
  });

  it('keeps a malformed link inside a fence from hiding a later code anchor', () => {
    expect(renderMarkdown('```\na](b\n```\n\n`code`')).toContain('data-orig-start="15"');
  });
});

describe('renderMarkdown without the CSS Custom Highlight API', () => {
  it('emits one anchor per word inside code', () => {
    const registry = (CSS as unknown as { highlights?: unknown }).highlights;
    const HighlightCtor = (globalThis as { Highlight?: unknown }).Highlight;
    delete (CSS as unknown as { highlights?: unknown }).highlights;
    delete (globalThis as { Highlight?: unknown }).Highlight;
    try {
      expect(renderMarkdown('код `getUserData()` конец')).toContain(
        '<code><span data-orig-start="5" data-orig-end="18">getUserData()</span></code>',
      );
      const fenced = renderMarkdown('```\nдва слова\n```');
      expect(fenced).toContain('data-orig-start="4" data-orig-end="7"');
      expect(fenced).toContain('data-orig-start="8" data-orig-end="13"');
      // The per-word offsets must stay UTF-16 based: an astral character before
      // the code used to shift them by one codepoint.
      expect(renderMarkdown('🌍 `code`')).toContain('data-orig-start="3" data-orig-end="7"');
      expect(renderMarkdown('🌍\n\n```\nab\n```')).toContain(
        'data-orig-start="7" data-orig-end="9"',
      );
    } finally {
      (CSS as unknown as { highlights?: unknown }).highlights = registry;
      (globalThis as { Highlight?: unknown }).Highlight = HighlightCtor;
    }
  });
});

describe('renderMarkdown table scrolling', () => {
  it('wraps tables in a keyboard-focusable scroll box', () => {
    const html = renderMarkdown('| a | b |\n| --- | --- |\n| 1 | 2 |');
    expect(html).toContain('<div data-scroll-x tabindex="0">');
    expect(html).toContain('<table>');
    expect(html).toContain('</table>\n</div>');
  });

  it('keeps headers, cells and both tables intact', () => {
    const html = renderMarkdown(
      '| Заголовок | Второй |\n| --- | --- |\n| ячейка | 1 |\n\n' +
        '| Ещё | Таблица |\n| --- | --- |\n| вторая | 2 |',
    );
    // Highlighting wraps runs in anchors, so compare the structure with the
    // data-orig spans stripped out.
    const plain = html.replace(/<span[^>]*>/g, '').replace(/<\/span>/g, '');
    expect(plain.match(/<div data-scroll-x tabindex="0">/g)).toHaveLength(2);
    expect(plain.match(/<table>/g)).toHaveLength(2);
    expect(plain).toContain('<th>Заголовок</th>');
    expect(plain).toContain('<th>Второй</th>');
    expect(plain).toContain('<td>ячейка</td>');
    expect(plain).toContain('<td>вторая</td>');
  });
});

describe('renderMarkdown LaTeX math', () => {
  function renderInto(source: string): HTMLElement {
    const host = document.createElement('div');
    host.innerHTML = renderMarkdown(source);
    return host;
  }

  it('renders inline LaTeX through KaTeX and anchors the formula source', () => {
    const host = renderInto(String.raw`До \(x^2\)после`);
    const math = host.querySelector('.math-inline');
    expect(math).not.toBeNull();
    expect(math?.querySelector('.katex')).not.toBeNull();
    expect(math?.querySelector('annotation')?.textContent).toBe('x^2');
    expect(math?.getAttribute('data-orig-start')).toBe('3');
    expect(math?.getAttribute('data-orig-end')).toBe('10');
    expect(math?.getAttribute('data-orig-atom')).toBe('true');
    expect(host.querySelector('[data-orig-start="10"]')?.textContent).toBe('после');
  });

  it('renders guarded dollar inline math', () => {
    const host = renderInto('Цена $5 и $10, формула $x^2$');
    expect(host.querySelectorAll('.katex')).toHaveLength(1);
    expect(host.querySelector('annotation')?.textContent).toBe('x^2');
    expect(host.textContent).toContain('$5 и $10');
  });

  it('renders display math from both delimiter forms', () => {
    const host = renderInto(
      String.raw`$$\frac{a}{b}$$` + '\n\n' + String.raw`\[x^2 + 1\]`,
    );
    const display = [...host.querySelectorAll('.math-display')];
    expect(display).toHaveLength(2);
    for (const element of display) {
      expect(element.querySelector('.katex-display')).not.toBeNull();
      expect(element.closest('pre')).toBeNull();
    }
  });

  it('keeps math inside code literal', () => {
    const host = renderInto('`\\(x^2\\)`\n\n```\n$$y$$\n```');
    expect(host.querySelector('.katex')).toBeNull();
    expect(host.textContent).toContain('\\(x^2\\)');
    expect(host.textContent).toContain('$$y$$');
  });

  it('leaves escaped and unmatched delimiters as text', () => {
    const host = renderInto(String.raw`\\(x\\) \\(x $x`);
    expect(host.querySelector('.katex')).toBeNull();
  });

  it('renders repeated formulas at distinct source ranges', () => {
    const host = renderInto(String.raw`\(x\) и \(x\)`);
    const wrappers = [...host.querySelectorAll('.math-inline')];
    expect(wrappers).toHaveLength(2);
    expect(
      wrappers.map((wrapper) => [
        wrapper.getAttribute('data-orig-start'),
        wrapper.getAttribute('data-orig-end'),
      ]),
    ).toEqual([
      ['0', '5'],
      ['8', '13'],
    ]);
  });

  it('falls back to literal TeX when KaTeX rejects a command', () => {
    const host = renderInto(String.raw`До \(\unknowncommand{x}\) после`);
    const fallback = host.querySelector('.math-fallback');
    expect(fallback).not.toBeNull();
    expect(fallback?.textContent).toBe(String.raw`\(\unknowncommand{x}\)`);
    expect(fallback?.getAttribute('data-orig-atom')).toBe('true');
    expect(host.textContent).toContain('после');
  });

  it('keeps markerless dollar spans literal like the TTS pipeline', () => {
    const host = renderInto(String.raw`Формула $a \cdot b$ и $a+b$`);
    expect(host.querySelector('.katex')).toBeNull();
    expect(host.textContent).toContain(String.raw`$a \cdot b$`);
    expect(host.textContent).toContain('$a+b$');
  });

  it('does not render math across a line break', () => {
    const host = renderInto('$$\n' + String.raw`a \cdot b` + '\n$$');
    expect(host.querySelector('.katex')).toBeNull();
    expect(host.textContent).toContain('$$');
    expect(host.textContent).toContain(String.raw`a \cdot b`);
  });
});
