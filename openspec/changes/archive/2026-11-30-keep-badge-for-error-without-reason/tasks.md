## 1. Queue card

- [x] 1.1 Add the `error && error_message === null` fallback arm to the badge condition in `src/components/QueueList.tsx`
- [x] 1.2 Add a `makeEntry('error')` test in `src/components/QueueList.progress.test.tsx` pinning the badge and no failure block

## 2. Docs and specs

- [x] 2.1 Clarify the error caveat in `docs/user-guide.md` and `docs/index.md`
- [x] 2.2 Sync both main specs with the delta and validate the change

## 3. Validation

- [x] 3.1 Run `pnpm typecheck`, `pnpm test:unit` and the frontend lint checks
