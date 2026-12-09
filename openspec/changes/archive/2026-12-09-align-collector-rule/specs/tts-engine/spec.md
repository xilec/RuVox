# Delta: tts-engine

## MODIFIED Requirements

### Requirement: Streaming synthesis contract

Every in-process TTS engine SHALL implement `tts_engine::StreamingEngine`:
`load(&Path)` (static, verifying and never downloading), `engine_id()`,
`sample_rate() -> SampleRate`, `voices() -> &[Voice]`,
`text_profile() -> &'static TextProfile`, `paragraph_pause() -> Duration`
(silence the engine inserts after a paragraph break, emitted as zero samples;
`Duration::ZERO` means the engine narrates the break instead), and
`synthesize(&mut self, input: &SynthesisInput, voice: &str, cancel: &CancelToken, sink: &mut dyn FnMut(&[f32])) -> Result<Summary>`.

The contract SHALL be streaming-first: the sink call is the only synthesis
path, and a buffered result SHALL be the provided `synthesize_to_buffer`
collector rather than a second synthesis mode. The sink SHALL be a synchronous
callback that cannot fail; a host that must stop SHALL cancel the token. The
engine MUST NOT retain the slice after the call and MUST call the sink only
while `synthesize` runs. The trait SHALL require `Send`.

#### Scenario: One call streams through the sink

- GIVEN a loaded engine and a valid request
- WHEN `synthesize` runs
- THEN every chunk is delivered to the sink before the call returns and the
  call returns a `Summary` with the rate and the emitted sample count

#### Scenario: Collector is the buffered mode

- GIVEN a host that wants one buffer
- WHEN it calls `synthesize_to_buffer`
- THEN it receives non-empty samples from its own synthesis, in order and
  inside the sink range, within the length variation the engine's duration
  model allows, with no extra failure mode

#### Scenario: Sink cannot fail

- GIVEN a sink that only records samples
- WHEN the engine synthesizes
- THEN the engine has no way to observe a sink error and stops only through the
  cancel token
