## Why

The «Сообщить об ошибке» action of the unreadable-character card opens the
upstream new-issue form prefilled with the engine, the character and its
position, and its body ends with "Source text file is attached to this issue."
Nothing is attached and nothing is saved: the action never calls
`save_preview_source`, and a new-issue URL cannot upload a file. The reporter
files an issue without the source text, and the maintainer loses the exact
input that reproduces the normalization gap.

The text usually does fit in the form: reporting an unreadable symbol needs one
symbol's context, and GitHub accepts a new-issue URL up to roughly 6.5 KB, so a
short source text fits comfortably. Only a long pasted article overflows.

## What Changes

- «Сообщить об ошибке» inlines the previewed source text into the prefilled
  issue body as a fenced code block when the resulting URL stays within the
  safe length; nothing is written to disk in that case.
- A source that would overflow the URL is saved to `<app data>/bug-reports/`
  through the existing `save_preview_source`, the issue body names the file
  path and asks the reporter to attach it, and the dialog shows a notification
  with a «Показать файл» button that reveals the file in the platform file
  manager with the file selected, ready to drag into the issue form.
- The issue body no longer claims that a file is attached; each branch states
  what is actually there.

## Non-goals

- No upload through the GitHub API: the app holds no GitHub credentials, and
  programmatic attachment is out of scope.
- No change to «Скопировать промпт ошибки», the dumped report file it produces,
  or the clipboard prompt.
- No change to the readability probe, the error card itself, or the synthesis
  block.
- No truncation of an oversized source into the issue body.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `preview-dialog`: the unreadable-text report actions inline the source when it
  fits the issue URL and fall back to a saved file with an explicit attach
  instruction and a reveal action.

## Impact

- `src/lib/previewReport.ts`: the issue URL builder splits into an inline
  variant that returns `null` over the URL budget and a file variant, plus
  code-fence helpers; the body gains a `## Source text` section.
- `src/dialogs/PreviewDialog.tsx`: «Сообщить об ошибке» decides between the two
  variants and shows the attach notification with the reveal action.
- `src/i18n/ru.ts`, `src/i18n/en.ts`: three strings for the attach hint, the
  reveal button and the reveal failure.
- `src/lib/previewReport.test.ts`, `src/dialogs/PreviewDialog.test.tsx`: the
  inline branch, the file branch, the reveal action and the dump failure.
- `docs/user-guide.md`, `CHANGELOG.md`: the new behavior.
- The `save_preview_source` command, the IPC contract and the Rust backend are
  unchanged.
