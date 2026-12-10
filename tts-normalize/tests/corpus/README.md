# Number, ordinal and date corpus

Phase E of epic #343: the evaluation harness that phases B and C are measured
against. One TOML file per category; the file stem is the category name.

## Case schema

```toml
[[case]]
id = "dates/iso-release"          # unique across the whole corpus
subcategory = "iso"               # coverage bucket inside the category
status = "locked"                 # `locked` or `target`
input = "Релиз 2024-12-31"
expected = "Релиз тридцать первое декабря две тысячи двадцать четвёртого года"
note = "optional: why this reading, or which ambiguity it pins"
```

`expected` is the full normalized text under the default Russian engine profile
(`silero-native`), not just the number fragment, so a case also pins that the
surrounding words and punctuation survive.

## Statuses

- `locked` — the pipeline already reads the case correctly. The
  `corpus_locked_matches_current_behavior` test fails when one of these drifts,
  which is the regression guard for phases B and C.
- `target` — the natural reading a later epic wants. The `corpus_target_rate`
  test is `#[ignore]`d so a known gap does not turn CI red before the
  implementation lands; the same test is the yardstick for comparing branches.

When the winning implementation lands, the target cases it covers flip to
`locked` and stay in the corpus as regression guards. All phase B/C targets
have landed and flipped; the status and the harness stay for the next epic.

## Reading policy

Natural spoken Russian is the reference, not a word-by-word transliteration.

- Years are ordinals: "в 2024 году" → "в две тысячи двадцать четвёртом году".
  Years 1900–1999 drop the leading "одна" but keep "тысяча": "с 1999 года" →
  "с тысяча девятьсот девяносто девятого года". A lone scale word drops
  "одна/один": "1000 рублей" → "тысяча рублей", "1 000 000" → "миллион",
  "1 млн" → "миллион".
- Dates: the day is a neuter ordinal, the year a genitive ordinal. A date used
  as a label reads nominative ("Релиз 2024-12-31"); after "от"/"до" it takes
  the genitive, after "с … по …" the genitive/accusative pair.
- Decades and centuries are ordinals: "в 1990-х" → "в девяностых",
  "в XX веке" → "в двадцатом веке".
- Ordinal suffixes (`-й`, `-я`, `-е`, `-го`, `-му`, `-м`, `-ми`, `-ю`, and the
  plural `-х`) carry gender, number and case: "5-й этаж" → "пятый этаж".
  `N-х` is ambiguous: the cardinal genitive is the default ("из 2-х частей" →
  "из двух частей", "в 2-х шагах" → "в двух шагах"); the ordinal plural
  reading applies only to rank/class-like heads ("в 5-х классах" → "в пятых
  классах"). Where context is ambiguous, the per-case note is authoritative.
- Cardinal numerals agree with the head noun in gender and number: "42 книги" →
  "сорок две книги", "1 рубль" → "один рубль".
- Bare decimals keep the technical register ("3.14" → "три точка четырнадцать",
  "99.9%" → "девяносто девять точка девять процентов"); a decimal with a
  physical unit reads naturally ("1,5 кг" → "полтора килограмма", "2,5 км" →
  "два с половиной километра"), and other fractions read "N целых M
  десятых/сотых".
- Ranges read "от … до …" with both bounds in the genitive ("5–10 кг" →
  "от пяти до десяти килограммов"). A year range followed by "годы"/"гг."
  reads "с … по … год". A hyphen between adjacent counts (they differ by one)
  followed by a counted noun keeps the hyphenated reading ("2-3 раза" →
  "два-три раза", "5-6 страниц" → "пять-шесть страниц"); wider spans read
  "от … до …" ("5–10 минут").
- Phones are read in groups ("+7 999 123-45-67" → "плюс семь девятьсот
  девяносто девять сто двадцать три сорок пять шестьдесят семь"); IDs, ИНН
  and article numbers are read digit by digit; reference numbers (№, стр.,
  табл.) are read as numbers, and a chapter reference as an ordinal.
- Currency and unit symbols are read as words with the correct case and number
  ("5$" → "пять долларов", "1 %" → "один процент", "50 коп." → "пятьдесят
  копеек").

## Running

```bash
# Locked regression guard (runs in CI with the rest of the crate tests).
cargo test --manifest-path tts-normalize/Cargo.toml --test corpus

# Full yardstick with the per-category pass rate.
cargo test --manifest-path tts-normalize/Cargo.toml --test corpus -- --ignored --nocapture corpus_target_rate

# Runtime side: a fixed sample assembled from the corpus (256 KB by default,
# overridable for the branch comparison; the ratio is what matters).
RUVOX_CORPUS_SAMPLE_BYTES=1000000 cargo test --manifest-path tts-normalize/Cargo.toml \
  --test corpus -- --nocapture corpus_runtime_within_budget
```

## Coverage review

The corpus is reviewed for coverage and naturalness before merge: every
category has cases in several buckets, no bucket dominates, and every
`expected` string is what a Russian speaker would actually say. Most inputs are
realistic phrases with context words; a minority are bare tokens kept for
format coverage. Add a case when a real text exposes a reading the corpus
misses.

## Legacy and robustness cases

Some `locked` cases pin behavior that is intentionally not natural speech:

- Markdown list markers ("1. Первый пункт" → "первое:Первый пункт") follow the
  `text-pipeline` spec.
- An invalid clock time ("В 25:00 встреча" → "В двадцать пять:ноль встреча")
  pins the documented fall-through to the number phase, not a desired reading.

## Relationship to the golden fixtures

The app-level pipeline gate in `src-tauri/tests/` keeps its own goldens under
`src-tauri/tests/fixtures/pipeline/`; a few of them overlap with this corpus
(`ip_address`, `percentage_int`, `percentage_decimal`, `date_iso`,
`range_years`). For numbers, ordinals and dates this corpus is the authoritative
yardstick of the epic; when a change touches an overlapping reading, update both
suites in the same commit so they cannot drift.
