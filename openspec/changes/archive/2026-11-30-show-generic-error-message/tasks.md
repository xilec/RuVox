## 1. Queue card and catalogs

- [x] 1.1 Classify every `error` entry with the red failure tone and render the generic localized message when `error_message` is null in `src/components/QueueList.tsx`
- [x] 1.2 Add `queue.error.unspecified` to RU and EN catalogs and restore the three-status badge whitelist

## 2. Tests and docs

- [x] 2.1 Pin the generic message, absent badge and retry action for a reason-less error in `src/components/QueueList.progress.test.tsx`
- [x] 2.2 Update user guide, docs index, CHANGELOG and both main specs

## 3. Validation

- [x] 3.1 Run `pnpm typecheck`, `pnpm test:unit`, eslint and OpenSpec validations
