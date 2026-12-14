# User-guide coverage

Coverage of [`docs/user-guide.md`](../docs/user-guide.md) by the CDP + real-bridge
suite. One row is one user-facing use case at the level the guide documents it
(a bullet or a small group of tightly coupled bullets). A row counts as covered
only when a scenario asserts real UI state or real backend state through the
test bridge — a button click without a state assertion, or a synthetic backend
reply, does not count. Closely coupled flows that fail for the same harness
reason are recorded as one gap row, with the reason.

| # | Guide section / use case | Covered by | Status |
| --- | --- | --- | --- |
| 1 | 1 First launch — bundle prompt, progress, activation without restart | `first-run.mjs` | covered |
| 2 | 1 First launch — «Выбрать движок», refusal, «Модели и голоса» | `first-run.mjs`, `models-dialog.mjs` | covered |
| 3 | 1 First launch — model inventory, metrics, versions, update/delete | `models-dialog.mjs` | covered |
| 4 | 2 Adding text — «Добавить» from clipboard | `use-cases.mjs` / `clipboard-add` | covered |
| 5 | 2 Adding text — `Ctrl+V` paste | `use-cases.mjs` / `paste-shortcut` | covered |
| 6 | 2 Adding text — drag-and-drop, `Файл…`, `Файл с кодировкой…`, encoding override | — | **gap**: native file picker / webview drag-drop payload cannot be driven over CDP without faking the event |
| 7 | 2 Adding text — «По ссылке…»: real backend fetch and live preview | `use-cases.mjs` / `url-import` | covered for fetch + preview; queue insertion from this preview is a gap (row 19) |
| 8 | 3 Preview — original vs normalized panes | `preview-scroll.mjs`, `use-cases.mjs` / `clipboard-add` | covered |
| 9 | 3 Preview — source format selection and text editing | `use-cases.mjs` / `format-and-edit` | covered |
| 10 | 3 Preview — quick-add a selected word to the dictionary | `use-cases.mjs` / `quick-add` | covered |
| 11 | 3 Preview — synchronized scrolling | `preview-scroll.mjs` | covered |
| 12 | 3 Preview — synthesize from the dialog | `use-cases.mjs` / `synthesize-entry` | covered; «Читать сейчас» falls under the audio gap (row 20) |
| 13 | 2/3 — disabling the preview dialog | `use-cases.mjs` / `save-and-reset` | covered |
| 14 | 4 Queue — card with title, status and duration | `use-cases.mjs` / `search-and-shortcuts` (seeded ready entry) | covered (title via the filtered card; status/duration come from the seeded fixture, not asserted) |
| 15 | 4 Queue — search by note/title, `Ctrl+F`, `Esc` | `use-cases.mjs` / `search-and-shortcuts` | covered |
| 16 | 4 Queue — context menu and generation parameters | `use-cases.mjs` / `context-menu` | covered |
| 17 | 5 Playback — editable title and note in the entry header | `use-cases.mjs` / `selection-and-metadata` | covered (title; note uses the same real command) |
| 18 | 5 — speed (persisted) and volume | `use-cases.mjs` / `speed-and-volume` | covered (speed via real config; volume via UI slider state only — it is not persisted) |
| 19 | 3/4/10 — background synthesis, notifications, unreadable-symbol card, error recovery and URL-entry confirmation | — | **gap**: the tiny fixture bundle is not a real model, so synthesis/error flows cannot complete without faking backend errors |
| 20 | 5/9/10 — play/pause, seek, word highlight, «Читать сейчас», «Нет звука» | — | **gap**: mpv in the headless Xvfb session never reports a playing state; asserting it would flake or require a fake success |
| 21 | 5 — reading width/scale and format controls | `use-cases.mjs` / `search-and-enter`, `save-and-reset` | covered (controls visible, settings save/reset asserted; width/scale values are not persisted by this scenario; per-word highlight is in row 20) |
| 22 | 6 Settings — search, `Enter`/`Esc`, save and reset | `use-cases.mjs` / `search-and-enter`, `save-and-reset` | covered |
| 23 | 6 Settings — «Движок и голос», unavailable engines, accent status | `settings-engine.mjs` | covered |
| 24 | 6 Settings — «Чтение текста» / preview gate | `use-cases.mjs` / `save-and-reset` | covered |
| 25 | 7 Dictionary — entries, forms, scopes, on-disk file | `use-cases.mjs` / `quick-add`, `dictionary-saved`, `preview-recomputed` | covered |
| 26 | 7 Dictionary — import/export TOML and «Прослушать» | — | **gap**: native file pickers and a real pronunciation preview need desktop dialogs and a working model |
| 27 | 8 Tray — icon menu, «Добавить», exit and close-to-tray | — | **gap**: the tray is a native Tauri menu; CDP only sees the webview |
| 28 | 9 Hotkeys — `Ctrl+F`, `Esc` (`Space`, `→` are in row 20) | `use-cases.mjs` / `search-and-shortcuts` | covered |

**Achieved: 23/28 use cases = 82 %**, and 8/10 guide sections have passing
scenarios (all ten are listed, with sections 8 and 10 recorded as gaps). The
five gap rows state a concrete reason instead of simulating success.

Last live run (all six groups green): `use-cases-clipboard` 4 steps,
`use-cases-dictionary` 3, `use-cases-queue` 3, `use-cases-playback` 1,
`use-cases-url-import` 1, `use-cases-settings` 2 — 14 steps in one app session,
against the ≤10-minute pre-release target from issue #454; the 14 scenario steps themselves took about 8 s in the last run, app startup excluded.

Run the suite with `node e2e/runner/use-cases.mjs` from the Nix dev shell. It
starts Vite on 1436, Chrome CDP on 9228, the real bridge on 17896, a local
model channel on 17906 and a local import page on 17907; the data root lives
under `tmp/e2e/use-cases/data`. All processes are stopped on exit. Artifacts
(scenarios and their `manifest.json` + step PNGs) land in `artifacts/e2e/`.
`E2E_GROUPS` limits the run to comma-separated group names for debugging.
