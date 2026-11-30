## ADDED Requirements

### Requirement: Accent component in the model inventory

The model inventory dialog SHALL show the «Акцентуатор» card defined by
`model-bundles`, with download progress, the installed size and a Russian
explanation that the component improves stress placement and requires about
150 MB (int8) or 500 MB (fp32).

Settings SHALL show the active accentuation mode next to the engine entry point:
«нейросеть» when the component is installed, «словарь» otherwise.

The user guide SHALL document the component, the recommended int8 variant, the
download location and the dictionary fallback.

#### Scenario: Card shows the active mode

- GIVEN the component is installed
- WHEN the user opens Settings
- THEN the accentuation mode reads «нейросеть»
- AND the model inventory shows the installed variant and its size

#### Scenario: Card explains the trade-off

- GIVEN the user opens the model inventory
- WHEN the «Акцентуатор» card is visible
- THEN it explains that int8 is the recommended default and fp32 is the
  higher-quality alternative with a larger download

#### Scenario: Progress while downloading

- GIVEN the user starts an accent download
- WHEN files are being fetched
- THEN the card shows progress and the download cannot be started twice
