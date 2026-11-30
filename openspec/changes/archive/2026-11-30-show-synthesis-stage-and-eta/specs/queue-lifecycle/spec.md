## MODIFIED Requirements

### Requirement: Queue list rendering

The system SHALL display all entries in the left navbar, sorted by
`created_at` descending (newest first). For each entry the list SHALL show the
entry title — the stored `title`, or the title derived from `original_text`
when the stored value is `null` — as a single line with an ellipsis when it
does not fit, and the full title in the native tooltip; the 60-character
preview of `original_text` SHALL NOT be used as the card identity anymore. The
card SHALL show a color-coded status badge with a Russian label only for
`Готово` / `Играет` / `Отменено`, and the duration formatted as `M:SS` once
`duration_sec` is available. A `pending` or `processing` card SHALL omit the
badge: its stage line already states the status. An `error` card SHALL omit the
badge: its red failure block states the status, using the stored reason or a
localized generic message when no reason was persisted. The list SHALL update
live from `entry_updated` and `entry_removed` events without a full reload.
When the queue is empty the system SHALL show the hint "Скопируйте текст и
нажмите Add".

A `processing` entry SHALL additionally show an indeterminate progress line and
a stage line carrying the current stage name, the elapsed time and — once the
backend has measured the stage — the remaining-time estimate. The stage name
SHALL be «Синтез…» while the engine produces audio and «Сохранение…» while the
command encodes the staged WAV to Opus, and the estimate SHALL read
«осталось ~N мин» with `N` whole minutes, rounded from the backend's `eta_sec`
and never below one, appended after ` · ` (for example «Сохранение… 1:07 ·
осталось ~12 мин»). Until the stage has a measurement the line SHALL carry the
stage name and the elapsed time only (for example «Синтез… 0:42»), and the line
SHALL NOT show a percentage. A `pending` entry SHALL show «В очереди». The
elapsed time SHALL be counted from the moment the frontend observed the entry
become `processing`, and the progress line SHALL disappear when the entry
reaches any other status. Because the persisted entry carries no start
timestamp, the elapsed time SHALL start over after an application restart, and
the stage SHALL start from «Синтез…» without an estimate.

#### Scenario: Entries sorted newest first

- GIVEN entries with different `created_at` timestamps
- WHEN the queue is rendered
- THEN entries appear sorted by `created_at` descending

#### Scenario: Card shows the title, not the text slice

- GIVEN an entry with `original_text` longer than 60 characters and a stored `title`
- WHEN its card is rendered
- THEN the card shows the title on one line with an ellipsis when truncated,
  the full title is exposed as the tooltip, and the 60-character preview of
  `original_text` is not shown

#### Scenario: Legacy card shows the derived title

- GIVEN an entry with `title: null` whose first line is `## Установка`
- WHEN its card is rendered
- THEN the card shows `Установка`

#### Scenario: Live status update

- GIVEN an entry whose card shows the synthesis stage line for `Обработка`
- WHEN an `entry_updated` event arrives with status `ready`
- THEN the stage line is replaced by a `Готово` badge and the duration appears
  without reloading the list

#### Scenario: Processing row shows elapsed time

- GIVEN an entry with status `processing`
- WHEN its card has been rendered for 42 seconds
- THEN the card shows «Синтез… 0:42» and the indeterminate progress line

#### Scenario: Pending row shows no timer

- GIVEN an entry with status `pending`
- WHEN its card is rendered
- THEN the card shows «В очереди» and no elapsed-time text

#### Scenario: Active cards omit the status badge

- GIVEN entries with status `pending` and `processing`
- WHEN their cards are rendered
- THEN neither card shows a status badge, and the stage line carries the status

#### Scenario: Error card omits the status badge

- GIVEN an entry whose synthesis failed, with or without a stored reason
- WHEN its card is rendered
- THEN the card is red, shows the failure text and no status badge

#### Scenario: Error without a stored reason shows a generic message

- GIVEN an entry with status `error` and `error_message` `null`
- WHEN its card is rendered
- THEN the card shows the localized generic failure message and «Повторить»

#### Scenario: Terminal status removes the progress line

- GIVEN a card showing the elapsed time for a `processing` entry
- WHEN `entry_updated` reports `ready`, `error` or `cancelled` for that entry
- THEN the progress line and the elapsed-time text disappear and the
  one-second interval stops; `Готово` and `Отменено` cards gain a badge, an
  `error` card does not

#### Scenario: Restart restarts the elapsed time

- GIVEN an entry that was `processing` when the application restarted
- WHEN the queue loads and renders its card
- THEN the elapsed time counts from 0 again, because the persisted entry
  carries no start timestamp

#### Scenario: The saving stage replaces the synthesis stage

- GIVEN a `processing` card showing «Синтез… 0:42»
- WHEN a `synthesis_progress` event with `stage: "saving"` arrives for that
  entry
- THEN the stage line reads «Сохранение… 0:42» and keeps counting the elapsed
  time from the start of the run

#### Scenario: The estimate appears once the stage is measured

- GIVEN a `processing` card whose line shows only the stage and the elapsed time
- WHEN a `synthesis_progress` event with a non-null `eta_sec` arrives
- THEN the line appends «осталось ~N мин», with `N` the estimate rounded to
  whole minutes and never below one

#### Scenario: A stale estimate does not survive into the next run

- GIVEN a card that showed an estimate for an entry that has since left
  `processing`
- WHEN the entry becomes `processing` again
- THEN the line reads the stage name and the elapsed time without an estimate
  until the new run reports one
