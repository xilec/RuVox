# Changelog

Notable changes in RuVox, in chronological order.

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- **Keyboard control in the preview dialog.** Once the preview is ready,
  «Предпросмотр нормализации» moves focus to «Синтезировать» /
  «Перегенерировать» (or «Редактировать» when normalization reports an
  unreadable character): Enter and Space activate the focused control (the
  primary action, «Отмена», «Редактировать», the checkboxes, the «Читать
  сейчас» switch), and Arrow Left/Right walk the dialog's controls
  (Tab/Shift+Tab keep the native focus order).
- **Deleting a queue entry with the keyboard.** `Delete` on the selected
  record opens the same confirmation dialog as the context menu's «Удалить»;
  `Enter` confirms the deletion and `Esc` cancels it.

- **Entry id in the recording parameters dialog.** The dialog shows the
  entry's UUID with a copy icon, so a single history entry can be cited
  verbatim in bug reports and debugging references.

- **Paste validation on the `Ctrl+V` hotkey.** A paste now runs the active
  engine's readability probe before the entry is created: a character the
  engine cannot read blocks the ingestion and opens a modal with the same
  unreadable-character card and report actions as the normalization preview.
  `Ctrl+Shift+V` (`Cmd+Shift+V`) runs the Add flow with the preview-dialog
  gate, like the Add button.

- **Important entries in the queue.** A star in the bottom-right corner of a
  card (and the «Пометить как важное» / «Снять пометку важного» context-menu
  item) marks an entry as important, including while it is still synthesizing.
  With the new «Показывать важные записи в начале списка» setting (on by
  default), important entries are duplicated in a «Важное» block above the rest
  of the queue, separated by a divider; turning the setting off keeps only the
  star in the general list.

### Changed

- **A two-row viewer header with a metadata chip.** Metadata moved into a chip
  at the right of the title (its popover shows the date and voice); «Готово» is
  no longer repeated from the queue card, and the note shares a row with the
  viewer controls.

### Fixed

- **Dotted dates and versions no longer collide.** A Linux kernel version such
  as `7.3.11` no longer reads as «7 марта 2011 года»: a dotted `DD.MM.YY`
  triple reads as a date only when the surrounding words mark it as a date;
  otherwise it reads neutrally («семь точка три точка одиннадцать»).
  `7.3.11.2` and `7.3.11-rc1` are now read as versions instead of a date plus
  the remaining tail.
- **A user dictionary stress mark no longer blocks the GigaEdge preview.** A `+`
  before a vowel in a spoken form (`дор+ог`) is the stress mark the engine
  consumes, while a bare `+` is still reported.
- **Decimal slash ratios, digits after prose slashes and dotted abbreviation versions are now read.**
  `60,1/65,6` reads «шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых», `1/65,6` keeps its denominator, `A/1` no longer leaves a raw digit, and `HTTP/1.1` reads its dotted version whole.
- **The normalization preview no longer waits a second before showing its first result.**
  Opening the dialog fires the initial `previewNormalize` request immediately (it used
  to wait out the 1 s edit debounce), so the right pane appears as fast as the
  backend normalization itself; editing stays debounced as before.
- **Re-opening the normalization preview with new text shows it immediately.**
  Closing the dialog, copying different text and opening it again used to send the
  previous clipboard text first and the new one a second later behind the debounce;
  the first request now always reads the current text. The edit debounce is also
  shorter — 300 ms instead of 1 s — so live re-normalization keeps up with typing.
- **A lone `@` in prose is now read aloud as «собака».** Mentions and author credits such as `by @tianyicui` no longer leave a literal `@` that GigaEdge rejects as an unreadable symbol or that Russian-only engines silently drop.
- **«Открыть папку» in Settings and «Показать файл» in the bug report now reach the file manager.**
  The buttons called a blocking D-Bus helper inside the app's async runtime, which panicked and left the click silent; the data folder button also pointed at the not-yet-written `history.json`. Both buttons now open the folder itself, and a missing path reports a localized error.


## [0.8.0] — 2026-12-21 — Media controls, KaTeX math and keyboard navigation

### Added

- **LaTeX math in Markdown mode.** Inline `\(...\)` / `$...$` and display
  `\[...\]` / `$$...$$` formulas render with KaTeX in the viewer. The source
  view keeps the LaTeX text; if KaTeX rejects a formula its source is shown
  literally, and each rendered formula highlights as one fragment during
  playback.

- **Queue navigation with the keyboard.** `↑`/`↓` move the selection through
  the queue (also from the search field); `Tab`/`Shift+Tab` move focus between
  records and card buttons; `Enter` starts playback of a ready record, `Space`
  selects the focused record.

- **Playback speed hotkeys.** `[`/`]` (and `х`/`ъ` on a Russian layout)
  decrease/increase playback speed by 0.1.

- **Headset play/pause buttons control narration.** RuVox registers as an MPRIS player on Linux and an SMTC media session on Windows, so the button works even when the window is unfocused. Enabled by default; disable it in Settings → Interface.

### Fixed

- **Closing the window into the tray no longer aborts RuVox when media keys are
  enabled.** The media-controls poll task could reach an already destroyed mpv
  instance during the close; the player is now torn down before the mpv plugin
  removes it, and the hidden window keeps working for tray restore and the
  headset play/pause key.

- **The Windows media flyout shows the real track duration and RuVox's name.**
  The SMTC timeline was ten times too short (microseconds passed as WinRT
  ticks), and the flyout fell back to `ruvox-tauri.exe` instead of the
  installed RuVox app identity.

- **New formula-bearing pastes are auto-detected as Markdown.** A recognized
  `\(...\)` or other LaTeX math span now selects Markdown in the preview and
  direct ingestion, so the viewer typesets the formula without a manual format
  choice. Entries already saved as `plain` keep their recorded format.

- **Pasted LaTeX formulas no longer stop GigaEdge with a caret error.**
  Inline `\(...\)` and display `\[...\]` math now reads `^` as a power and
  common commands such as `\cdot` and `\approx` by their symbol instead of
  leaving a caret or command name in the normalized text.

- **A Latin word glued to Cyrillic is no longer left unreadable.**
  `столкновенияExport to Sheets` now reads «столкновения экспорт то шитс»
  for GigaEdge instead of leaving `Export` in the normalized text.

- **GigaEdge no longer races through a paragraph when the duration model
  collapses.** The duration predictor could return one frame per symbol for a
  long chunk and make speech unintelligible; the engine now detects the
  collapse and retries with scaled BERT conditioning. Normal chunks are
  unchanged.

- **Indented Markdown list markers with extra spaces no longer break narration.**
  Nested items like `    1.  Пункт` read as «первое:Пункт» instead of leaking a
  standalone «один.» sentence.

- **Silero preview no longer blocks text that contains parentheses.** Silero
  has no parentheses in its model alphabet, so prose parentheses are dropped as
  a word boundary instead of being reported as unreadable; TeraTTS and GigaEdge
  keep them.

- **An approximation sign before a currency amount is spoken.** `~$5` reads
  «около пяти долларов» and `≈$5` reads «примерно пять долларов» instead of
  leaving the tilde in the normalized text, where GigaEdge reports it as
  unreadable.

- **A decimal with a glued Latin letter run is read whole.** `4.5M` reads
  «четыре точка пять эм», `1,5M` reads «полтора эм», and decimal range bounds
  share one run (`1.5–2.5M` reads «от полутора до двух с половиной эм»).
  GigaEdge no longer reports the leftover digits or glued letter as unreadable.

- **A number with a glued Cyrillic letter is read as a table label.** `Таблица
  1а` reads «Таблица один а» and the reported `**Таблица 1а. Доколониальные
  города и Эфиопия**` line no longer leaves the digit for GigaEdge; a Cyrillic
  letter run glued to digits (`2ГИС`, `а1`) is split and read the same way.

- **Accented Latin words are transliterated.** `Société` and `Lourenço` now read
  in Russian (for example «сосит» and «лауренко») instead of leaving Latin
  letters that GigaEdge cannot read.

- **A bare `%` in a heading is spoken.** With units expanded, `Владение
  техникой, % домохозяйств` reads «Владение техникой, процент домохозяйств»; a
  profile that reads units natively keeps the sign.

- **A hyphenated year after a Cyrillic name is read.** `Кимберли-1882,
  Иджора-1923` reads «Кимберли-тысяча восемьсот восемьдесят два,
  Иджора-тысяча девятьсот двадцать три» instead of leaving the digits.

- **TeraTTS reads letter-digit tokens instead of dropping them.** With digits
  expanded and Latin prose and identifiers routed natively, `Taylor C602` reads
  «Taylor си шестьсот два» and digit-bearing tokens (`Wav2Vec2`,
  `getUserData2`, `UTF-8`, `b7cd7a19`, `Société2`) are narrated as on the

- **Unreadable quote characters are dropped instead of being read aloud.**
  Quotes that cannot be pronounced (smart quotes, primes, etc.) are now removed
  from the normalized text instead of being passed through verbatim to the
  engine. (#508)

## [0.7.1] — 2026-12-15 — Normalization Polish

### Added
- **Markdown images gain a narration mode.** A new «Озвучка картинок»
  setting under «Чтение текста» chooses «Пропускать», «Описание» (default)
  or «Описание и ссылка»; doubled spaces in an image alt or title no longer
  leak the address.

### Changed

- **Engine settings no longer show bundle download buttons.** Model installation, updates and deletion live in the «Модели и голоса» dialog.


### Fixed
- **Synchronized scrolling in the preview dialog aligns the panes as soon as it
  is enabled.** The normalized pane jumps to the left pane's relative scroll
  position instead of waiting for the next scroll event.
- **Inline code with a folded apostrophe no longer leaks backticks on GigaEdge.**
  A `'` inside a code span (`'static`, `impl IntoElement + 'static`) still
  gets its span read as code even though the quote phase folded the character
  first, so a pasted Markdown document previews without tripping the
  unreadable-character gate on `` ` `` (U+0060).
- **A slash ratio without a simple fraction reads both sides as numbers.**
  `23/28` reads «двадцать три слэш двадцать восемь» instead of leaving raw
  digits that Silero and GigaEdge drop; `18/18` and `13/22/24` read the same way.
- **A slash after a Cyrillic word and a sentence-ending period no longer glue
  or become path structure.** `ветки/worktree` reads «ветки слэш ворктри», and
  `доки/OpenSpec.` keeps its final period silent instead of reading «точка».
- **A letter-leading hex hash reads character by character, including inside
  inline code and identifiers.** `b7cd7a19` reads «би семь си ди семь эй один
  девять» instead of splitting digit runs as numbers; `d29bf20` and
  `b87685eac8e2` read per character too.
- **A tilde starts a file path only as a home directory.** `~1/2` reads «около
  одной второй» instead of «~ один слэш два», while `~/.config/settings.json`
  keeps reading as a home path and `~user/file` stops being one.
- **A range with a shared letter suffix reads both bounds.** `30–35B токенов`
  reads «от тридцати до тридцати пяти би токенов» instead of leaving the left
  bound as raw digits, while a compound token such as `4-35B-A3B` keeps its
  reading.
- **An approximation sign is spoken before a date, a time and a dotted
  number.** `~10.05.2026` reads «примерно десятое мая две тысячи двадцать
  шестого года», `~12:30` — «примерно двенадцать часов тридцать минут», and
  `~10.05` — «примерно десять точка ноль пять»: a construct that cannot form the
  prefix's genitive keeps its own case instead of taking a case it has none of.
- **The approximation sign is spoken before a range and before a
  letter-suffixed number.** `~3B` reads «около трёх би», `~30k` — «около
  тридцати кей», `~10–14 тыс.` — «примерно от десяти до четырнадцати тысяч»,
  `~30–35k` keeps both bounds («примерно от тридцати до тридцати пяти кей»),
  and a range's shared scale word («тыс.», «млн», «млрд») is no longer dropped.
  A digit+letter token without a prefix keeps its reading (`46k` → «сорок
  шесть кей»).

- **A count followed by `k` reads as thousands.** `30k` reads «тридцать тысяч»
  instead of «тридцать кей», the noun agrees with the count (`1k` → «тысяча»,
  `2k` → «две тысячи», `46k` → «сорок шесть тысяч»), and the scale works under
  an approximation prefix and on a range (`~30k` → «около тридцати тысяч»,
  `30–35k` → «от тридцати до тридцати пяти тысяч»). An upper-case `K` keeps
  the letter name for a resolution standard (`4K` → «четыре кей»); the `~30k`
  and `~30–35k` examples above read as thousands now.


- **The active engine can download its missing bundle on first run.** An
  installed active bundle is still protected from replacement.

- **Synchronized preview scrolling keeps up with consecutive scroll events.**
  Echo protection no longer drops a second scroll in the same frame.

- **Letterlike letters and math superscripts read as words.** `ℝ`, `ℕ`, `ℤ`,
  `ℂ`, `ℚ`, `ℍ`, `ℙ` and super/subscripts (`ⁿ`, `²`, `₁`, `⁻¹`, `10⁻³`) read
  as words («эр эн», «фи один», «фи минус один»), a standalone `½` reads «одна
  вторая» while `3½` keeps «три с половиной», and the set/relation glyphs
  `∖ ∘ ≅ ↑ −` are named — so a pasted math page previews on GigaEdge instead of
  stopping on `ℝ`.

- **Model names with a version no longer leak Latin.** A word glued to digits
  (`Qwen4`, `Web3`, `getUserData2`, `ChatGPT4`) or an abbreviation with a
  lower-case tail (`GPT4o`) reads in Russian, and a version dot inside the
  suffix stays «точка» (`Qwen2.5`), so the preview no longer blocks a whole
  article on the first Latin character (#450).

- **Word highlighting no longer sticks after a pause.** The active word is
  painted through the CSS Custom Highlight API, so resuming playback cannot
  leave the previous word marked; words in inline code, fenced code blocks
  (mermaid diagrams excepted), markdown escapes and HTML entities are
  highlighted again; and a word change no longer scans and rewrites the
  rendered text (#446).
- **Settings no longer lose each other's changes.** Concurrent config writes
  (reading scale, theme, speed) patch the stored config under one lock, so a
  restart keeps every applied setting instead of the last writer's snapshot
  (#365).
- **The unreadable-character report carries the source text.** «Сообщить об
  ошибке» now inlines the previewed text into the prefilled issue body when the
  form URL fits; a longer text is saved to `bug-reports/`, the body names the
  path for a manual attach, and a «Показать файл» notification reveals that
  file in the file manager.
- **Markdown emphasis no longer reaches the engine.** Bold and italic markers
  (`**жирный**`, `_курсив_`) are stripped as structure, `*`/`+` list bullets
  are dropped, and a surviving `*`/`_` is spoken or removed by the leftover
  phase — so a pasted article synthesizes on GigaEdge instead of tripping its
  unreadable-character gate (#441).
- **Versions and commit hashes in inline code are spoken.** An identifier or a
  code span that mixes letters and digits (`v0.7.0`, `f34168f`, `utf8`) reads
  its digit runs as numbers and a dot between them as «точка», so a document
  that mentions a version no longer trips the unreadable-character gate (#444).
- **The rest of the Markdown syntax stays out of the engine.** An issue
  reference (`#360`) reads «номер 360» and every other hash reads «решётка»;
  escapes, images, reference links, task lists, footnotes, `~~~` fences, setext
  underlines, strikethrough, autolinks, template markers and math delimiters
  are structure, so a pasted document no longer trips an engine's
  unreadable-character gate (#447).
- **HTML entities and the last stray characters stay out of the engine.**
  `&amp;`, `&nbsp;`, `&mdash;` and numeric entities read as the character they
  encode, a `C:\` path is read whole instead of leaving backslashes, and a
  backslash that survived every Markdown pass becomes a word boundary — so a
  a pasted document no longer trips an engine's unreadable-character gate on
  them; a bare symbol in inline code (`&`, `|`) is named from the same table
  instead of reaching the engine.
- **Unicode list markers and stray symbols stay out of the engine.** Bullet
  glyphs (`•`, `‣`, `⁃`, `◦`, `▪`, `▫`) are Markdown structure now, and a
  non-ASCII symbol that no phase reads (`✔`, `✘`, `▶`, `●`)
  becomes a word boundary — a pasted article or math page previews on GigaEdge
  instead of tripping its unreadable-character gate.
- **Fenced blocks, Latin tokens with a digit and prose math notation read as
  words.** A fenced block ends at a line of its own fence character, so an ASCII
  drawing with a `~~~` separator stays code instead of leaking its bars into
  prose; a Latin token with a digit inside it (`Wav2Vec2`, `Wav2vec`, `GLM-5.3`)
  is read instead of reaching the engine; a surviving `|` is a word boundary and
  a number before a Greek letter (`2π`) is spoken.

## [0.7.0] — 2026-12-11 — TeraTTSv2, GigaEdge and many more

### Added
- **TeraTTSv2 engine** — an in-process engine runs the 99M TeraTTSv2
  flow-matching model on ONNX Runtime at 44.1 kHz, with four Russian voices
  (`ru_m5` default, `ru_f1`, `ru_f2`, `ru_m1`) and dictionary-based
  accentuation; its ~410 MB model bundle is downloaded on demand from
  Settings. Text-to-speech powered by TeraTTSv2 by TeraSpace
  (Open RAIL-M; see `teratts/NOTICE`).
- **Mixed Russian/English narration on TeraTTSv2** — Latin prose, brands and
  code identifiers stay for the engine, which reads them in English with the
  same selected voice, while numbers, units, URLs, emails and code blocks stay
  with the Russian pipeline; the engine synthesizes language segments into one
  44.1 kHz file with continuous word highlighting (#308, #311).
- **GigaEdge TTS engine** — an in-process engine with two voices
  («Женский»/«Мужской»), 24 kHz, and a ~220 MB bundle downloaded on demand
  from Settings (#411).
- **Optional neural accentuation for TeraTTSv2** — a new «Акцентуатор» card in
  the model inventory downloads the RUAccent component (int8 ~150 MB, the
  recommended variant, or fp32 ~500 MB) into `voices/ruaccent-nn/`, shows the
  installed variant and frees it again on delete; without it the dictionary
  keeps placing stress.

- **Unreadable-character warning in the preview** — when the active engine's
  text frontend would drop a character (say `|` for TeraTTSv2), the normalized
  pane shows an error card naming the character, its code point and its source
  line and column instead of the text, and synthesis is blocked until the text
  is fixed (regenerating a stored entry stays available: its text cannot be
  edited there); the card offers «Скопировать промпт ошибки» (dumps the source to
  `bug-reports/` and copies an English prompt) and «Сообщить об ошибке» (a
  prefilled upstream issue).

- **One synthesis path for TeraTTSv2 and GigaEdge** — the app now drives both
  engines through the shared contract for audio and word timings, keeping
  per-word highlighting and the queue's remaining-time estimate (#420).

- **Measured quality and speed in the model download dialog** — quality is now
  one integer score on a 20–100 scale from the deterministic quality benchmark
  (Russian voices, mean of the two best), with the bar derived from that score;
  every bundle also shows its long-article `×N` speed and short-phrase latency,
  a second bar for the SIGMOS noise/reverb subscore, and a short engine note,
  or «нет данных» when an engine has no measured score.
- **Stage and remaining time on the queue card** — a processing card now names
  the stage that is running («Синтез…» / «Сохранение…») and, once measured, adds
  «осталось ~N мин»; a cancelled run stops updating the card at once (#402).
- **Document-relative images in imported Markdown and HTML** — file imports keep a per-entry folder with a text snapshot and images referenced by relative paths: hardlinks by default (with per-resource copy fallback), absolute source paths, or independent copies; the viewer renders those images as data URIs without rewriting the entry text, and entry parameters report the mode and any fallback count.

- **User guide** — a Russian end-to-end guide to the interface, linked from
  the README: first launch and model bundles, adding text, the preview, the
  queue, playback, settings, the dictionary, the tray, a hotkey reference and
  troubleshooting. UI references are schematic ASCII mockups rather than
  screenshots, so they can be diffed and updated with the UI (#350).
- **Preview a word's pronunciation in the dictionary editor** — the «Слово»
  and «Как произносить» fields each get a play control: «Слово» speaks how the
  pipeline reads the token today (saved dictionary applied), «Как
  произносить» speaks the typed form with the `+` stress mark kept only for
  engines that render it. The preview always uses the active engine and is
  ephemeral — no history entry, no queue state, no player involvement beyond
  pausing narration — and a repeated preview of the same text is served from
  a small in-memory cache (#349).
- **Add a word to the pronunciation dictionary from the viewer** —
  right-click a selected word while reading (plain, Markdown or HTML) and
  choose «В словарь»: the editor opens prefilled and the entry saves
  immediately, keeping the old recording until it is regenerated from the
  entry's context menu (#348).
- **Editable title and note in the viewer** — every entry gets a title seeded
  from its first line and an editable note, shown with the date added, the
  status and the engine/voice of the current recording in a header above the
  text; saving is optimistic with rollback and a toast on failure, clearing
  the title falls back to the derived one, and an incoming status update never
  discards an open draft (#353).
- **Titles in the queue and search over title and note** — queue cards show
  the entry title (or the derived fallback) on one line with the full title in
  the tooltip, and the queue search matches titles and notes as well as the
  source text (#353).
- **Reading width and scale** — the viewer gains a «Узко | Широко» column
  switch and a `[ − ] 100% [ + ]` scale stepper (80–200 %) applied as CSS
  `zoom` to the whole rendered document, so text, headings, code, tables and
  images grow together in every display mode; both choices persist and are
  mirrored in a new Settings «Чтение текста» block (#354, #357).
- **Synthesis progress and inline cancel in the queue** — a running entry
  shows «Синтез… 0:42», a queued one «В очереди», and both offer «Отменить» (#352).
- **Synthesis failures stay on the queue card** — the stored engine reason and
  a «Повторить» action, plus an amber note when a regeneration failed (#351).
- **Hyphenated dictionary words** — a source word may now contain an internal
  hyphen, and such an entry is matched as a whole word: `UTF-8` → «у тэф
  восемь» wins over entries for its parts and over the built-in reading, while
  part entries keep working when no whole-word entry exists (#279).
- **Model bundle updates and cleanup** — Settings shows installed versions,
  model ids and sizes for each engine bundle; checks
  a small update channel, installs updates atomically with rollback, skips a
  version, and deletes inactive assets; the generation snapshot records bundle
  provenance (#317).
- **Engine-scoped dictionaries** — the dictionary file now holds named
  collections: a global one for every engine and optional per-engine ones.
  Engine entries win on the same source word, the editor has a scope selector,
  and import/export work on the selected collection; existing files migrate
  losslessly into the global collection (#310).
- **Russian words in the dictionary** — the source word may be a Russian
  Cyrillic token (`замок`), so a wrong stress can be fixed with `зам+ок`; the
  entry matches the exact word form, case-insensitively (#315).
- **Inflected forms in the dictionary** — a Russian entry can list additional
  exact word forms (`замка`, `замке`, …) that share its pronunciation, so one
  entry covers the forms the user confirms without any runtime stemming; the
  editor has a «Формы слова» field, forms persist in the TOML file, and an
  unlisted inflection is still left alone (#316).
- **Dictionary stress marks** — a pronunciation entry may now carry one `+`
  immediately before a Russian vowel (`Москв+а`), and the mark reaches an
  engine that supports stress: today the in-process Silero, where it
  overrides the automatic accentuation. The `ttsd` sidecar drops the mark;
  the dictionary form shows a help icon and validates the syntax
  (#312).

### Changed
- **GigaEdge reads single quotes as double quotes** — the model alphabet has no
  `'` and the text stage folds double quotes, so the normalization pipeline now
  hands GigaEdge `"` in their place (the profile decides: other engines keep
  the quote). Without it a text with `'цитата'` would be reported unreadable and
  blocked in the preview.
- **GigaEdge pins its speed label** — the duration model's per-token `speed`
  prosody label is fixed at `2` instead of following the prediction (the
  previous `3..=4` clamp made ordinary prose read slowly); a voice without the
  feature and an explicit override still win.
- **GigaEdge speaks whole paragraphs** — the engine now sends one paragraph per
  model start and uses zero noise, which keeps the rate and F0 steadier than
  sentence-by-sentence synthesis; a paragraph longer than 700 characters or
  650 marked symbols is cut at a sentence or word boundary before the model's
  800-symbol limit.
- **Shorter pause when the narrator switches language** — TeraTTSv2 now
  leaves 40 ms instead of 200 ms between language segments, so an English term
  inside a Russian sentence no longer sounds like a sentence break; the
  paragraph pause stays 250 ms.
- **TeraTTSv2 encodes while it synthesizes** — the engine feeds a single
  Opus encoder through a bounded queue instead of buffering the whole
  recording and encoding it afterwards, so encoding no longer adds a second
  full-length wait after synthesis; the recording is still published
  atomically, word timestamps are unchanged, and an encode failure keeps the
  staged WAV as before.
- **Generation timings in the recording parameters** — «Параметры записи…»
  now reports what the run cost: «Синтез речи», «Сохранение записи» (only for
  engines that encode after synthesizing — TeraTTSv2 encodes while it
  synthesizes, so it shows synthesis alone) and «Всего». The numbers are
  measured, stored in the entry's generation snapshot and also written to the
  log as a `generation timings:` record, so a slow run can be explained after
  the fact; recordings made by older builds show no timing rows.
- **Durations roll over into hours** — a two-hour recording reads `2:00:35` in
  the queue card and the parameters dialog instead of `120:35`, matching the
  player's clock (#402 follow-up).
- **Compact queue cards** — `pending`/`processing` entries drop the duplicate
  badge; failed cards keep the compact failure block with a generic message.
- **English constructs are spelled in English on the native route** — a number
  that owns a unit, percentage, currency, date, time, version, range, reference
  or ordinal suffix inside English prose now becomes Latin English words on a
  Latin-native engine («the API grew 50%» → «the API grew fifty percent»,
  «100 MB» → «one hundred megabytes»), carries one prose-Latin span so the
  English block is not split, and keeps the transliterated reading on the
  narrated route (#372).
- **English readings are corrected** — «the» is read «зэ», «and» — «энд»,
  «three» — «фри», «thirty» — «фёти», «hundred» — «хандрэд», «percent» —
  «пёрсэнт»; the Latin words, the native route and its fixtures are unchanged
  (#373).
- **English constructs are read in English on the narrated route** — a number
  that owns a unit, percentage, currency, date, time, version, range, reference
  or ordinal suffix inside English prose now reads in English and is
  transliterated for a Russian-only engine («the API grew 50%» → «…фифти
  пёрсэнт…», «100 MB» → «уан хандрэд мегабайтс», «12.05.2024» → «зэ твелфс ов
  мэй…»), while Russian sentences, the native route and every other construct
  keep their Russian reading (#371).
- **TeraTTSv2 is the default engine** — a fresh config starts on it and the
  first launch offers its ~410 MB bundle; declining the offer opens
  Settings → «Движок и голос» → «Модели и голоса» and persists nothing, so
  the prompt returns on the next launch. Existing configs keep their engine,
  Silero Native (~230 MB) and GigaEdge (~220 MB) stay alternatives in
  Settings, and the "experimental" label is gone (#359).
- **Settings split into sections with search** — the dialog is now a two-pane
  window with a section nav (engine and voice, text reading, notifications,
  storage, interface, dictionary, about), a search field that matches labels
  from both the RU and EN catalogs, highlights the matched text and hides
  sections without matches, a per-section unsaved dot with «Изменено: N» in
  the footer, a footer that never scrolls away, and a section `Select` in a
  narrow window; every control and the save semantics are unchanged (#355).
- **Audio saving is faster and needs no system libopus** — the WAV → Ogg-Opus
  transcode now uses the pure-Rust `opus1` encoder (SSE4.1/AVX2 SILK kernels)
  instead of the C `libopus` FFI: ~1.5× faster on a 22-minute narration (8.7 s
  → 5.7 s) at the same 32 kbps, and the app no longer needs a native Opus
  library to build or run. WAV export decodes through the same pure-Rust codec
  — a valid decode of the stored stream, not bit-identical to `libopus` on
  x86-64 (#19).
- **The viewer's format switch moved into the entry header** — it now sits at
  the right of the metadata row next to the reading width/scale controls, so
  the reading area starts directly with the text (#353).
- **A number read in English is spelled out on a Latin-native engine** — the
  native route now replaces the digits with the English words («In 2024 we
  shipped 3 releases.» → «In twenty twenty-four we shipped three releases.»), so
  the preview shows what is spoken and the number stays inside the English
  block; a year reads as two pairs there, and the narrated route keeps its
  transliterated cardinal. A native English block is synthesized as one segment
  now, so the engine no longer inserts its 200 ms segment pause between words
  (#370).
- **Numbers in English prose are read in English** — a standalone number in
  English prose now reads as an English cardinal instead of a Russian one: a
  narrating engine gets it transliterated («In 2024 we…» → «ин ту саузенд
  твенти-фо ви…»), and a Latin-native engine keeps the digits inside the English
  block instead of splitting it with a Russian numeral, while numbers in Russian
  context keep their readings. Constructs — decimals, ranges, signs, currency,
  units and percent — keep their existing readings for now (#369).
- **The viewer switches only between the rendered view and the source** — a
  markdown entry offers «Markdown | Исходный», an HTML entry «HTML |
  Исходный», and a plain entry has no switch at all; the choice survives
  restarts and entry switches, while the entry's source format is recorded
  once at ingestion and no longer doubles as the display mode (#356).
- **Numbers, ordinals and dates are read naturally** — one numeric span layer
  replaces the interleaved number, date, time, version, range, percentage and
  size phases and reads every candidate in context: «в 2024 году» → «в две
  тысячи двадцать четвёртом году», «5-й этаж» → «пятый этаж», «10 000 рублей»
  → «десять тысяч рублей», «1,5 кг» → «полтора килограмма», plus dates,
  ranges, money, phones and identifiers; 199 corpus cases pin the readings and
  normalization of the 1 MB sample is ~1.35× faster (11.8 s → 8.8 s, #343).
- **TeraTTSv2 synthesizes chunks in parallel lanes** — the engine opens four
  independent ONNX session sets and synthesizes chunks concurrently, cutting
  the first synthesis of a long article by ~2.4× (96.7 s → 39.1 s for 18.7
  minutes of audio); word timestamps and highlighting are unchanged, while
  sample-exact audio stays tied to the intra-op thread count, as before. The
  cost is memory (~3.9 GiB peak instead of ~1.6 GiB).
- **English reading is a user setting** — Settings has an «Английский текст»
  control («Авто» / «Нативно» / «По-русски»): the choice now belongs to the
  listener instead of the engine profile, applies to the next synthesis
  without a restart, survives engine switches, and `auto` keeps the behaviour
  of every existing engine; requesting native reading on an engine without an
  English voice falls back to transliteration with a hint (#330).
- **Code blocks are read natively by TeraTTSv2** — with «Читать
  полностью», a fenced block is handed to the engine as code instead of
  being spelled out in Russian; «Кратко» still announces the block on every
  engine, and the other engines keep narrating it (#325).
- **English spelling rules** — the transliteration fallback now understands
  silent `e`, vowel digraphs, soft `c`/`g`, voiced `s`, and the common
  `-tion`/`-sion`/`-ture`/`-cial`/`-tial` endings, so words read closer to
  English without a dictionary entry (`page` → «пейдж», `file` → «файл»,
  `package` → «пэкэдж», `feature` → «фиче»); redundant `IT_TERMS` entries were
  removed and the irregular/guard ones kept; listening-verified readings such
  as `method` → «мэтод» and `function` → «фанкшин» are curated (#306).

- **Letter-digit tokens are spoken** — `p95`, `v2`, `x86`, `sha256` and
  similar tokens no longer disappear from the audio on Russian-only engines:
  a curated whole-token reading wins (`mp3`), otherwise the letter and digit
  runs are read by their existing normalizers (`p95` → `пи девяносто пять`);
  a native engine keeps the token for its own reading (#313).
- **`IPv6` and `HTTP/2` read correctly** — an alphanumeric abbreviation is now
  read as one Russian token (`ай пи ви шесть`, `эйч ти ти пи слэш два`) on
  every engine instead of dropping the digit or half-transliterating the
  token; a slash inside such a token is no longer mistaken for a file path.
- **Curated reading audit** — acronyms now use the letter name `эл` that the spelling fallback already produces (`HTML` → `эйч ти эм эл`, `XML` → `икс эм эл`, `SQL` → `эс кью эл`, `GRAPHQL` → `граф кью эл`), `JPG` reads `джейпег` like `JPEG`, `PNG` reads `пи эн джи` instead of the unpronounceable `пнг`, `succ` reads `сак`, and code identifiers read `hello`, `image`, and `node` exactly like prose (`хеллоу`, `имидж`, `нод`), with `node` now reading `нод`; a test now fails when two dictionaries disagree on a shared word (#282).
- **`IT_TERMS` keeps pronunciation only** — semantic translations and redundant entries are gone from the curated reading table: `function`, `string`, `array`, `object`, `repository`, `boolean`, and `refactor` now read as English words (`функшн`, `стринг`, `аррэй`, `обджект`, `репоситори`, `булин`, `рефактор`) instead of Russian translations, `method` reads `месод`, and 38 entries that only repeated the transliteration (`commit`, `index`, `docker`, `query`, …) no longer shadow it; the entries that keep an uppercase token from being spelled out (`TEST`, `DATA`, `APP`, `STRING`, …) stay, so every other reading is unchanged (#292).
- **Long all-caps words are read as words, not spelled out** — `DEVELOPER`, `LINUX`, `UBUNTU`, `JAVASCRIPT`, and `SYSTEM` now read as `девелопер`, `линукс`, `убунту`, `джаваскрипт`, `систем` instead of letter by letter, while short or vowel-poor abbreviations (`API`, `HTML`, `SQL`, `JSON`) keep their letter-by-letter readings (#290).
- **`stack`, `live`, `dry`, `run`, and `edge` read correctly in phrases** — `stack trace`, `live reload`, `dry run`, and `edge case` now read as `стэк трейс`, `лайв релоуд`, `драй ран`, `эдж кейс` from their curated single words, so the reading no longer depends on the separator between the words (#287).
- **Closing the window quits by default** — a new Settings switch «Сворачивать в трей при закрытии окна» (off by default) brings back the old behavior of keeping the app running in the tray; the tray icon now appears only while the switch is on, so its menu and clipboard actions are unavailable when closing quits.
- **English normalization handles common inflected forms** — known IT terms now compose a curated base reading with a phonetic suffix (e.g. `support` + `ing`), while raw transliteration remains the fallback for unknown forms.
- **All-caps inflected IT terms are composed, not spelled out** — an uppercase form such as `SUPPORTING` or `FEATURES` now reads by its curated stem (`саппортинг`, `фичас`) instead of letter by letter (#288).
- **Inflected forms that drop an "e" or a "y" read from their base** — `uses`/`using`/`cached`, `caches`, and `driver` now compose the curated `use`/`cache`/`drive` readings (`юзес`, `юзинг`, `кэшед`, `кэшес`, `драйвер`) instead of degrading to raw transliteration, and `species` no longer composes from `spec` (#291).

### Removed
- **Unused player hotkey setting** — `player_hotkeys` carried defaults for ten
  shortcuts that nothing consumed (the player hardcodes its three keys and
  Settings exposes no hotkey controls). The field is gone from `UIConfig`, the
  patch command and the TypeScript type; existing `config.json` files keep
  working because unknown fields are ignored on load, and the key disappears
  on the next save (#350).
- **Piper is no longer a selectable engine** — existing entries keep their
  audio and legacy labels; new narration uses TeraTTSv2, GigaEdge or Silero
  Native, each with an on-demand model bundle.

### Fixed
- **The update check finds the app release again** — the updater reads its
  manifest from GitHub's `releases/latest`, and a model bundle published as a
  normal release took that slot, so every check ended in a 404; model bundles
  are now pre-releases (#438).
- **A slash or equals sign in prose is spoken** — a branch name, a relative
  path or a formula kept its `/` or `=` and the engine dropped the character
  (`фит/квалити` → «фитквалити»); both now read «слэш» and «равно», one reading
  per sign. A commit hash no longer reads as a number with a unit (`50c6792` →
  «пять ноль си шесть семь девять два»), and `ui`/`ai`, `pnpm`/`npm`/`npx`,
  `tauri`, `md`, `qmetrics`, `width` and `changelog` gained curated readings.
- **Year words survive punctuation** — «2026 год,» / «в 2024 году.» now
  read as ordinals, a written date no longer says «года года», and
  «2020–2024 годы.» keeps its range reading instead of dropping to a cardinal.
- **Markdown tables no longer race** — a table used to reach the engine as one
  punctuation-free run, so the model rushed through it (~8.2 vowels/s
  against 4–7 in prose). Rows now read as «метка. значение; значение.» with the
  delimiter row dropped and the cells still going through number and English
  normalization; the table reads at 3.8 vowels/s.
- **GigaEdge no longer races through an unterminated chunk** — a chunk cut at
  `;` or at the character budget reached the duration model without a final
  `.`, `!` or `?`, and the model compressed the whole utterance (the same 23
  words took 4.98 s without the mark and 8.22 s with it; a 500 ms word became
  299 ms). The engine now terminates every chunk before the acoustic stage,
  keeping the appended mark out of the word ranges.
- **Silero Native reports synthesis progress** — a long run now reports each
  finished chunk, so the queue card shows «осталось ~N мин» instead of an
  open-ended stage clock.
- **A `+` in the text no longer fails the whole narration** — TeraTTS read a
  literal plus as its stress mark, so a plus between words (a diff notation, an
  expression, a version range) made the prepared text one word longer than the
  source and the run died with «word count changed during preparation». The
  pipeline now reads a surviving plus as «плюс» (keeping a dictionary stress
  mark), and a timestamp-alignment mismatch costs that sentence its highlights
  instead of the recording.
- **An engine failure no longer blames the ttsd sidecar** — the queue card showed
  «ttsd error [synthesis_failed]: Ошибка синтеза TeraTTS: …», naming a component
  the run never touched. An in-process engine (TeraTTS, Silero Native, GigaEdge)
  now stores its own sentence alone; the Python sidecar's failures keep their
  label and code.
- **Interrupted entries no longer wait forever** — an entry left `pending` or
  `processing` when the app exited mid-synthesis becomes `error` on the next launch with
  «Синтез прерван при закрытии приложения»; the message is persisted and the
  entry can be regenerated instead of showing «В очереди» with no runner (#400).
- **Neural accentuation no longer panics on Cyrillic text** — the engine
  treated a chunk's codepoint offset as a byte offset when it planned an
  accented sentence, so planning any Russian text could slice inside a letter
  and abort synthesis with «is not a char boundary»; the mapping now stays in
  characters, which also makes word highlighting land on the right character.
- **The year genitive «года» is stressed on «о»** — the RUAccent dictionary
  keeps one accent per word form and its «года» entry is the colloquial plural
  («года́»), so TeraTTSv2 read «1914 года» and «с прошлого года» with the
  stress on «а»; the adapter now corrects the form to «г+ода». The locative
  «в году́» keeps the dictionary accent and still needs context.
- **English words read the same in code and prose** — inline code and
  identifier parts used a separate per-letter transliteration, so `view`
  sounded «виев», `--force` — «форке» and `forge` — «форге» while the same
  words in prose read «вью», «форс», «фордж»; a filesystem path in backticks
  degraded into «~/.дсх/кордис.паткх.ймл» and was skipped instead of narrated.
  Both paths now resolve words through the curated English tables and the
  spelling rules, a path in inline code is read by the path normalizer, and a
  flag's dashes are silent. A new curated `ENGLISH_WORDS` table fixes everyday
  vocabulary the rules get wrong: `cleanup` → «клинап», `HEAD` → «хээд»,
  `Office` → «офис», `Session` → «сэшон», `untracked` → «антрэкед», `view` →
  «вью», `plugin` → «плагин», `turn` → «тёрн», `unavailable` →
  «анэвейлабл».
- **Pronunciation preview no longer depends on the webview's media stack** —
  the dictionary editor's preview plays its WAV in a dedicated mpv instance,
  the same player RuVox ships for narration, instead of an HTML `<audio>`
  element. A Linux system without GStreamer audio plugins can no longer lose
  the window when a preview starts (#349).
- **Word highlighting survives code blocks in HTML articles** — syntax
  highlighting rebuilt every code block from its text content, where the
  `<br>` line separators of Habr/Shiki markup contribute nothing: the block
  collapsed into one line and every later word span shifted off its offset,
  so highlighting after the first code block landed on the wrong words or
  flickered. Pre-highlighted code is now highlighted line by line with the
  `<br>` separators kept in place.
- **ESC in the quick-add dictionary keeps the preview open** — the preview's
  window-level ESC handler stayed attached while the dictionary editor was
  open over it, so dismissing the editor also cancelled the preview.
- **TeraTTSv2 English voices are selectable** — the Settings voice selector
  hardcoded the four Russian ids and hid the English styles shipped in the
  bundle; it now lists every voice of the installed manifest, with `ru_m5`
  still the default (#328).
- **TeraTTSv2 reads line-wrapped text** — a single line break inside a chunk
  was dropped by the alphabet gate, gluing the surrounding words and failing
  synthesis with a word-count error (seen on Markdown list items and
  hard-wrapped prose); unsupported whitespace now becomes a space (#325).
- **Markdown blockquote markers are not spoken** — a leading `>` survived
  normalization and TeraTTS rejected it as stray tag markup; blockquote
  markers are stripped before synthesis, while an inline comparison stays
  (#325).
- **Bare `<`/`>` are spoken instead of reaching the engine** — a comparison, a
  shell redirect or a pasted tag used to fail on TeraTTSv2 with
  `text_invalid_tags` and be silently dropped by the other engines; both
  characters now read as «меньше»/«больше» in prose, while native code blocks
  keep their delimiters.
- **A failed or cancelled regeneration keeps the previous recording** —
  regeneration deleted the stored audio before synthesizing, so a rejected text
  cost the user a good recording; the stored file is now replaced only by a
  successful synthesis, and a failure or cancel returns the entry to `ready`
  with the old audio still playable.
- **A generic type in inline code no longer fails a TeraTTS generation** — the
  inline-code phase narrates `Cow<str>` into an already-finalized region, where
  the bracket pass could not edit it, so the whole synthesis aborted with
  `text_invalid_tags`; the pipeline now reads any leftover `<`/`>` once after
  every phase, while native code blocks still keep their delimiters.

## [0.6.0] — 2026-09-05

### Added
- **User pronunciation dictionary** — a Settings «Словарь» editor (and a
  «В словарь» quick-add in the preview dialog) lets you teach RuVox any
  Latin word or token like `IPv6`: it is spoken as you write it in prose,
  code identifiers, URLs, and code blocks, overriding the built-in tables.
  The dictionary persists as a hand-editable TOML file in the config folder
  and imports/exports (merge or replace) via dialogs or drag-and-drop (#10).

### Changed
- **Piper narrates long texts without freezing the machine** — synthesis now
  runs in sentence-bounded chunks instead of one inference, so pasting long
  documents no longer risks a system-wide freeze with the Piper engine;
  paragraph breaks in the text now get a distinct silence pause (#155).
- **Piper uses less memory on long texts** — ORT's memory-pattern cache is
  disabled for the Piper session; it retained a pattern per chunk shape and
  added ~200 MB to the memory plateau during narration (#155).
- **Cancelling synthesis is explicit** — a confirmation toast appears and the
  entry gets its own `Отменено` status instead of silently returning to
  `Ожидание` while the spinner toast kept hanging (#155).
- **Code block narration is now a working setting** — the "Озвучка блоков
  кода" selector in Settings («Кратко» / «Читать полностью») drives the
  pipeline live: brief mode (new default) replaces fenced code blocks with a
  short marker sentence, full mode reads the code out; the change applies
  without restarting the app (#89).

### Removed
- **The 100 000-character input limit for the Piper engine** — chunked
  synthesis makes it redundant; long texts are now narrated with Piper just
  like with Silero (#155).
- **The inline `<!-- ruvox-code: … -->` directives** — code block narration
  is controlled solely by the Settings option (#89).
- **The dead `read_operators` config field** — it never affected synthesis;
  old configs carrying it keep parsing (#89).

### Fixed
- **Normalization no longer crashes on `===` / `!==` in the text** — two
  overlapping operator replacements queued for the same spot panicked the
  pipeline ("ошибка нормализации: Внутренняя ошибка"); shorter operators now
  skip occurrences already covered by a longer one.

## [0.5.1] — 2026-08-30

### Added
- **Linux AppImage bundles the `mpv` player** — the AppImage now works on a
  clean system without installing anything; the `.deb` keeps installing the
  system `mpv` automatically via `Depends` (#265).

## [0.5.0] — 2026-08-30 — Localization, import and export

### Added
- **Russian and English interface** — the whole UI is localized; the language
  is picked in Settings (Russian by default), and backend and engine errors
  are shown as readable localized messages instead of raw error strings (#240).
- **Import from files and web pages** — «Добавить» becomes a split button with
  «Файл…», «Файл с кодировкой…» and «По ссылке…», and dragging a .txt/.md/.html
  file or a link onto the window adds a new entry; text encoding is
  auto-detected (BOM, UTF-8, then CP1251/KOI8-R/CP866 and other Cyrillic
  encodings) with a manual override for misdetected files (#224).
- **Auto-detected source format in the preview dialog** — the format selector now defaults to «Авто», which classifies pasted text as HTML, Markdown or plain instead of always assuming Markdown; file and URL imports still preselect the format they know.
- **"Save audio as…" audio export** — the queue context menu exports an entry's audio to any folder via the native save dialog (#225).
- **WAV audio export** — «Сохранить аудио как…» gains a format chooser in the save dialog (WAV default, Ogg Opus alternative), converting an Opus recording to editable 16-bit PCM WAV on export; the cache keeps the Opus original (#252).
- **Voiceover parameters in the history** — the queue context menu gains «Параметры записи…», a read-only view of the source, engine, voice, sample rate, model and settings that produced each recording (#243).
- **Linux AppImage auto-updates** — AppImage installs now check GitHub releases in-app and self-update with signature verification; .deb and source builds get no update UI (#226).
- **Linux packages need `mpv`** — the .deb installs the player binary automatically as a dependency; AppImage users install it once via the system package manager (`sudo apt install mpv`). Bundling `mpv` into the AppImage is planned for 0.5.1 (#265).

### Changed
- **Playback speed up to 3.0× and restored on startup** — the speed limit
  rises from 2.0× to 3.0×, and the saved speech rate is applied to the player
  itself on startup, not just to the slider (#227).
- **Regeneration asks before overwriting** — «Перегенерировать аудио» now opens the normalization preview first: the old audio is deleted only after you confirm, cancelling keeps it, and «Читать сейчас» plays the fresh audio.

### Fixed
- **Silero (native) recordings are stored as Opus again** — the Opus transcode rejected the engine's 16-bit WAV, so its entries stayed as lossy-playback `.wav` fallbacks; existing `.wav` recordings are converted to `.opus` on the next launch (#254).

## [0.4.0] — 2026-08-25 — Linux packages

### Added
- **Linux packages (`.deb`, `.AppImage`)** — release artifacts for Ubuntu 24.04-class systems, built by a GitHub Actions job. The `.deb` installs via `dpkg -i`; the AppImage runs directly on systems with FUSE and via `--appimage-extract-and-run` anywhere else.
- **TTS works out of the box on Linux** — packages bundle `espeak-ng-data` and a pinned `libonnxruntime.so` (sha256-verified at build time), so Silero (native) and Piper synthesize on a clean system without system-wide ONNX Runtime; previously Silero hung silently at startup.

### Fixed
- **Linux user data moved out of XDG cache** — history and audio live in XDG data/config dirs now, so cache cleaners cannot wipe them; corrupted `config.json` writes recover from `.bak` (#222).

## [0.3.1] — 2026-08-20

### Added
- **Update checks are logged** — both the background check and "Проверить обновления" in Settings now write their outcome (up to date / update available / failure reason) to the diagnostic log file (#207).

## [0.3.0] — 2026-08-19 — Windows support

### Added
- **"Silero (native)" engine** — a third TTS engine: Silero v5 runs in-process on ONNX Runtime (the `silero-native/` crate), no Python sidecar. The model bundle (~230 MB) downloads on demand from GitHub Releases with sha256 verification; full parity with the Python version (auto stress marks, homographs, ё). The Python Silero build remains as a fallback.
- **Windows 10 22H2+ / 11 (x86_64) support** — NSIS installer with an embedded WebView2 bootstrapper; bundled mpv, ONNX Runtime and the VC++ CRT are provisioned at build time (pinned resources, sha256-verified).
- **Auto-updates** — `tauri-plugin-updater`: checks from Settings and in the background, signed updates (private key in GitHub Secrets), manifest via `latest.json` from GitHub Releases.
- **Release pipeline** — pushing a `v*` tag runs a GitHub Actions job: builds on `windows-latest`, signs the updater artifacts, publishes a draft release with the installer and `latest.json`.

### Changed
- **Default engine is now "Silero (native)"** (aidar voice, 24000 Hz) instead of Piper. Existing configs are untouched: new defaults apply only to keys missing from `config.json`; if the model bundle is not downloaded, the app still starts on Piper and offers to download the bundle in Settings.

## [0.2.0] — 2026-04-20 — RuVox 2 rewrite

Full migration from PyQt6 + Python single-process to Tauri 2 + Rust + Python subprocess. Goal: keep the 0.1.x feature set, decouple UI ↔ TTS, and move the normalization pipeline to typed Rust with golden tests.

### Added
- **Tauri 2 shell** — native webview, no Python on the main thread.
- **React 18 + Mantine 8 UI** — functional components, CSS Modules, typed IPC.
- **Rust pipeline** — port of all normalizers (Number, English, Abbreviations, Code, URL, Symbol, CodeBlock) from `legacy/src/ruvox/tts_pipeline/` to Rust, verified by golden tests against legacy.
- **ttsd subprocess** — Silero TTS isolated in `ttsd/`, talking to the Rust backend over a stdin/stdout JSON protocol.
- **Storage service** — typed JSON history with separate timestamp files.
- **Preview dialog** (FF 1.1) — preview of the normalized text before synthesis for long inputs.
- **Edit mode** (FF 1.2) — edit text right in the viewer, persisting `edited_text` on the entry and using it on re-synthesis.
- **Word highlighting** — synchronized highlighting of the spoken word in markdown mode via `data-orig-start/end` attributes and binary search over WordTimestamp.
- **Mermaid rendering** — diagrams rendered with mermaid.js in the UI, click-to-zoom via Mantine Modal; replaced with a marker for TTS.
- **HTML format support** — dedicated render mode with sanitization (DOMPurify).
- **Settings dialog** — centralized settings (speaker, rate, hotkeys, cache).
- **Notifications** — `@mantine/notifications` for user-facing messages (TTS errors, edit saving, etc.).
- **Tray menu** — Read Now / Read Later / Open Settings.
- **Nix flake** — `nix build .#ruvox` builds the production binary with bundled `ttsd` and `mpv`.

### Changed
- **UI framework:** PyQt6 → React 18 + Mantine 8.
- **Main process:** Python + PyQt6 QApplication → Rust + Tauri 2 + webview.
- **Pipeline:** Python (moving target, slow tests) → Rust (typed, golden tests, ~10x faster).
- **TTS:** embedded Python in the UI process → `ttsd` subprocess with a JSON protocol (the UI survives a model warmup crash).
- **Player:** `python-mpv` → `tauri-plugin-mpv` (mpv process managed over IPC, scaletempo2 preserved).
- **Hotkeys:** `dasbus` + PyGObject → `@mantine/hooks::useHotkeys` (in-app) + Tauri global shortcuts (system-wide).
- **Storage:** SQLite layer via SQLAlchemy → JSON files with typed schemas in Rust.

### Removed
- `legacy/` — the old PyQt6 implementation temporarily kept as a reference; to be removed once feature parity is confirmed.

### Fixed
- TTS subprocess crash on startup (SIGSEGV in BERT TorchScript on homographs): `torch` is now imported at module level before spawning the worker thread.
- Word-highlighting listener leak on rapid entry switching: added an `editMode` guard in the subscribe effect; listeners are re-subscribed when leaving edit mode (not a blocker; follow-up — migrate to the canonical `Promise<UnlistenFn>[]` pattern as in `Player.tsx`).

### Developer notes
- All commands run inside `nix-shell` or `nix develop`.
- Rust edition 2021, `tracing` for logs, `thiserror` for domain errors, `anyhow` only at boundaries.
- TypeScript `strict: true`, no `React.FC`, CSS Modules (no `sx`/emotion/createStyles).
- Commit format: `<type>(<module>): <desc>`, `type ∈ {feat, fix, chore, refactor, docs, test, build}`. No emoji in code or commits.

## [0.1.x] — Legacy PyQt6

The PyQt6 implementation, original stack: Python 3.11 + PyQt6 + PyQt6-WebEngine + Silero TTS + python-mpv + dasbus. Kept in `legacy/` as a reference; removed once RuVox 2 reaches feature parity.
