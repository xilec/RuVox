# Delta: model-bundles

## MODIFIED Requirements

### Requirement: Model asset inventory

The system SHALL expose one inventory for every downloadable model asset:
Silero Native, TeraTTSv2, GigaEdge, and every Piper voice (installed or
missing). The inventory SHALL be a table with one row per model family: the
framework/bundle and its actions in the first column, the voices in the second,
and the disk size in the third. Bundled Silero/TeraTTS/GigaEdge voices SHALL be
listed as part of the bundle; Piper voices SHALL live in an expandable list with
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

#### Scenario: Table rows explain per-family behavior

- GIVEN installed bundles and Piper voices
- WHEN the inventory opens
- THEN Silero Native, TeraTTSv2 and GigaEdge each occupy one row with version,
  model, update, actions, and an enumeration of their bundled voices
- AND every engine row shows a smooth 20-step approximate quality bar under
  its name, without a numeric value, with a tooltip that the bar combines
  UTMOS/DNSMOS and bandwidth and is only a rough guide
- AND the bundle rows explain channel updates, while the active asset is
  marked with an icon whose tooltip explains the active-update/delete
  restriction
- AND the Piper row explains that its voices have no versions and are
  refreshed by deleting and downloading again

#### Scenario: Piper voices appear as an expandable list

- GIVEN Piper voices `ruslan` and `denis`, with `denis` installed
- WHEN the user expands the Piper row
- THEN both voices appear with their sizes, `denis` offers delete, `ruslan`
  offers download, and the active voice is marked as not deletable
- AND the expanded list does not repeat the "Piper voice" label and has no
  separator from the Piper description row
