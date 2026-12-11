## 1. Specs

- [x] 1.1 Add the `preview-dialog` MODIFIED deltas ("Side-by-side panes with
  live normalization", "Footer controls", "preview_normalize backend command")
  and the ADDED "Unreadable-text report actions".
- [x] 1.2 Add the `tts-engine` ADDED "Text readability probe".
- [x] 1.3 Add the `ipc-commands` MODIFIED "Normalization Preview Command" and
  the ADDED "Report Source Dump Command".
- [x] 1.4 `pnpm dlx @fission-ai/openspec@1.6.0 validate engine-alphabet-validation --strict`.

## 2. Engine probes

- [x] 2.1 `tts-contract`: add `TextReadability { Readable, Unreadable {
  character, char_index }, Unknown }` next to `Charset` and re-export it.
- [x] 2.2 `tts-engine`: `StreamingEngine::text_readability(&str)` with the
  `Unknown` default, so Piper and the conformance suite compile unchanged.
- [x] 2.3 `silero-native`: the probe walks the frontend's own `symbols_tail`
  (case-folded, NFKD, whitespace skipped) and returns the first dropped char;
  unit test with a readable and an unreadable sample.
- [x] 2.4 `teratts`: the probe consults `Indexer::supports` over the
  frontend-normalized text; unit test.
- [x] 2.5 `gigaedge`: the probe consults the parsed `Alphabet`; unit test.

## 3. App wiring

- [x] 3.1 `src-tauri/src/tts/engine.rs`: add the trait method with the
  `Unknown` default, override it in every adapter (loaded engine delegates,
  otherwise `Unknown`), delegate in `EngineSwitcher`; tests for the delegation.
- [x] 3.2 `src-tauri/src/commands/mod.rs`: `preview_normalization` keeps the
  `CharMapping`, asks the engine, maps the normalized character index to the
  source line/column/snippet, and returns `PreviewNormalizeResult { normalized,
  unreadable }`; unit tests for the mapping and for the `Unknown` path.
- [x] 3.3 Add the `save_preview_source` command writing
  `<app data>/bug-reports/<timestamp>.txt` and returning the path; test the
  content, the timestamped name and the absence of side effects.

## 4. Frontend

- [x] 4.1 `src/lib/tauri.ts`: `UnreadableCharacter` and the extended
  `PreviewNormalizeResult`, plus `savePreviewSource`.
- [x] 4.2 `PreviewDialog.tsx`: the error card in the right pane (character, code
  point, line/column, snippet) and `disabled` on "Синтезировать" while the
  result is unreadable.
- [x] 4.3 The two card actions: «Скопировать промпт ошибки» (dump + clipboard +
  notification) and «Сообщить об ошибке» (prefilled new-issue URL); Russian UI
  labels, English prompt, i18n entries in `ru.ts`/`en.ts`.
- [x] 4.4 Vitest coverage: unreadable result renders the card and disables the
  button; the copy action calls `savePreviewSource` and `writeText`; the issue
  action opens the encoded URL.

## 5. Docs

- [x] 5.1 `CHANGELOG.md`: a one-line `[Unreleased]` note under Added.
- [x] 5.2 `docs/user-guide.md`: the new dialog state and the two actions.
- [x] 5.3 A profile field for the single quote: GigaEdge receives `"` where the
  text had `'`, so an ordinary quoted word is not reported unreadable; the
  pipeline test pins both routes (`tts-normalize`), the profile test pins
  GigaEdge's choice, and `CHANGELOG.md` notes the behavior.

## 6. Gates

- [x] 6.1 `cargo test` for `tts-contract`, `tts-engine`, `silero-native`,
  `teratts`, `gigaedge`, `src-tauri`; `cargo fmt` and `clippy -D warnings` for
  the touched crates.
- [x] 6.2 `pnpm typecheck` and `pnpm test:unit`.
- [x] 6.3 Preview pass: the agent browser (Vite frontend with a stubbed Tauri
  IPC) confirmed the card, the disabled «Синтезировать», the prompt copy with its
  toast, the issue URL call, the in-flight guard on a second click, and the
  regeneration dialog with an enabled «Перегенерировать». The real engine path
  was checked on the installed bundles: TeraTTS and GigaEdge answered `Readable`
  for normalized Russian text and `Unreadable` for `|` and emoji; GigaEdge's
  single-quote false positive is closed by the profile rule.

## 7. Archive

- [x] 7.1 `openspec archive engine-alphabet-validation --yes`, validate the
  specs, commit the archive with the implementation.
