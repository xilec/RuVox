## MODIFIED Requirements

### Requirement: Text viewer reading controls

The text viewer SHALL show reading-typography controls in the viewer header's
controls row (the entry header added by #353), in the same right-end group,
after the display-mode switch when one is rendered, in every display mode —
including a plain source, which has no display-mode switch:

- a `Узко | Широко` `SegmentedControl` bound to `UIConfig.reading_width`
  (`"narrow"` | `"wide"`);
- a `[ − ] N% [ + ]` stepper bound to `UIConfig.reading_scale` with the ladder
  80/100/125/150/175/200 percent: `−` moves to the nearest lower step, `+` to
  the nearest higher step, and a separate `↺` reset button returns the scale to
  100 %; the bound buttons are disabled at 80 % and 200 %, and the reset button
  is disabled while the scale is 100 %.

Each control SHALL persist its change immediately through
`commands.updateConfig` (`{ reading_width }` or `{ reading_scale }`) with
optimistic UI: the control shows the new value before the request resolves, and
on failure it reverts to the previous value and a localized error toast is
shown. Both controls SHALL be keyboard reachable with localized accessible
names from the RU/EN catalogs.

The `reading_scale` SHALL be applied as CSS `zoom` on the viewer content
container in all display modes, so text, headings, code, tables, borders and
images scale by the same factor while the pane keeps its width and the content
re-wraps inside it. `transform: scale()` MUST NOT be used. `pre` SHALL keep
`overflow-x: auto`, and every rendered table SHALL sit in a horizontal scroll
wrapper (`data-scroll-x`), so wide code and tables scroll inside the reading
column instead of being clipped.

`reading_width: "narrow"` SHALL constrain the content to
`max-width: min(var(--ruvox-reading-measure), 100%)` with `margin-inline: auto`;
`"wide"` SHALL keep the current full-pane width. Width and scale SHALL be
independent: the narrow column keeps its character measure as the scale
changes, and the wide layout still fills the pane.

#### Scenario: Controls are present in every display mode

- **GIVEN** an entry is selected, with any source format and display mode
- **WHEN** the viewer renders
- **THEN** the reading-width segments and the reading-scale stepper are in the
  header controls row, and either control changes the content immediately

#### Scenario: Scale ladder and bounds

- **GIVEN** the saved `reading_scale` is 100
- **WHEN** the user presses `+` twice
- **THEN** the displayed scale is 150 %, `+` stays enabled, and at 200 % `+` is
  disabled while at 80 % `−` is disabled

#### Scenario: Off-ladder persisted scale

- **GIVEN** the persisted `reading_scale: 93`
- **WHEN** the viewer renders
- **THEN** the stepper shows `93 %`, `−` moves it to 80 %, and `+` moves it to 100 %

#### Scenario: The reset button returns the scale to 100 %

- **GIVEN** the saved `reading_scale` is 175
- **WHEN** the user clicks `↺`
- **THEN** the scale becomes 100 % and `update_config` receives
  `reading_scale: 100`
- **AND** the `↺` button is disabled while the scale is 100 %

#### Scenario: Failed persistence reverts the control

- **GIVEN** the saved `reading_scale` is 100
- **WHEN** the user presses `+` and `update_config` rejects
- **THEN** the control returns to 100 % and a localized error toast is shown

#### Scenario: Zoom scales the whole document

- **GIVEN** an HTML entry with headings, a table, code and an image
- **WHEN** the scale is 150 %
- **THEN** the headings, table, code and image all render 1.5× larger, the pane
  width is unchanged, and tables and code scroll inside the column instead of
  being clipped

#### Scenario: Narrow column measures about 70 characters

- **GIVEN** `reading_width: "narrow"` in a 1440 px window
- **WHEN** the viewer renders
- **THEN** the content is centered with a maximum measure near 70 characters,
  and choosing `"wide"` restores the full-pane layout
