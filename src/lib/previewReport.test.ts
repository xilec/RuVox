import { describe, expect, it } from 'vitest';
import {
  engineName,
  fileIssueUrl,
  formatBugPrompt,
  formatCodepoint,
  inlineIssueUrl,
  ISSUE_URL_MAX,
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

/** The decoded body of a prefilled new-issue URL. */
function issueBody(url: string): string {
  return new URL(url).searchParams.get('body') ?? '';
}

describe('previewReport', () => {
  it('formats the code point the Unicode way', () => {
    expect(formatCodepoint(124)).toBe('U+007C');
    expect(formatCodepoint(0x1f600)).toBe('U+1F600');
  });

  it('names every engine in English regardless of the interface locale', () => {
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

  it('inlines a short source text into the issue body', () => {
    const url = inlineIssueUrl(FACTS, 'фит|квалити');

    expect(url).toBeTruthy();
    expect(url!.length).toBeLessThanOrEqual(ISSUE_URL_MAX);
    const body = issueBody(url!);
    expect(body).toContain('## Source text');
    expect(body).toContain('```text\nфит|квалити\n```');
    expect(body).toContain('U+007C');
  });

  it('refuses to inline a source that would overrun the issue URL', () => {
    // 1000 Cyrillic characters encode to about 6 KB, which the URL-length
    // check rejects while the cheap length shortcut stays out of the way.
    expect(inlineIssueUrl(FACTS, 'я'.repeat(1000))).toBeNull();
    // The shortcut keeps a whole article from being encoded at all.
    expect(inlineIssueUrl(FACTS, 'я'.repeat(ISSUE_URL_MAX))).toBeNull();
  });

  it('inlines a source just below the URL budget', () => {
    const url = inlineIssueUrl(FACTS, 'я'.repeat(500));

    expect(url).toBeTruthy();
    expect(url!.length).toBeLessThanOrEqual(ISSUE_URL_MAX);
  });

  it('widens the fence around a source that contains backticks', () => {
    const source = 'код `x` и ```y```';
    const body = issueBody(inlineIssueUrl(FACTS, source)!);

    expect(body).toContain('````text\nкод `x` и ```y```\n````');
  });

  it('keeps a backtick in the snippet inside its code span', () => {
    const body = issueBody(
      inlineIssueUrl({ ...FACTS, source_snippet: 'фит`квалити' }, 'текст')!,
    );

    expect(body).toContain('``фит`квалити``');
  });

  it('names the saved file instead of claiming a missing attachment', () => {
    const body = issueBody(fileIssueUrl(FACTS, '/tmp/bug-reports/x.txt'));

    expect(body).toContain('/tmp/bug-reports/x.txt');
    expect(body).toContain('attach that file to this issue before submitting');
    expect(body).not.toContain('attached to this issue');
    expect(body).toContain('U+007C');
  });

  it('encodes the issue title and body', () => {
    const url = inlineIssueUrl(FACTS, 'фит|квалити')!;

    expect(url.startsWith('https://github.com/xilec/RuVox/issues/new?title=')).toBe(
      true,
    );
    expect(url).toContain('U%2B007C');
    expect(url).toContain('teratts');
    // Newlines in the body are percent-encoded, not raw.
    expect(url).toContain('%0A');
  });
});
