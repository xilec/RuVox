## ADDED Requirements

### Requirement: File import carries its source path

Every file ingestion path (drag & drop, the file picker, and the encoding
dialog) SHALL pass the imported file's path to the shared ingestion flow so
the backend can prepare entry assets. URL and clipboard ingestions SHALL NOT
supply a source path. Text and format routing SHALL stay unchanged.

#### Scenario: Imported Markdown carries the file path

- GIVEN a local `report.md` referencing `maps/map_1914.png`
- WHEN the file is imported through the picker or a drop
- THEN the ingestion action carries the file's path with the text

#### Scenario: URL import has no source path

- GIVEN a page fetched by URL
- WHEN its text is ingested
- THEN no local source path is attached to the ingestion action
