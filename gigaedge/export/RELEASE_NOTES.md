## GigaEdge model bundle v1

The first RuVox bundle of the GigaEdge TTS voice: the seven acoustic graphs with
their external weights, the BERT vocabulary, the voice and question
configuration, and the Russian pronunciation data the ported stress stage reads
(stress dictionary and model, ё, homograph rules and priors, overrides,
hyphenation, e-to-eh, no-pause words). About 220 MB, 24 kHz, two voices.

Upstream: `ai-sage/GigaEdge-Models` at `d73a095e41605a0c943b3058d37b63e62c77fb5f`,
component `tts.oss.1.0.0`. The files are copied unmodified; the license texts
travel inside the bundle (`LICENSE.txt`, `NOTICE`, `licenses/`).

The normalizer data (numbers, units, dates, abbreviations, the English
dictionary, `morph.dict`) and the neural homograph models are not part of this
bundle: RuVox normalizes text in its own pipeline and the engine runs the
rule-based homograph mode.
