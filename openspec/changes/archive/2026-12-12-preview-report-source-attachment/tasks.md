# Tasks: Source text in the prefilled bug report

## Implementation

- [x] `src/lib/previewReport.ts` — add `ISSUE_URL_MAX = 6000`; split the issue builder into `inlineIssueUrl(facts, sourceText): string | null` (null over the budget) and `fileIssueUrl(facts, path)`; add a `## Source text` section with a fenced block whose fence is longer than any backtick run in the text; add an inline-code helper for the snippet and the path; drop the "source text file is attached" claim.

- [x] `src/dialogs/PreviewDialog.tsx` — «Сообщить об ошибке» tries `inlineIssueUrl` first and, over budget, saves the source, opens `fileIssueUrl` and shows a persistent notification with the path and a «Показать файл» button calling `revealItemInDir`; a failed reveal is reported and leaves the path visible; a failed dump keeps the existing report error.

- [x] `src/i18n/ru.ts`, `src/i18n/en.ts` — strings for the attach hint, the reveal button and the reveal failure.

## Tests

- [x] `src/lib/previewReport.test.ts` — short source lands in the body verbatim inside a fence; over-budget source yields `null`; a backtick run in the source widens the fence; the file variant names the path and asks for an attachment instead of claiming one; the snippet and path survive a backtick inside them.

- [x] `src/dialogs/PreviewDialog.test.tsx` — the issue action does not dump a file for a short source and opens an inlined URL; for a long source it dumps the file, opens a URL naming the path and shows the notification with the button; clicking the button calls `revealItemInDir` and hides the notification; a failed dump reports the error without opening the form; the clipboard and prompt paths stay green.

## Validation

- [x] `pnpm test:unit` (preview dialog and report suites) green.
- [x] `pnpm typecheck` and `pnpm exec eslint src/lib/previewReport.ts src/dialogs/PreviewDialog.tsx src/dialogs/PreviewDialog.test.tsx src/lib/previewReport.test.ts src/i18n/ru.ts src/i18n/en.ts` green.
- [x] `pnpm dlx @fission-ai/openspec@1.6.0 validate preview-report-source-attachment --strict` green.
- [x] `docs/user-guide.md` and `CHANGELOG.md` describe the inline branch and the attach hint.
