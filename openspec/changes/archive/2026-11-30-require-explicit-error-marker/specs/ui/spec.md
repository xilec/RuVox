## ADDED Requirements

### Requirement: Explicit error wording on queue cards

Every user-visible failure message rendered on a queue card SHALL name the failure in localized words; colour, borders and the absence of a status badge MUST NOT be the only indications that something went wrong. A hard error with a stored reason SHALL use the «Ошибка синтеза: <reason>» form, a hard error without a stored reason SHALL use the generic «Ошибка синтеза» form, and a failed regeneration on a playable entry SHALL use the localized «не удалась» form. The wording MUST be present in the message text itself, independently of the card treatment and of any toast.

#### Scenario: Hard error names the failure

- GIVEN an entry with status `error` and a stored reason
- WHEN its card is rendered
- THEN the message text contains the localized «Ошибка синтеза» prefix before the reason

#### Scenario: Reason-less error still names the failure

- GIVEN an entry with status `error` and no stored reason
- WHEN its card is rendered
- THEN the message text is the localized generic «Ошибка синтеза» and is not empty

#### Scenario: Failed regeneration names the failure

- GIVEN a playable entry whose last regeneration failed
- WHEN its card is rendered
- THEN the amber note text contains the localized wording that the regeneration «не удалась»
