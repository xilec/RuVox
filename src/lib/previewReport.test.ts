import { describe, expect, it } from 'vitest';
import {
  engineName,
  formatBugPrompt,
  formatCodepoint,
  issueUrl,
} from './previewReport';
import type { UnreadableCharacter } from './tauri';

const FACTS: UnreadableCharacter = {
  character: '|',
  codepoint: 124,
  char_index: 12,
  source_line: 3,
  source_column: 5,
  source_snippet: 'фит|квалити',
  engine: 'teratts',
};

describe('previewReport', () => {
  it('formats the code point the Unicode way', () => {
    expect(formatCodepoint(124)).toBe('U+007C');
    expect(formatCodepoint(0x1f600)).toBe('U+1F600');
  });

  it('names every engine in English regardless of the interface locale', () => {
    expect(engineName('piper')).toBe('Piper');
    expect(engineName('silero')).toBe('Silero (Python)');
    expect(engineName('silero_native')).toBe('Silero (native)');
    expect(engineName('teratts')).toBe('TeraTTSv2');
    expect(engineName('gigaedge')).toBe('GigaEdge');
  });

  it('builds a plain prompt with every fact and the dumped path', () => {
    const prompt = formatBugPrompt(FACTS, '/tmp/bug-reports/x.txt');

    expect(prompt).toContain('Engine: TeraTTSv2 (teratts)');
    expect(prompt).toContain('Character: "|" (U+007C)');
    expect(prompt).toContain('Source position: line 3, column 5');
    expect(prompt).toContain('Source line: фит|квалити');
    expect(prompt).toContain('/tmp/bug-reports/x.txt');
    expect(prompt).toContain('attach the file');
  });

  it('encodes the issue title and body', () => {
    const url = issueUrl(FACTS);

    expect(url.startsWith('https://github.com/xilec/RuVox/issues/new?title=')).toBe(
      true,
    );
    expect(url).toContain('U%2B007C');
    expect(url).toContain('teratts');
    // Newlines in the body are percent-encoded, not raw.
    expect(url).toContain('%0A');
  });
});
