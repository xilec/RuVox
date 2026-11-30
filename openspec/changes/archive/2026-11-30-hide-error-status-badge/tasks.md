## 1. Queue card

- [x] 1.1 Whitelist `ready`/`playing`/`cancelled` for the status badge in `src/components/QueueList.tsx` so `error` cards no longer render it
- [x] 1.2 Extend `src/components/QueueList.progress.test.tsx` with the error-card case and narrow the badge-present table to the three remaining statuses

## 2. Docs

- [x] 2.1 Update the status paragraph in `docs/user-guide.md` and the queue line in `docs/index.md`
- [x] 2.2 Extend the existing `[Unreleased]` CHANGELOG note in `CHANGELOG.md` with the error case

## 3. Validation

- [x] 3.1 Run `pnpm typecheck`, `pnpm test:unit` and the frontend lint checks
- [x] 3.2 Run `openspec validate --specs --strict` and the change validation
