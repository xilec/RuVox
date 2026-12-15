# User-guide coverage

Coverage of [`docs/user-guide.md`](../docs/user-guide.md) by the CDP + real-bridge
suite. One row is one user-facing use case at the level the guide documents it
(a bullet or a small group of tightly coupled bullets). A row counts as
`covered` only when a scenario asserts real UI state or real backend state
through the test bridge — a button click without a state assertion, or a
synthetic backend reply, does not count. `partial` rows have a real assertion for
part of the flow but not all of it; `gap` rows have no honest automated check.
Closely coupled flows that fail for the same harness reason are recorded as one
gap row, with the reason.

| # | Guide section / use case | Covered by | Status |
| --- | --- | --- | --- |
| 1 | 1 First launch — bundle prompt, progress, activation without restart | `first-run.mjs` | covered |
| 2 | 1 First launch — «Выбрать движок», refusal, «Модели и голоса» | `first-run.mjs`, `models-dialog.mjs` | covered (decline path, Settings entry, real install/activation) |
| 3 | 1 First launch — model inventory, metrics, versions, update/delete | `models-dialog.mjs` | covered (inventory, metrics, active update/delete refusal, inactive update to v2 and delete with disk checks) |
| 4 | 2 Adding text — «Добавить» from clipboard | `use-cases.mjs` / `clipboard-add` | covered |
| 5 | 2 Adding text — `Ctrl+V` paste | `use-cases.mjs` / `paste-shortcut` | covered |
| 6 | 2 Adding text — drag-and-drop, `Файл…`, `Файл с кодировкой…`, encoding override | — | **gap**: native file picker / webview drag-drop payload cannot be driven over CDP without faking the event |
| 7 | 2 Adding text — «По ссылке…»: real backend fetch and live preview | `use-cases.mjs` / `url-import`, `url-confirm` | covered (fetch, live preview, and confirmation into the queue as a `source: url` entry) |
| 8 | 3 Preview — original vs normalized panes | `preview-scroll.mjs`, `use-cases.mjs` / `clipboard-add` | covered |
| 9 | 3 Preview — source format selection and text editing | `use-cases.mjs` / `format-and-edit` | covered |
| 10 | 3 Preview — quick-add a selected word to the dictionary | `use-cases.mjs` / `quick-add` | covered |
| 11 | 3 Preview — synchronized scrolling | `preview-scroll.mjs` | covered |
| 12 | 3 Preview — synthesize from the dialog | `use-cases.mjs` / `synthesize-entry`, `gigaedge-synthesize` | covered (real terminal error and real GigaEdge success with audio, timestamps and generation snapshot; playback is row 20) |
| 13 | 2/3 — disabling the preview dialog | `use-cases.mjs` / `settings-changed`, `settings-gate`, `settings-reset`, `settings-reset-saved` | covered (persisted toggle, gate without preview, reset to factory default) |
| 14 | 4 Queue — card with title, status and duration | `use-cases.mjs` / `search-and-status` | covered (seeded ready card badge, duration and title asserted) |
| 15 | 4 Queue — search by note/title, `Ctrl+F`, `Esc` | `use-cases.mjs` / `search-and-status`, `search-shortcuts` | covered |
| 16 | 4 Queue — context menu and generation parameters | `use-cases.mjs` / `context-menu`, `generation-params` | covered (context menu and stored generation snapshot values asserted) |
| 17 | 5 Playback — editable title and note in the entry header | `use-cases.mjs` / `select-and-title`, `edit-note` | covered (title and note persisted; title shown in the queue card and header after reload; note saved with Ctrl+Enter) |
| 18 | 5 — speed (persisted) and volume | `use-cases.mjs` / `speed-and-volume` | covered (speed persisted in config; volume slider synced and `set_volume` observed; the mpv instance itself is row 20) |
| 19a | 3/4/10 — background synthesis success | `use-cases.mjs` / `gigaedge-synthesize`, `gigaedge-params` | covered (real local GigaEdge bundle: ready entry, Ogg Opus/WAV file, duration, word timestamps, generation snapshot and header; the real bundle is linked into the scratch data root) |
| 19b | 3/4/10 — synthesis notifications and live queue update | — | **gap**: the bridge replays only `bundle_download_*` events; `entry_updated`/`tts_error` (live queue status and ready/error notifications) are visible only after a reload |
| 19c | 3/4/10 — unreadable-symbol card in the preview | — | **gap**: not driven — ordinary previews with the real GigaEdge bundle are readable because out-of-alphabet glyphs are rewritten/stripped; the defensive card still has no constructed E2E trigger |
| 19d | 3/4/10 — error card with cause and «Повторить» | `use-cases.mjs` / `synthesize-entry` | covered (real terminal error, cause and retry button present; the retry click is not driven) |
| 19e | 3/4/10 — URL-entry confirmation into the queue | `use-cases.mjs` / `url-confirm` | covered (real backend adds the entry with `source: url`) |
| 20 | 5/9/10 — play/pause, seek, word highlight, «Читать сейчас», «Нет звука» | — | **gap**: mpv in the headless Xvfb session never reports a playing state; asserting it would flake or require a fake success |
| 21 | 5 — reading width/scale and format controls | `use-cases.mjs` / `settings-initial`, `settings-changed`, `settings-reset`, `markdown-rendered`, `markdown-source` | covered (width/scale persisted and reset; Markdown rendered/source toggle persisted as `display_mode`) |
| 22 | 6 Settings — search, `Enter`/`Esc`, save and reset | `use-cases.mjs` / `search-and-enter`, `settings-initial`, `settings-changed`, `settings-reset`, `settings-reset-saved` | covered |
| 23 | 6 Settings — «Движок и голос», unavailable engines, accent status | `settings-engine.mjs` | covered |
| 24 | 6 Settings — «Чтение текста» / preview gate | `use-cases.mjs` / `settings-changed`, `settings-gate`, `settings-reset` | covered |
| 25 | 7 Dictionary — entries, forms, scopes, on-disk file | `use-cases.mjs` / `preview-before`, `quick-add`, `dictionary-saved`, `preview-recomputed` | covered |
| 26 | 7 Dictionary — import/export TOML and «Прослушать» | — | **gap**: native file pickers for TOML import/export and the mpv-based pronunciation preview (row 20) cannot be driven honestly in this harness |
| 27 | 8 Tray — icon menu, «Добавить», exit and close-to-tray | — | **gap**: the tray is a native Tauri menu; CDP only sees the webview |
| 28 | 9 Hotkeys — `Ctrl+F`, `Esc` (`Space`, `→` are in row 20) | `use-cases.mjs` / `search-shortcuts` | covered |

**Achieved: 26/32 covered (81%), 0 partial, 6 gaps.** All ten guide sections
appear in the table. Section 8 (tray), live synthesis notifications, the
unreadable-symbol card, the file picker, the dictionary TOML import/export and
the audio parts of sections 5 and 10 remain explicit gaps. The gap rows state a
concrete reason instead of simulating success.

`use-cases.mjs` runs its seven groups sequentially in one app/Chrome session:
`use-cases-clipboard`, `use-cases-dictionary`, `use-cases-queue`,
`use-cases-playback`, `use-cases-url-import`, `use-cases-settings`,
`use-cases-real-synthesis`. The last group links the locally installed GigaEdge
bundle into the scratch data root (`E2E_GIGAEDGE_BUNDLE` overrides it) and fails
with an actionable message when no verified bundle is available; the run itself
never downloads a model. Each group has its own page, manifest and screenshots.
`E2E_GROUPS` limits the run to
comma-separated group names for debugging. The full local run is `just e2e`
(see [README.md](README.md)); measured runtime and the latest artifact label are
printed by `run-all.mjs` at the end of every run rather than hardcoded here.
