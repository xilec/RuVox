// Bug-report text built from an unreadable-character result. Kept out of the
// dialog so the exact wording is unit-testable and the prompt and the
// prefilled issue always carry the same facts.

import type { UnreadableCharacter } from './tauri';

const ISSUE_URL = 'https://github.com/xilec/RuVox/issues/new';

/** `U+007C` — four hex digits, upper case, the form Unicode uses. */
export function formatCodepoint(codepoint: number): string {
  return `U+${codepoint.toString(16).toUpperCase().padStart(4, '0')}`;
}

/**
 * The clipboard prompt: plain English, one fact per line, and the path of the
 * dumped source file the reporter attaches by hand.
 */
export function formatBugPrompt(
  facts: UnreadableCharacter,
  engineLabel: string,
  sourcePath: string,
): string {
  return [
    'RuVox normalization report',
    '',
    `Engine: ${engineLabel} (${facts.engine})`,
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

/** The prefilled new-issue form; the file is attached by hand. */
export function issueUrl(facts: UnreadableCharacter, engineLabel: string): string {
  const title =
    `Normalization: "${facts.character}" (${formatCodepoint(facts.codepoint)}) ` +
    `is not readable by ${engineLabel}`;
  const body = [
    '## What happened',
    '',
    'The preview dialog reported a character the engine cannot read.',
    '',
    `- Engine: ${engineLabel} (\`${facts.engine}\`)`,
    `- Character: \`${facts.character}\` (${formatCodepoint(facts.codepoint)})`,
    `- Source position: line ${facts.source_line}, column ${facts.source_column}`,
    `- Source line: \`${facts.source_snippet}\``,
    '',
    '## Reproduction',
    '',
    '1. Open the add-text preview with this source text.',
    '2. The normalized pane shows the unreadable-character card.',
    '',
    'Source text file is attached to this issue.',
  ].join('\n');
  return `${ISSUE_URL}?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`;
}
