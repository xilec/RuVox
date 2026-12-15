## ADDED Requirements

### Requirement: Parentheses handling follows the engine profile

`TextProfile` SHALL carry `parentheses: Parentheses` (`Keep` or `Drop`). With
`Drop`, the normalization pipeline SHALL drop prose parentheses as a word
boundary, so an engine whose model alphabet lacks them (Silero) neither reports
them as unreadable in the preview nor glues the surrounding words. `Keep`
leaves parentheses to the engine. The Silero sidecar and native profiles SHALL
set `Drop`; TeraTTS, GigaEdge and the test-only native profile SHALL set `Keep`.

#### Scenario: Silero preview no longer reports a parenthesis

- GIVEN the active Silero Native profile declares `parentheses: Drop`
- WHEN the preview normalizes "Вызови getUserData() через API"
- THEN the normalized text is "Вызови гет юзер дата через эй пи ай"
- AND the readability probe reports no unreadable character

#### Scenario: GigaEdge keeps prose parentheses

- GIVEN the GigaEdge profile declares `parentheses: Keep`
- WHEN the pipeline normalizes "Вызови getUserData() через API"
- THEN the text handed to the engine is "Вызови гет юзер дата() через эй пи ай"
