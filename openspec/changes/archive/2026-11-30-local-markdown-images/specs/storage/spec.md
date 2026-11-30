## ADDED Requirements

### Requirement: Entry source annotation and asset folder

A `TextEntry` SHALL carry optional immutable fields `source_path`, `asset_mode`
(`hardlink` | `copy` | `absolute`) and `asset_dir`, plus a non-negative
`asset_fallback_count`. For file imports the backend SHALL create
`data/sources/<entry-id>/` with a snapshot of the source text and a
`manifest.json` mapping each authored image URL to a stored file, its method
(`hardlink` / `copy`) and a fallback flag; the entry records the folder name
and the number of fallback resources. All fields default to null/zero when
absent in `history.json`, so older files round-trip without a version bump.
Deleting an entry SHALL remove its asset folder.

#### Scenario: Hardlink import records its manifest

- GIVEN a file imported with hardlink mode and one referenced PNG
- WHEN ingestion prepares assets
- THEN the entry has `asset_mode: "hardlink"`, an asset folder with a manifest
  entry for that URL, and a fallback count of 0 when linking succeeded

#### Scenario: Legacy entry loads without asset fields

- GIVEN a `history.json` whose entries lack all new keys
- WHEN the application loads the history
- THEN the entries deserialize with null asset fields and a zero fallback count

### Requirement: Import mode configuration

`UIConfig` SHALL carry `import_asset_mode` with values `hardlink` (default),
`copy` and `absolute`; unknown values SHALL canonicalize to `hardlink` on load
and on patch. The value applies to new file imports only and SHALL NOT rewrite
assets of existing entries.

#### Scenario: Default mode is hardlink

- GIVEN a fresh configuration and an imported Markdown file
- WHEN no mode was ever chosen
- THEN the entry records `hardlink` mode
