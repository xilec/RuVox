# A fraction after a decimal is spoken

## Why

The compatibility phase hands a vulgar fraction to the numeric phase whenever a
standalone number stands before it, because the numeric phase reads `3½` as
«три с половиной». That hand-off assumed the numeric phase takes the glyph for
every number shape, but it takes it only after a plain integer: a decimal
(`12,5`, `12.5`) stops the numeric parse before the glyph, so `12,5½` let the
`½` reach the engine — exactly the class the change was meant to keep out.

## What Changes

- The hand-off applies to a **plain integer** only. A fraction after a decimal
  is read by the compatibility phase like one after an identifier
  (`двенадцать с половиной одна вторая`, not a dropped `½`).
- The three pinned readings stay: `½` alone «одна вторая», `a3½` «эй три одна
  вторая», `3½` «три с половиной».

## Impact

- Affected specs: `text-pipeline` (vulgar fractions).
- Affected code: `tts-normalize/src/pipeline/normalizers/compat.rs`
  (`number_ends_at`).
