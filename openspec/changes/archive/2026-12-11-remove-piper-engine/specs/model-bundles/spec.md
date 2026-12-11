## REMOVED Requirements

### Requirement: Model asset inventory
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Deletion and skip-version
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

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
