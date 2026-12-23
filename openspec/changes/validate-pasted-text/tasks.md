## 1. Paste validation

- [x] 1.1 Add a readability-probe helper in `AppShell` over
  `commands.previewNormalize` returning the `unreadable` answer (or null), and
  wire it into the `Ctrl+V` direct paths (`direct-plain`, `direct-html` on the
  extracted text) so an unreadable character or a probe failure blocks the
  ingestion behind the paste-error modal and creates no entry.
- [x] 1.2 Keep the empty-paste silence: no «Буфер обмена пуст» hint from the
  passive path.

## 2. Gated paste hotkey

- [x] 2.1 Extract the Add button's clipboard flow into a shared
  `runAddFlow()` (probe both flavors, resolve the action with the real gate)
  and register `Ctrl+Shift+V` / `Cmd+Shift+V` on it through `useHotkeys`
  with `usePhysicalKeys`, so one binding covers every layout.
- [x] 2.2 Reuse the existing `preview.unreadable.title` /
  `preview.unreadable.character` catalog keys through the shared
  `UnreadableReportCard`; no new strings were needed.

## 3. Tests

- [x] 3.1 New `src/components/AppShell.paste.test.tsx`: fast paste ingests
  readable text without a dialog; an unreadable probe result blocks the entry
  and opens the paste-error modal; a probe rejection surfaces the error;
  `Ctrl+Shift+V` opens the dialog with the gate on and ingests directly with
  the gate off.

## 4. Docs

- [x] 4.1 Update `docs/user-guide.md`: the "Добавление текста" section and the
  hotkey table (`Ctrl+V` — fast validated paste, `Ctrl+Shift+V` — with the
  preview dialog).
- [x] 4.2 Add a `CHANGELOG.md` `[Unreleased]` entry.

## 5. Validation

- [x] 5.1 `pnpm typecheck`, `pnpm lint`, `pnpm test:unit` green.
- [x] 5.2 OpenSpec validation for the change
  (`openspec validate validate-pasted-text --strict`).
- [ ] 5.3 Manual pass in the running app: paste the reported text by `Ctrl+V`
- [ ] 5.3 Manual pass in the running app: paste the reported text by `Ctrl+V`
  (error modal with the card, no entry) and by `Ctrl+Shift+V` (dialog with the
  unreadable-character card).
- [ ] 5.4 Reviewer pass over the branch diff and fold accepted findings.
- [ ] 5.5 Archive the change and sync the delta specs.
