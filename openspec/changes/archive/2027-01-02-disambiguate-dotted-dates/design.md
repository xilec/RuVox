## Context

`parse_date` runs before the plain-number parser and treats a dotted triples
with a two-digit last group as `DD.MM.YY` (year = 2000 + YY). A semantic
version has the same shape, and the date parser stops after three groups
without checking what follows, so `7.3.11.2` or `7.3.11-rc1` is also claimed
as a date. Shape alone cannot tell the two apart: `7.3.11` is a valid date
and a valid version.

## Decisions

### D1. Only the dotted two-digit-year triple is marker-sensitive

The ambiguity exists only for a dot-separated `DD.MM.YY` triple: versions use
dots, and a date with a four-digit year group (`DD.MM.YYYY`, `YYYY.MM.DD`) or
a dash/slash separator has no version twin. Four-digit-year dotted triples
and dash/slash dates keep the current date reading; the marker classifier is
consulted only for a valid `DD.MM.YY` dotted shape.

### D2. Markers are local, clause-bounded and weighted by kind

The classifier scans up to four words on each side of the triple using the
numeric layer's neighbour scan, stopping at a sentence/paragraph boundary or
at a comma/semicolon. Date markers: forms of «дата»/«число», year words
(«год», «года», «году», «годы», «годов», «г.»), date prepositions («от»,
«до», «с», «со», «по», «на», «в», «во», «за», «из», «около», «после»,
«при», «о», «об», «к», «ко», «между»), and the English counterparts. Version
markers:
forms of «версия», «ядро», «Linux»/«линукс», «kernel», «билд»/«build»,
«сборка», «пакет», «прошивка», «драйвер», «модуль», version labels
(«LTS», «rc», «beta», «alpha», «stable», «preview», «canary»), and the weak
noun «обновление»/«update». The suffix word table shared with the reader also
flags which suffixes double as standalone labels; «release» and «dev» are
suffix-only, so "the release landed on 12.05.24" stays a date sentence.

- Any version noun prevents the date reading, even next to a date preposition
  («обновление до 7.3.11»).
- A date noun beats the weak version noun («Дата обновления: 15.01.24» reads
  as a date).
- Opposing noun-level markers («дата» with «ядро») conflict and fall back to
  the neutral reading, as does a triple with no markers at all.
- A lone date preposition is enough for the date reading («Отчёт от 15.01.24»).

### D3. The neutral fallback is the existing dotted version reading

A triple that failed the date classification is left to the plain-number
parser, so its groups read as number words joined by «точка». No new
pronunciation register is introduced; «семь точка три точка одиннадцать» is
already what the version requirement specifies and is audibly distinct from
a calendar date.

### D4. A date must be a whole token

`parse_date` rejects a candidate when the character after the third group
starts another dot group (`.` + alphanumeric or underscore), a known
pre-release suffix (`version_suffix_at`), or another alphanumeric/underscore
continuation. That keeps `7.3.11.2`, `7.3.11.rc1` and `7.3.11-rc1` on the
version path while leaving sentence-final periods, spaced words
(`7.3.11 года`) and a glued Russian year word (`31.12.2024г.`) intact.

## Risks / Trade-offs

- [Bare two-digit-year dates] A dotted `15.01.24` with no date marker now
  reads as a version rather than a date. This is the agreed default: the
  shape is ambiguous, and the neutral reading never invents a wrong year.
- [Lexical marker lists] Unlisted wording falls back to the neutral reading,
  which is safe for a version but can lose a date. The lists stay short and
  live in one module so adding a term is a local change.
- [Preposition-only dates] «до 7.3.11» without a version noun still reads as a
  date because a date preposition is a marker; adding «версия»/«ядро» or a
  version label changes it to the neutral reading.
- [Number noun] Forms of «число» can appear in a math sentence; the marker
  only matters for a dotted `DD.MM.YY` triple, where a math context is rare.
