## 1. Queue card

- [x] 1.1 Render the status badge (and its empty meta row) only for terminal statuses in `src/components/QueueList.tsx`; remove the now-unused `Loader` import and local `isProcessing` flag
- [x] 1.2 Expose `data-status-badge` on the rendered badge for stable test queries

## 2. Tests and docs

- [x] 2.1 Pin in `src/components/QueueList.progress.test.tsx` that pending/processing cards have no badge, terminal cards have one, and the active → terminal transition swaps the stage line for the badge
- [x] 2.2 Update the queue mockup and the status paragraph in `docs/user-guide.md`

## 3. Validation

- [x] 3.1 Run `pnpm typecheck` and `pnpm test:unit` (focused on the QueueList suites)
- [x] 3.2 Run `openspec validate --specs --strict` and the frontend lint checks
