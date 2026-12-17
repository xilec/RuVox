## Context

After `1а` was claimed by the mixed-token phase, the full-source audit still
found three classes of characters in the GigaEdge narrated text: accented Latin
words, a standalone `%`, and digits after a Cyrillic name hyphen. Each has a
different owner: the English word scan, the leftover-symbol pass, and the
numeric scanner's hyphen guard. Fixing them together closes the audit without
changing profiles or engine alphabets.

## Goals / Non-Goals

**Goals**

- No Latin letter, ASCII digit or out-of-alphabet character remains in the
  GigaEdge narrated output of the report source.
- Native profiles keep their original text: accented Latin stays as written and
  a native-units profile keeps `%`.
- The existing identifier rules for Latin prefixes (`UTF-8`, `GLM-5`) stay
  intact.

**Non-Goals**

- Covering other alphabetic scripts or adding a pronunciation table for Latin
  words.
- Changing how TeraTTS reads Latin natively.

## Decisions

### D1. Fold diacritics in the English word phase, not globally

`re_english_words` becomes `\b([\p{Latin}][\p{Latin}\p{M}]*)\b`, so precomposed and decomposed `Société` / `Lourenço` are whole words instead of ASCII fragments. The narrated path composes the input with NFC first, then folds each character with NFKD + compatibility recursion (`é` → `e`, `ç` → `c`, `ǆ` → `dz`, `ﬁ` → `fi`) and maps common non-decomposing letters/ligatures (`æ`, `œ`, `ß`, `ø`, `ł`, `đ`, `ð`, `þ`, `ħ`, `ı`, `ŋ`, `ŧ`, `ſ`). Marks attached to a foldable base are dropped (including lowercase `İ` → `i` + combining dot); non-Latin characters and their marks are left untouched, so a Cyrillic `й` is not reduced to `и`. The scan must not be a global replacement because the `Native` route has to preserve the original spelling and mark the word `ProseLatin`.
`transliterate_simple` also walks characters instead of bytes so a remaining non-ASCII character cannot be corrupted.

### D2. Percent follows the units route

A bare `%` is not attached to a number, so the numeric layer does not claim it.
The leftover-symbol pass gains a `read_percent` flag derived from
`profile.units == Units::Expanded`: with expanded units it treats `%` as
readable and returns the existing symbol reading «процент»; with native units
it leaves the sign. This preserves the existing native-profile scenario for
`12.5%` while covering headings such as `% домохозяйств`.

### D3. A Cyrillic letter before a hyphen does not make an identifier

`digit_start_allowed` blocks a digit after a hyphen when the character before
the hyphen is alphabetic, because Latin `UTF-8` and `GLM-5` belong to the
identifier phase. No identifier phase claims a Cyrillic-prefixed hyphen, so the
guard now rejects only ASCII-letter/underscore prefixes and allows Cyrillic
ones. The numeric layer then reads `1882` as a year/cardinal; the hyphen stays
in the text, which GigaEdge can render.

### D4. Accented Latin alphanumeric tokens get their own scan

`re_mixed_alnum` stays the ASCII/case-rule owner, so camelCase identifiers still belong to the identifier phase. `re_accented_alnum` matches any Latin word+digit or digit+Latin-word shape (including a capitalized word before digits), and the caller keeps only matches that are not all-ASCII. `mixed_alnum_reading` now passes through runs only when every character is Cyrillic (`is_cyrillic`), and routes non-ASCII Latin runs to `english_word_reading`; the previous `!run.is_ascii()` branch would have passed accented Latin through raw. On the `Native` route the same non-ASCII matches are recorded as `CodeIdentifier`, matching the ASCII mixed-token annotation, so TeraTTS sends them through its native-English segment path.


## Risks / Trade-offs

- [Reading quality] `Société` folds to `societe` and uses the existing English
  transliteration rules («сосит»); the goal is a readable Cyrillic word and
  removal of Latin, not French phonology.
- [Coverage of accents] NFD covers precomposed accents; non-decomposing letters
  need the explicit table. An unknown Latin letter remains for the engine rather
  than being silently dropped.
- [More dependencies] `unicode-normalization` becomes a direct dependency of
  `tts-normalize`; the workspace already uses it in `teratts`.

## Migration Plan

No migration. The behavior is profile-driven and existing profile contracts are
unchanged.
