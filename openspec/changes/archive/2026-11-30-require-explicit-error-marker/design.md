## Context

After badge removal the queue card's status cue is its red/amber treatment and
the message text. The spec described each message shape separately; an
invariant tying them together was missing.

## Goals / Non-Goals

**Goals:** state one rule that every visible failure message names the failure
in words, with scenarios covering hard errors, reason-less errors and failed
regenerations.

**Non-Goals:** changing strings or rendering.

## Decisions

**Add a separate ADDED requirement in `ui`.**
A standalone requirement keeps the invariant easy to find and avoids
duplicating the full failure-requirement block. It complements, rather than
rewrites, the existing message definition.

*Alternatives considered:* folding the sentence into the long failure
requirement (rejected — hides a cross-cutting rule in prose); adding the rule
only to `queue-lifecycle` (rejected — message wording belongs to `ui`).

## Risks / Trade-offs

- [The wording rule may be read as requiring the literal word «Ошибка»] →
  the requirement explicitly allows any localized wording that names the
  failure, including «не удалась» for regenerations.

## Migration Plan

Spec-only; none.

## Open Questions

(none)
