## MODIFIED Requirements

### Requirement: Footer controls

In the Add/import mode the dialog footer SHALL contain:

| Control | Behavior |
|---------|----------|
| "Больше не показывать этот диалог" (Checkbox) | On synthesis, persists `preview_dialog_enabled: false` via `commands.updateConfig` (no threshold; disables the dialog globally) |
| "Синхронный скроллинг" (Checkbox) | Mirrors scrolling between the two panes by relative position, with ping-pong protection via `syncedTopRef`; checking it immediately aligns the right pane to the left pane's relative position |
| "Read Now" (Switch, default ON) | Passed as `playWhenReady` to `addTextEntry`; ON plays after `ready`, OFF only enqueues |
| "Отмена" (Button) | Closes the dialog without adding anything |
| "Редактировать" (Button) | Switches the left pane to edit mode; hidden while editing |
| "Синтезировать" (Button) | Confirms and synthesizes; disabled while normalization is loading and while the current result reports an unreadable character |

In the regeneration mode (see "Regeneration preview") the footer SHALL omit
the checkbox and the «Редактировать» button — they cannot apply to an
immutable entry — and the confirm button SHALL be labeled
«Перегенерировать»; the remaining controls stay. Because the stored text
cannot be edited in this mode, the unreadable-character card SHALL NOT disable
«Перегенерировать» — it warns about the characters the engine will drop, and
disabling the only action would leave the entry unregenerable.

#### Scenario: Synchronized scrolling mirrors position

- GIVEN "Синхронный скроллинг" is checked and both panes overflow
- WHEN the user scrolls the left pane to 50% of its range
- THEN the right pane scrolls to 50% of its own range, without echoing a scroll event back

#### Scenario: Enabling synchronized scrolling aligns the panes immediately

- GIVEN both panes overflow, synchronization is off, and the left pane is scrolled to 50% of its range
- WHEN the user checks "Синхронный скроллинг"
- THEN the right pane moves to 50% of its own range at once, without moving the left pane

#### Scenario: Unreadable text blocks synthesis

- GIVEN the right pane shows an unreadable-character error card
- WHEN the user looks at the footer
- THEN "Синтезировать" is disabled, and pressing it does not call `addTextEntry`

#### Scenario: Unreadable text does not block regeneration

- GIVEN the dialog runs in regeneration mode and the stored text contains a character the active engine lacks
- WHEN the right pane shows the error card
- THEN «Перегенерировать» stays enabled, and pressing it calls the regeneration handler
