## ADDED Requirements

### Requirement: Text readability probe

The shared engine contract SHALL expose
`StreamingEngine::text_readability(&self, text: &str) -> TextReadability`, with
`TextReadability` defined in `tts-contract` as one of:

- `Readable` — the text frontend reads every character of the probe string;
- `Unreadable { character, char_index }` — the first character the frontend
  would silently drop, with its zero-based character index in the probe string;
- `Unknown` — the engine has no alphabet the contract can express.

The default implementation SHALL answer `Unknown`, so an engine without a model
alphabet (Piper: the eSpeak frontend) needs no implementation and the
conformance suite compiles unchanged.

An engine whose frontend filters against a model alphabet SHALL derive the
answer from its own table — Silero Native's bundle `frontend.json` symbol tail,
TeraTTS's indexer, GigaEdge's voice `supported_characters` — and never from a
copy of that table maintained elsewhere.

The probe SHALL mirror the frontend's own normalization (case folding, NFKD
where the frontend applies it, whitespace handling, stress and `^` markers), so
a string the frontend reads is never reported unreadable. It SHALL NOT report
whitespace: paragraph breaks belong to the chunker and every frontend
normalizes whitespace itself. It SHALL NOT start a model load — an engine
answers only when it is loaded, and the command layer maps a missing engine to
`Unknown`.

#### Scenario: The probe names the first dropped character

- GIVEN a loaded Silero Native engine whose symbol tail lacks `|`
- WHEN `text_readability("привет | мир")` is called
- THEN the result is `Unreadable { character: '|', char_index: <index of the pipe> }`

#### Scenario: A readable string is not reported

- GIVEN a loaded Silero Native engine
- WHEN `text_readability("Привет, мир!")` is called
- THEN the result is `Readable` (the frontend case-folds before filtering)

#### Scenario: An engine without an alphabet answers unknown

- GIVEN a Piper engine
- WHEN `text_readability` is called for any string
- THEN the result is `Unknown`

### Requirement: Single-quote folding follows the engine profile

`TextProfile` SHALL carry `single_quote: SingleQuote` (`Keep` or
`FoldToDouble`). With `FoldToDouble` the normalization pipeline SHALL rewrite a
straight single quote — both a typed `'` and the typographic `‘`/`’` — to `"`,
so an engine whose text stage handles the double quote but has no reading for
the single one receives a character it reads instead of silently dropping it.
`Keep` leaves the quote untouched. GigaEdge's profile SHALL set `FoldToDouble`
(its model alphabet has no `'`); every other engine profile SHALL keep the
quote.

#### Scenario: GigaEdge receives the double quote

- GIVEN the GigaEdge text profile
- WHEN the pipeline normalizes `'цитата'`
- THEN the text handed to the engine is `"цитата"`
- AND the readability probe does not report the quotes

#### Scenario: Other engines keep the quote

- GIVEN the Silero or TeraTTS text profile
- WHEN the pipeline normalizes `'цитата'`
- THEN the text still contains `'`
