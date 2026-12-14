## Why

The path regex treats any token that starts with `~` as a filesystem path
(`[~/][a-zA-Z0-9_./\-]+`). A fraction with a glued approximation prefix matches
it: `~1/2` is claimed as a path before the numeric layer runs, so the fraction
reader never sees the span and the text reads «~ один слэш два» instead of
«около одной второй» (#469).

A tilde is a home directory only as `~/`. Any other `~`-rooted token is not a
POSIX path, and in prose it is usually an approximation sign.

## What Changes

- The path regex accepts a tilde only as `~/` (or `~\` on Windows), so `~1/2`
  reaches the numeric layer and reads «около одной второй».
- `~/.config/settings.json` and other home paths keep their reading.

## Non-goals

- `~user/path` (a named home directory) stops matching the path regex; it is
  rare in prose, and the same text previously read as a path with a literal `~`
  segment, which is not a better outcome.

## Capabilities

- `text-pipeline` (modified): the `URLs, emails, IP addresses, and file paths`
  requirement states that a tilde starts a path only as a home directory.

## Impact

- `tts-normalize` only: the path regex and one corpus case.
- Closes the fraction half of #469.
