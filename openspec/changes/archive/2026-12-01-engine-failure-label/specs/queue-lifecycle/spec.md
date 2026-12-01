## MODIFIED Requirements

### Requirement: Persisted failure reason

The system SHALL persist the latest synthesis failure reason in the entry's
`error_message` field exactly as the engine or pipeline reported it — no
parsing, translation, truncation or classification — and SHALL keep the field
`null` for entries whose last synthesis succeeded. Because the field lives in
the entry history, it SHALL survive an application restart; no transient
event is required to recover it. A regeneration attempt SHALL clear
`error_message` when it starts, so the UI can distinguish an in-flight retry
from the failure it replaces. A failed regeneration SHALL store the failure
reason while keeping the previous recording playable (see the Entry status
lifecycle requirement).

The reason SHALL be the text the failing component reported about itself. An
in-process engine builds a user-facing sentence that names it ("Ошибка синтеза
TeraTTS: …"), so no transport label SHALL be attached to it: the
`ttsd error [code]:` prefix belongs to the Python sidecar's wire payload and
would name a component the run never touched. A failure of the sidecar itself
SHALL keep that label and code, since its payload carries them and the code
distinguishes a missing voice from a crash.

#### Scenario: failure reason survives a restart

- GIVEN an entry whose synthesis failed with the engine message
  "модель не загружена"
- WHEN the application restarts and loads the queue
- THEN the entry still carries status `error` and `error_message`
  "модель не загружена"

#### Scenario: starting a regeneration clears the stored reason

- GIVEN an entry with status `error` or `ready` and `error_message` set
- WHEN `regenerate_entry` is invoked
- THEN the entry moves to `pending` with `error_message: null` and emits
  `entry_updated`

#### Scenario: a successful regeneration leaves no failure reason

- GIVEN an entry whose failed regeneration is retried
- WHEN the fresh synthesis reaches `ready`
- THEN `error_message` is `null`

#### Scenario: an in-process engine's failure carries no sidecar label

- GIVEN an in-process engine fails with "Ошибка синтеза TeraTTS: word count
  changed during preparation"
- WHEN the failure is stored in the entry
- THEN `error_message` is exactly "Ошибка синтеза TeraTTS: word count changed
  during preparation", without a `ttsd error [synthesis_failed]:` prefix

#### Scenario: a sidecar failure keeps its label and code

- GIVEN the `ttsd` sidecar fails with code `voice_not_installed` and message
  "voice xenia missing"
- WHEN the failure is stored in the entry
- THEN `error_message` is "ttsd error [voice_not_installed]: voice xenia
  missing", so the code survives for the UI
