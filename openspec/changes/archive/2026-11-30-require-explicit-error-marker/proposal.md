## Why

Queue cards no longer carry a status badge for failures, so the visible text
must carry the meaning on its own. The existing requirement describes the
message shapes but never states the invariant that every failure message must
explicitly say it is a failure; colour or a missing badge must not be the only
cue.

## What Changes

- Add an explicit rule to the `ui` spec: every user-visible failure message on
  a queue card SHALL name the failure in localized words — the «Ошибка
  синтеза» prefix, the generic «Ошибка синтеза» for reason-less errors, or the
  «не удалась» wording for a failed regeneration.
- Pin the rule with scenarios for all three message shapes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: a new requirement defines the explicit-error-wording invariant for
  queue card messages.

## Impact

- Spec-only change: `openspec/specs/ui/spec.md`.
- No code, i18n or test changes — the current catalogs and cards already
  satisfy the rule; this change makes it normative.

## Non-goals

- Changing any UI string, colour or failure presentation.
- Extending the rule to toasts or the viewer header.
