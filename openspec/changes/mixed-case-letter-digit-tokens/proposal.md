## Why

A pasted article with `Qwen4 35B A3B UD-IQ4_XS` failed to preview on GigaEdge:
the unreadable-character card reported `Q` (`U+0051`) at char index 169 of the
normalized text, and `Qwen4` was the only Latin left in the whole output
([#450](https://github.com/xilec/RuVox/issues/450)).

The token matches no owner:

- `re_english_words` needs a word boundary, and a digit is a word character, so
  no boundary falls between `Qwen` and `4`;
- `re_mixed_alnum` requires the whole letter run to be one case, and `Qwen4` is
  neither all-lowercase nor all-uppercase;
- `re_pascal` and the alphanumeric-abbreviation phase end on a word boundary,
  so a trailing digit run disqualifies the token there too.

So the token reaches the engine as Latin. Any engine that gates on its alphabet
stops at the first such character and blocks the whole document, and an engine
without a gate silently drops it, which loses the name and the version.

## What Changes

- The identifier phase claims a Latin token whose letter run mixes letter cases
  and ends with a digit run (`Qwen4`, `Web3`, `Kimi2`, `getUserData2`,
  `ChatGPT4`), plus an all-caps run followed by digits and a lower-case tail
  (`GPT4o`). The token is read by the identifier chain: its parts plus the
  digit run as numerals.
- A dot between two digit runs inside that suffix keeps its version reading, so
  `Qwen2.5` reads «квен два точка пять».
- On a profile that routes Latin `Native`, these tokens stay verbatim and are
  annotated as code-identifier spans, exactly like `p95`.
- Regression coverage: unit cases for every shape and one golden fixture under
  `tests/fixtures/pipeline/silero/`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the "Letter-digit tokens" requirement gains an ownership rule
  for mixed-case letter runs with a digit suffix and the dotted-suffix reading.

## Impact

- `tts-normalize/src/pipeline/mod.rs`: two owner patterns
  (`re_mixed_case_alnum`, `re_alnum_tail`), wired into the identifier phase and
  into `find_identifier_ranges` so the native route annotates them.
- `tts-normalize/src/pipeline/normalizers/code.rs`: `split_camel_case` keeps a
  dotted digit run in one part, so `read_mixed_part` reads its «точка».
- `tts-normalize/src/pipeline/tests.rs`: two tests, one per route.
- `src-tauri/tests/fixtures/pipeline/silero/mixed_case_letter_digits.*`: the
  golden fixture, pinned to the narrated Silero profile because a Latin-native
  profile keeps the tokens.
- No API, profile, engine or UI change.

## Non-goals

- Changing the readings the letter-digit rule already owns: `p95`, `v2`,
  `sha256`, `mp3`, `H264`, `IPv6` and `GWEN4` keep their current text.
- Tokens whose digit run is followed by an upper-case tail or by another
  separator (`Qwen4X`, `Qwen_4`): no engine-visible report has asked for them,
  and the identifier and snake/kebab phases already own the separated forms.
- Reading the letters of an all-caps run by their names when the run is a word
  (`GWEN4` keeps «джи дабл ю и эн четыре» rather than a guessed word reading).
