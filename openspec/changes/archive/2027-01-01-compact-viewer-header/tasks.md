## 1. Header layout and metadata chip

- [x] 1.1 Restructure `EntryHeader` into a title line with the metadata chip and a controls row holding the note area and viewer controls
- [x] 1.2 Implement the metadata chip and popover (engine, non-ready status, date and voice labels, ready status omitted)
- [x] 1.3 Update `EntryHeader.module.css` for the two-row layout, wrapping controls and chip styling

## 2. Labels, tests and docs

- [x] 2.1 Add the new RU/EN labels for the metadata chip and popover
- [x] 2.2 Update `EntryHeader` unit tests for the chip, popover and hidden ready status
- [x] 2.3 Update `TextViewer` header tests and e2e header assertions
- [x] 2.4 Update `docs/user-guide.md` (header mockup and metadata description) and add the `CHANGELOG.md` entry

## 3. Validation

- [x] 3.1 Run `nix develop -c pnpm typecheck`
- [x] 3.2 Run `nix develop -c pnpm test:unit`
- [x] 3.3 Run `nix develop -c pnpm lint`
- [x] 3.4 Run OpenSpec `validate --specs --strict` and validate the change
