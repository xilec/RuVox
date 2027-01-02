## Why

A Linux kernel version like `7.3.11` was narrated as «7 марта 2011 года»:
the numeric span layer parses a date before it parses a version, and it
accepts any dotted triple whose first two groups fit a day and month and
whose last group has two digits as a `DD.MM.YY` date. The shape is genuinely
ambiguous with a semantic version, and the same parser also claims the first
three groups of a longer dotted token (`7.3.11.2`, `7.3.11-rc1`).

## What Changes

- A dotted `DD.MM.YY` triple SHALL be read as a calendar date only when a
  date marker is present in the surrounding clause and no strong version marker is
  present; otherwise it reads through the neutral dotted-version path
  (`7.3.11` → «семь точка три точка одиннадцать»).
- Dotted triples with a four-digit year group (`DD.MM.YYYY`, `YYYY.MM.DD`)
  SHALL keep reading as dates without markers.
- A date claim SHALL cover the whole dotted token: a triple followed by
  another dot group, a pre-release suffix (`-rc1`) or another alphanumeric
  continuation SHALL NOT be a date, while a glued Russian year word
  (`31.12.2024г.`) stays part of the date.
- Regression coverage: numeric unit tests, corpus cases, spec scenarios and
  a full-source normalization audit.

## Non-goals

- Changing dash- or slash-separated dates: they do not collide with a
  semantic version.
- Changing the spoken form of a version or the English-context rules.
- Adding a user-facing setting or a dictionary override for dotted
  triples.
