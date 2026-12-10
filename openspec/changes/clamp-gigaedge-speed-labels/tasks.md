## 1. Implementation

- [x] 1.1 Add the speed-label bounds and clamp in `gigaedge/src/acoustic/prosody.rs`, bounded by `embedding_dims` and applied before explicit overrides.
- [x] 1.2 Cover the raised, preserved, overridden and no-`speed` cases in the module tests.

## 2. Release notes

- [x] 2.1 Add the `[Unreleased]` CHANGELOG entry for the GigaEdge speed clamp.

## 3. Validation

- [x] 3.1 Run `cargo fmt --check` and the GigaEdge crate tests.
- [x] 3.2 Run the relevant lint gate for the touched crate and `openspec validate --changes --strict` on the change.
- [ ] 3.3 Audition the measured fragment on the shipped bundle and confirm the fast line no longer outruns its neighbours.

## 4. Archive

- [ ] 4.1 Archive the change and commit the synced spec with the implementation.
