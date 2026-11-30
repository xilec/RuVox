## ADDED Requirements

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
