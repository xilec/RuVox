## 1. Scanner

- [x] 1.1 Replace `RE_FENCED_BLOCK` with `fenced_blocks`, a line scanner that tracks the open fence and returns byte ranges, language and content
- [x] 1.2 Keep the newline after the closing fence in the text; run an unclosed fence to the end

## 2. Tests

- [x] 2.1 Unit-test a ``` block that contains a `~~~` line, an unclosed fence and a fence glued to a word
- [x] 2.2 Rebuild the `silero/user_dict_code_block` fixture on a real fenced block

## 3. Validation

- [x] 3.1 Golden fixtures pass (`cargo test --manifest-path src-tauri/Cargo.toml --test golden`)
- [x] 3.2 The pasted math page from report `2026-12-13T14-05-06` leaves no character outside the GigaEdge alphabet
