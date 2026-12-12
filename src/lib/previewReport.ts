// Bug-report text built from an unreadable-character result. Kept out of the
// dialog so the exact wording is unit-testable and the prompt and the
// prefilled issue always carry the same facts.

import type { EngineKind, UnreadableCharacter } from './tauri';

const ISSUE_URL = 'https://github.com/xilec/RuVox/issues/new';

/**
 * Longest issue URL the dialog accepts before it falls back to a report file.
 *
 * GitHub rejects a new-issue request line of about 7 KB (a 414 at 9 KB, a 500
 * just below it, a 302 at 6.5 KB), and percent-encoding turns a Cyrillic
 * character into six bytes, so the budget is measured on the encoded URL.
 */
export const ISSUE_URL_MAX = 6000;

/** `U+007C` — four hex digits, upper case, the form Unicode uses. */
export function formatCodepoint(codepoint: number): string {
  return `U+${codepoint.toString(16).toUpperCase().padStart(4, '0')}`;
}

/**
 * The engine's name for an English report. Deliberately not the UI label:
 * the prompt and the issue are English even when the interface is Russian.
 */
export function engineName(engine: EngineKind): string {
  switch (engine) {
    case 'silero':
      return 'Silero (Python)';
    case 'silero_native':
      return 'Silero (native)';
    case 'teratts':
      return 'TeraTTSv2';
    case 'gigaedge':
      return 'GigaEdge';
  }
}

/** Length of the longest backtick run in `text`, 0 when it has none. */
function backtickRun(text: string): number {
  return (text.match(/`+/g) ?? []).reduce(
    (longest, run) => Math.max(longest, run.length),
    0,
  );
}

/**
 * A code span whose delimiter cannot collide with backticks in `text`, so a
 * snippet or a path pasted into the Markdown body keeps its fences.
 */
function inlineCode(text: string): string {
  const fence = '`'.repeat(backtickRun(text) + 1);
  // CommonMark strips one leading and one trailing space inside a code span,
  // so a value that starts or ends with a backtick or a space is padded and
  // still reads back unchanged.
  const pad = /^[`\s]|[`\s]$/.test(text) ? ' ' : '';
  return `${fence}${pad}${text}${pad}${fence}`;
}

/** A fenced block whose fence is longer than any backtick run in `text`. */
function fencedCode(text: string): string {
  const fence = '`'.repeat(Math.max(3, backtickRun(text) + 1));
  return `${fence}text\n${text}\n${fence}`;
}

/**
 * The clipboard prompt: plain English, one fact per line, and the path of the
 * dumped source file the reporter attaches by hand.
 */
export function formatBugPrompt(
  facts: UnreadableCharacter,
  sourcePath: string,
): string {
  return [
    'RuVox normalization report',
    '',
    `Engine: ${engineName(facts.engine)} (${facts.engine})`,
    `Character: "${facts.character}" (${formatCodepoint(facts.codepoint)}), ` +
      `char index ${facts.char_index} in the normalized text`,
    `Source position: line ${facts.source_line}, column ${facts.source_column}`,
    `Source line: ${facts.source_snippet}`,
    '',
    `Source text file: ${sourcePath}`,
    '',
    'Please attach the file above to this report.',
  ].join('\n');
}

/** The prefilled new-issue form; `sourceSection` closes the body. */
function buildIssueUrl(facts: UnreadableCharacter, sourceSection: string): string {
  const label = engineName(facts.engine);
  const title =
    `Normalization: "${facts.character}" (${formatCodepoint(facts.codepoint)}) ` +
    `is not readable by ${label}`;
  const body = [
    '## What happened',
    '',
    'The preview dialog reported a character the engine cannot read.',
    '',
    `- Engine: ${label} (\`${facts.engine}\`)`,
    `- Character: ${inlineCode(facts.character)} (${formatCodepoint(facts.codepoint)})`,
    `- Source position: line ${facts.source_line}, column ${facts.source_column}`,
    `- Source line: ${inlineCode(facts.source_snippet)}`,
    '',
    '## Reproduction',
    '',
    '1. Open the add-text preview with this source text.',
    '2. The normalized pane shows the unreadable-character card.',
    '',
    '## Source text',
    '',
    sourceSection,
  ].join('\n');
  return `${ISSUE_URL}?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`;
}

/**
 * The prefilled form with the source text inlined, or `null` when the encoded
 * URL would overrun GitHub's request line — the caller then saves the source
 * to a report file and names that file in the body instead.
 */
export function inlineIssueUrl(
  facts: UnreadableCharacter,
  sourceText: string,
): string | null {
  // Every code unit encodes to at least one byte, so a text at least as long
  // as the budget can never fit: skip building a multi-megabyte URL for an
  // article the dialog was opened on.
  if (sourceText.length >= ISSUE_URL_MAX) return null;
  const url = buildIssueUrl(facts, fencedCode(sourceText));
  return url.length <= ISSUE_URL_MAX ? url : null;
}

/**
 * The prefilled form for a source too long to inline: the body names the saved
 * report file and asks the reporter to attach it.
 */
export function fileIssueUrl(facts: UnreadableCharacter, sourcePath: string): string {
  const section =
    'The source text is too long to inline into an issue URL. ' +
    `The app saved it to ${inlineCode(sourcePath)}; ` +
    'attach that file to this issue before submitting.';
  return buildIssueUrl(facts, section);
}
