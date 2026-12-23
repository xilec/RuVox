## 1. Paste validation

- [ ] 1.1 Add a readability-probe helper in `AppShell` over
  `commands.previewNormalize` returning the `unreadable` answer (or null), and
  wire it into the `Ctrl+V` direct paths (`direct-plain`, `direct-html` on the
  extracted text) so an unreadable character or a probe failure blocks the
  ingestion with one red notification and creates no entry.
- [ ] 1.2 Keep the empty-paste silence: no «Буфер обмена пуст» hint from the
  passive path.

## 2. Gated paste hotkey

- [ ] 2.1 Extract the Add button's clipboard flow into a shared
  `runAddFlow()` (probe both flavors, resolve the action with the real gate)
  and register `Ctrl+Shift+V` / `Cmd+Shift+V` (plus the Russian-layout
  `mod+Shift+Ю`) on it through `useHotkeys`.
- [ ] 2.2 Add the notification strings to `src/i18n/ru.ts` and `src/i18n/en.ts`
  (title + message naming the character, code point, line and column).

## 3. Tests

- [ ] 3.1 New `src/components/AppShell.paste.test.tsx`: fast paste ingests
  readable text without a dialog; an unreadable probe result blocks the entry
  and shows the red notification; a probe rejection surfaces the error;
  `Ctrl+Shift+V` opens the dialog with the gate on and ingests directly with
  the gate off.

## 4. Docs

- [ ] 4.1 Update `docs/user-guide.md`: the "Добавление текста" section and the
  hotkey table (`Ctrl+V` — fast validated paste, `Ctrl+Shift+V` — with the
  preview dialog).
- [ ] 4.2 Add a `CHANGELOG.md` `[Unreleased]` entry.

## 5. Validation

- [ ] 5.1 `pnpm typecheck`, `pnpm lint`, `pnpm test:unit` green.
- [ ] 5.2 OpenSpec validation for the change
  (`openspec validate validate-pasted-text --strict`).
- [ ] 5.3 Manual pass in the running app: paste the reported text by `Ctrl+V`
  (error notification, no entry) and by `Ctrl+Shift+V` (dialog with the
  unreadable-character card).
- [ ] 5.4 Reviewer pass over the branch diff and fold accepted findings.
- [ ] 5.5 Archive the change and sync the delta specs.