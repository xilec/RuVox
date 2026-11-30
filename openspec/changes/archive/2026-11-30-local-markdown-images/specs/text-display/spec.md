## ADDED Requirements

### Requirement: Local images in rendered content

In the rendered Markdown and HTML views, when the selected entry has an asset
mode, the viewer SHALL resolve `<img>` elements whose `src` is a relative local
path through `read_local_image(entry_id, url)` and replace the rendered `src`
with the returned `data:` URI. Absolute URLs, protocol-relative URLs, `data:`
and `blob:` sources SHALL be untouched. Resolved URIs SHALL NOT be written to
stored text or history. A failed or missing image SHALL keep its original
`src`; replacing the rendered content or switching entries SHALL restore
authored `src` values.

#### Scenario: Markdown image renders from entry assets

- GIVEN an entry with an asset manifest containing `maps/map_1914.png`
- WHEN the rendered view mounts
- THEN that image's `src` becomes a `data:image/png;base64,` URI and displays

#### Scenario: Remote image is untouched

- GIVEN a rendered image with `src="https://example.com/chart.png"`
- WHEN the viewer resolves local images
- THEN the source remains the original HTTPS URL

#### Scenario: Missing image keeps its authored source

- GIVEN a relative image absent from the manifest
- WHEN the viewer resolves local images
- THEN its `src` remains the authored relative path
