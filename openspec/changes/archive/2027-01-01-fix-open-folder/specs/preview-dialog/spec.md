## MODIFIED Requirements

### Requirement: Unreadable-text report actions

The unreadable-character error card SHALL offer two actions as buttons:

| Action | Behavior |
|--------|----------|
| «Скопировать промпт ошибки» | Calls `commands.savePreviewSource(currentSourceText)`, composes a plain-text English bug prompt from the result, writes it to the clipboard via the clipboard-manager plugin, and shows a confirmation notification |
| «Сообщить об ошибке» | Opens `https://github.com/xilec/RuVox/issues/new` with the issue `title` and `body` prefilled from the same facts; the source text is inlined into the body when the built URL fits the length budget, otherwise the body names the saved report file and asks the reporter to attach it |

The prompt SHALL carry the engine's English name and kind, the character with its
code point, the 1-based source line and column, the source snippet, the absolute
path of the dumped report file, and one line asking the reporter to attach that
file. The prefilled issue body SHALL carry the engine, the character, the
position and the snippet as Markdown; the absolute path of the report file
appears in the body only in the file branch below.

«Сообщить об ошибке» SHALL build the URL with the previewed source text in a
`## Source text` section as a fenced code block and SHALL use that URL when its
length does not exceed 6000 characters — GitHub rejects a new-issue request line
of about 7 KB, and percent-encoding inflates Cyrillic sixfold. In that branch the
action SHALL NOT write a report file.

When the URL with the inlined source exceeds the budget, the action SHALL save
the source through `commands.savePreviewSource`, build the body with the saved
file's absolute path and one line asking the reporter to attach that file, open
the form, and show a notification naming the path with a «Показать файл» action
that reveals the saved file in the platform file manager with the file selected
through `commands.revealPath`.
The notification SHALL stay open until dismissed or until the reveal succeeds.
The issue body SHALL NOT state that a file is already attached.

If opening the inlined form fails, the action SHALL fall through to the file
branch — save the source, open the form that names the path, and show the attach
hint — instead of leaving the reporter with an error and no source.

#### Scenario: Report upstream

- GIVEN the error card is visible for a source text whose issue URL stays within the budget
- WHEN the user clicks «Сообщить об ошибке»
- THEN the upstream form opens with the source text in a fenced block in its body, and no report file is written

#### Scenario: Long source is saved and the form names the file

- GIVEN the error card is visible for a source text whose inlined issue URL would exceed the budget
- WHEN the user clicks «Сообщить об ошибке»
- THEN the app saves the source to `bug-reports/`, opens the form with the file path and an attach instruction in the body, and shows a notification naming the path with «Показать файл»

#### Scenario: A form that cannot open still saves the source

- GIVEN the error card is visible for a source text whose issue URL stays within the budget
- WHEN the browser refuses the prefilled form
- THEN the app saves the source to `bug-reports/`, opens the form with the file path and an attach instruction, and shows the attach hint

#### Scenario: Reveal action selects the file

- GIVEN the attach notification is visible
- WHEN the user clicks «Показать файл»
- THEN the platform file manager opens with the saved report file selected and the notification closes

#### Scenario: The report never claims a missing attachment

- GIVEN the error card is visible for a source text that does not fit the URL budget
- WHEN the issue form opens
- THEN its body asks the reporter to attach the saved file and does not state that a file is already attached

#### Scenario: Copy the bug prompt

- GIVEN the error card is visible for a text with an unreadable character
- WHEN the user clicks «Скопировать промпт ошибки»
- THEN the backend writes the current source text to a report file, the clipboard receives the prompt containing the character, its position and that file path, and a confirmation notification appears
