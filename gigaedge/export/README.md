# gigaedge/export

Maintainer exporter for the `gigaedge-models-v1` bundle. It is not part of the
build: run it only when the upstream snapshot or the bundle layout changes.

## What it does

1. Resolves a Hugging Face repository snapshot (`<root>/tts/model` plus
   `<root>/LICENSE.txt`), or downloads only the needed files at the pinned
   revision with `--download`.
2. Validates every ONNX graph: the exact input/output names the Rust sessions
   bind, the `ai.onnx` opset, and the external-data files.
3. Validates `voice.json` (24 kHz, two speakers, Russian alphabet with `ё` and
   `^`, no Latin) and `config.yaml` (`tts.oss.1.0.0`).
4. Copies the acoustic graphs, `bert_vocab.txt`, `voice.json`,
   `question_rules.json`, the Russian pronunciation subset and the license
   files, then writes `manifest.json` with per-file size and sha256.
5. Optionally creates the GitHub release and uploads the flat assets.

The bundle deliberately excludes the normalizer data (`english.dict`,
`abbreviations.tsv`, `government.tsv`, `nouns.tsv`, `readings.tsv`, `units.tsv`,
`words.tsv`, `morph.dict`) and the neural homograph files; the exporter refuses
a file list that contains them.

## Assemble from a local snapshot

```bash
cd gigaedge/export
uv run python export.py \
  --snapshot ../../tmp/gigaedge-model \
  --out ../../tmp/gigaedge-bundle \
  --force
```

The output is ~220 MB and ends with `manifest.json`. Verify a download by
hashing each manifest entry.

## Publish a bundle version

```bash
cd gigaedge/export
uv run python export.py \
  --snapshot ../../tmp/gigaedge-model \
  --out ../../tmp/gigaedge-bundle \
  --bundle-version 1 \
  --model-version 2026-12 \
  --force \
  --publish-tag gigaedge-models-v1
```

`--publish-tag` creates the release as a **pre-release** — keep it that way:
GitHub's `releases/latest` feeds the app updater's `latest.json`, and only the
application release may own that slot; a model bundle published as a normal
release would make the updater request 404.

The release assets are flat (`models__decoder.onnx`, `text__ru__stress.dict`,
…). After publishing, regenerate `model-channels/gigaedge.json` from the
release `manifest.json` (asset, bundle version, manifest URL and sha256, total
size, `published_at`) and bump the crate's release base URL if the tag changed.

A newer bundle is a new tag (`gigaedge-models-v2`, …) with a higher
`bundle_version`; the engine verifies the manifest before loading, so an
in-place change of a published tag is rejected by checksum.

## Update procedure

Upstream update:

1. Update `UPSTREAM_REVISION` in `export.py` to the new commit.
2. Re-run the assembler against a fresh snapshot.
3. Diff the manifest file list and the two `voice.json` values that matter
   (`model_sample_rate`, `n_speakers`, alphabet).
4. Publish a new tag with a higher `bundle_version`, then update the channel
   file and the app pin.
