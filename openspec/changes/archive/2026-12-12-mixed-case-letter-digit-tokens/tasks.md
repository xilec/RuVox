## 1. Ownership

- [x] 1.1 Add `re_mixed_case_alnum` for a letter run that carries both cases and
      ends with a digit run (`Qwen4`, `getUserData2`, `ChatGPT4`, `Qwen2.5`).
- [x] 1.2 Add `re_alnum_tail` for an all-caps run with a digit and a lower-case
      tail (`GPT4o`).
- [x] 1.3 Run both in the identifier phase and add them to
      `find_identifier_ranges`, so the native route annotates the tokens.
- [x] 1.4 Keep a dotted digit run in one `split_camel_case` part, so
      `read_mixed_part` reads its «точка».

## 2. Tests

- [x] 2.1 Unit test: every narrated shape reads in Russian and leaves no ASCII
      Latin or digit (`Qwen4`, `Web3`, `Kimi2`, `Claude4`, `iPhone14`,
      `getUserData2`, `DeepSeek3`, `ChatGPT4`, `GPT4o`, `Qwen2.5`).
- [x] 2.2 Unit test: the native route keeps `Qwen4` and `getUserData2` and
      annotates both as code-identifier spans.
- [x] 2.3 Golden fixture `tests/fixtures/pipeline/silero/mixed_case_letter_digits`
      with input, expected text and char map.
- [x] 2.4 Confirm the #450 source (`bug-reports/2026-12-12T14-41-19.txt`)
      normalizes with no ASCII Latin or digit left.

## 3. Verification

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml`
- [x] 3.2 `cargo test --manifest-path src-tauri/Cargo.toml --test golden`
- [x] 3.3 `cargo fmt` and `cargo clippy -p tts-normalize --lib --tests`
- [x] 3.4 `openspec validate mixed-case-letter-digit-tokens --strict`
- [x] 3.5 Archive the change and commit the synced spec.
