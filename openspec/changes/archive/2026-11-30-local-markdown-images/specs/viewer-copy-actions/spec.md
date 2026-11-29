## ADDED Requirements

### Requirement: Copy address of a resolved local image

When a local image's rendered `src` has been replaced with a generated `data:`
URI, the viewer's context menu SHALL copy the authored URL (the original
relative path) for «Copy image address». «Copy image» SHALL continue to copy
the displayed bitmap.

#### Scenario: Copy address after local resolution

- GIVEN `<img src="maps/map_1914.png">` whose rendered `src` is now a data URI
- WHEN the user chooses «Copy image address» on that image
- THEN the clipboard contains `maps/map_1914.png`, not the data URI
