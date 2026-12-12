## Context

`save_preview_source` is the only disk side effect of the preview dialog: it
writes the text verbatim to `<app data>/bug-reports/<timestamp>.txt` and returns
the absolute path. «Скопировать промпт ошибки» uses it; «Сообщить об ошибке»
does not, yet its prefilled body states that the file is attached. A
`github.com/.../issues/new?title=...&body=...` URL has no way to upload a file,
so the statement can never become true through that channel.

The source text of the preview is arbitrary: a one-line excerpt or a whole
article. GitHub rejects a new-issue request line of about 7 KB (a 414 at 9 KB, a
500 just below it, a 302 at 6.5 KB), and `encodeURIComponent` turns a Cyrillic
character into six ASCII bytes, so the usable source budget is much smaller for
Russian text.

## Decision

**Decide on the built URL, not on a character count.** The action builds the
full URL with the source inlined and compares `url.length` with
`ISSUE_URL_MAX = 6000` — a margin below the observed GitHub ceiling. Counting
characters would have to model the encoder, the title and the body separately
and still miss Unicode; the encoded URL is exactly what the browser sends.

**Inline branch.** A URL within budget carries the source as a `## Source text`
section in a fenced block whose fence is longer than any backtick run in the
text. The action opens the form and writes nothing to disk: the report is
complete as prefilled, and no stale file accumulates for a report the user
already submitted.

**File branch.** Over budget, the action saves the source through
`save_preview_source`, opens the form with a body that names the absolute path
and asks the reporter to attach it, and shows a notification naming the path
with a «Показать файл» button. The button calls the opener plugin's
`revealItemInDir`, which opens the platform file manager with the file
selected. The notification is persistent (`autoClose: false`), because the
reporter leaves the app for the browser and the hint must still be there on
return; a second click updates the same notification instead of stacking one
per attempt. The hint is shown before the form opens, and a failed inline open
falls through to this branch, so a URL the browser or the OS refuses never
leaves the reporter with an error and no source.

**Inline code helper.** The body already embeds the source snippet and now the
file path; both go through a small helper that picks a backtick delimiter that
cannot collide with the value, so a snippet containing a backtick cannot break
the Markdown around it.

## Rejected alternatives

- **Upload the file through the GitHub API** — the app has no GitHub
  credentials, and a token in a desktop app would be a security regression.
- **Always inline** — a long article produces a URL of tens or hundreds of KB;
  GitHub answers 414 and the reporter gets no form at all.
- **Always save the file** — the common short report would require a manual
  drag for no reason, and the report would still be missing the text until the
  reporter acted.
- **Truncate the source to fit the budget** — a truncated text may not contain
  the reported position and gives the maintainer a false sense of the input.
- **Reveal the file automatically** — a file manager window over the freshly
  opened issue form steals focus and hides the form the reporter needs next.

## Risks

- **A path leaks into the issue** in the file branch. It is the reporter's own
  path and stays meaningful to them; the maintainer sees that the app asked for
  an attachment.
- **`revealItemInDir` fails without a file manager** (a bare window manager).
  The failure is surfaced as a notification that still names the path, so the
  reporter can attach the file manually.
- **The URL budget moves** if GitHub tightens its limits. The constant carries
  the reason and is checked in one place; the fallback path stays correct.
