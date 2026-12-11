# model-bundles Specification

## Purpose
TBD - created by archiving change model-bundle-lifecycle. Update Purpose after archive.
## Requirements
### Requirement: Channel discovery and offline safety

The system SHALL read a per-family `<asset>.json` channel file containing
`format_version`, `asset`, `bundle_version`, `manifest_url`,
`manifest_sha256`, and `size_bytes`. It SHALL check channels on startup at
most once per 24 hours and on explicit user request. A missing, malformed, or
unreachable channel SHALL leave installed assets usable, SHALL be reported as
an inventory-level channel error, and SHALL NOT produce an error toast.

#### Scenario: Offline startup keeps the installed bundle usable

- GIVEN an installed Silero Native bundle and no network
- WHEN the app starts and checks the channel
- THEN the Silero Native entry stays installed and selectable, and the
  inventory reports a channel check error without a toast

#### Scenario: Manual check bypasses the throttle

- GIVEN the channel was checked less than 24 hours ago
- WHEN the user presses "Check for updates"
- THEN the app fetches the channel again and shows a visible result:
  "No updates", "Updates available: N", or a check-failure message

### Requirement: Atomic update with verification

The system SHALL download a bundle update into a staging directory, resume
partial files, verify the channel's manifest sha256, verify every file against
the manifest, and only then swap it into place. The previous bundle SHALL
remain usable until the swap succeeds. A verification or swap failure SHALL
restore the previous bundle and SHALL leave the installed version unchanged.
The active engine's bundle SHALL NOT be updated or deleted; the command SHALL
return a coded `bundle.in_use` error.

#### Scenario: Corrupt update leaves the old bundle working

- GIVEN an installed bundle and a channel update whose manifest hash or file
  hash does not match
- WHEN the user starts the update
- THEN the download fails with a coded error, the previous bundle remains in
  place, and the engine still loads the old version

#### Scenario: Successful update swaps atomically

- GIVEN an installed bundle and a valid newer channel
- WHEN the update finishes
- THEN the new bundle directory is in place, `install.json` records the new
  channel version, and the previous directory is removed

#### Scenario: Active bundle is protected

- GIVEN Silero Native is the active engine
- WHEN the user tries to delete or update its bundle
- THEN the command fails with `bundle.in_use` and the bundle is untouched

### Requirement: Version in generation snapshot

The generation-params snapshot SHALL include the installed bundle version,
model id, and upstream revision when available, in addition to the existing
model name and checksum. Older history entries without these fields SHALL
continue to parse.

#### Scenario: New synthesis records bundle provenance

- GIVEN the TeraTTS bundle version 2 is active
- WHEN a synthesis completes
- THEN its generation snapshot carries version `2`, the model id, and the
  upstream revision

### Requirement: Optional accent component

The model inventory SHALL offer an optional «Акцентуатор» component (RUAccent
NN) in two variants, `int8` and `fp32`, through a three-way choice: do not
download, download int8, download fp32. The inventory SHALL report the installed
variant, its disk size and a delete action.

The component SHALL be downloaded from its own GitHub release as a verified file
set (manifest with size and sha256 per file), installed atomically into
`voices/ruaccent-nn/<variant>/`, and recorded in `voices/ruaccent-nn/installed.json`
so the engine can locate it.

Only one variant SHALL be installed at a time; selecting the other variant SHALL
replace the installed one after the new download is verified.

#### Scenario: Three-way choice on a fresh install

- GIVEN no accent component is installed
- WHEN the user opens the model inventory
- THEN the «Акцентуатор» card offers «Не скачивать», «int8 (~150 МБ)» and
  «fp32 (~500 МБ)»
- AND int8 is marked as the recommended default

#### Scenario: Download and delete

- GIVEN the user selects int8
- WHEN the download completes and every file matches the manifest
- THEN the card shows int8 installed with its size and a delete action
- AND deleting removes the component and the engine falls back to the dictionary

#### Scenario: Switching variants

- GIVEN int8 is installed
- WHEN the user selects fp32 and the download completes
- THEN the fp32 files replace int8 and only fp32 remains installed

### Requirement: Model inventory excludes Piper voices
The model dialog SHALL list only bundle-backed engines. It SHALL NOT show a Piper row or an expandable Piper voice list.

#### Scenario: inventory has no Piper row
- **WHEN** the user opens the model dialog
- **THEN** the listed rows are Silero Native, TeraTTSv2 and GigaEdge, with no Piper download or update controls

### Requirement: Model asset inventory (Piper retired)
The system SHALL expose one inventory for every downloadable model asset:
missing). The inventory SHALL be a table with one row per model family: the
framework/bundle and its actions in the first column, the voices in the second,
and the disk size in the third. Bundled Silero/TeraTTS/GigaEdge voices SHALL be
per-voice download and delete actions. Each entry SHALL report whether it is
installed, its installed bytes, whether it is active, and whether it can be
deleted. Installed bundles SHALL report their bundle version, model id, and
upstream revision when the bundle metadata provides them. The inventory SHALL
report total disk usage across all assets.

#### Scenario: Installed TeraTTS bundle reports its version

- GIVEN a TeraTTS bundle whose manifest has `bundle_version` 2 and
  `upstream_revision` `abc123`
- WHEN the user opens the model inventory
- THEN the TeraTTS entry is installed, reports version `2` and revision
  `abc123`, and includes the bundle's recursive size

#### Scenario: Installed GigaEdge bundle reports its version

- GIVEN a GigaEdge bundle whose manifest has `bundle_version` 1 and
  `upstream_revision` `abc123`
- WHEN the user opens the model inventory
- THEN the GigaEdge entry is installed, reports version `1`, the manifest
  `model_id` and revision `abc123`, lists both bundled voices `voice_1` and
  `voice_2`, and includes the bundle's recursive size (about 220 MB)

#### Scenario: Inventory opens in its own dialog

- GIVEN the user is in Settings
- WHEN they open the model inventory
- THEN Settings shows only a compact entry point above the engine selector and
  the inventory opens in a separate dialog, keeping the main Settings form short
- AND no divider separates the engine selector from the voice selectors

### Requirement: Deletion and skip-version (Piper retired)
The system SHALL delete a downloaded asset after confirmation and report the
bytes reclaimed. Deletion SHALL be refused for the active engine's bundle or
version; a skipped version SHALL remain installed, SHALL be marked deferred,
and SHALL NOT be advertised as an available update by automatic checks. The
manual "Update" action SHALL remain available for a deferred version, and an
explicit channel check SHALL NOT clear the deferral.

#### Scenario: Deferred version remains installable

- GIVEN a channel version newer than the installed TeraTTS bundle
- WHEN the user defers that version
- THEN the inventory marks it deferred and hides the update badge
- AND the manual "Update" action remains available and installs it

