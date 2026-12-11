#!/usr/bin/env python3
"""Assemble a versioned RuVox bundle from an ai-sage/GigaEdge-Models snapshot.

The bundle is what the Rust engine loads and what the downloader fetches: the
seven acoustic graphs with their external weights, the BERT vocabulary, the
voice and question configuration, the Russian pronunciation subset the ported
`Stresser` reads (stress dictionary and model, ё, homographs rules and priors,
overrides, hyphenation, e-to-eh, no-pause words), the upstream licenses and a
`manifest.json` that records every file's size and sha256 plus the upstream
revision. Everything is verified before the manifest is written, so a broken
snapshot fails here instead of at runtime.

The normalizer data (`english.dict`, abbreviation/number/unit/date/readings
tables, `morph.dict`) and the neural homograph models are deliberately absent:
RuVox normalizes text itself and this engine runs the rule-based homograph
mode.

Usage:

    uv run python export.py --snapshot <hf-snapshot-root> --out ../../tmp/gigaedge-bundle
    uv run python export.py --download --out ../../tmp/gigaedge-bundle

`--snapshot` points at a Hugging Face repository root (`<root>/tts/model`,
`<root>/LICENSE.txt`); `--download` fetches only the files the bundle needs at
the pinned revision.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

import onnx

FORMAT_VERSION = 1
UPSTREAM_REPO = "ai-sage/GigaEdge-Models"
UPSTREAM_REVISION = "d73a095e41605a0c943b3058d37b63e62c77fb5f"
MODEL_ID = "tts.oss.1.0.0"
DEFAULT_MODEL_VERSION = "2026-12"

SAMPLE_RATE = 24_000
PART = "tts/model"

# Bundle-relative paths. The normalizer tables, the neural homograph models and
# `morph.dict` are absent on purpose (see the module docstring).
MODEL_FILES = [
    "models/bert.onnx",
    "models/bert.onnx.data",
    "models/bert_vocab.txt",
    "models/text_qf0.onnx",
    "models/text_qf0.onnx.data",
    "models/full_text.onnx",
    "models/full_text.onnx.data",
    "models/length_regulator.onnx",
    "models/flow.onnx",
    "models/flow.onnx.data",
    "models/decoder.onnx",
    "models/decoder.onnx.data",
    "models/pause_predictor.onnx",
    "models/pause_predictor.onnx.data",
    "models/voice.json",
    "models/question_rules.json",
]
TEXT_FILES = [
    "text/ru/stress.dict",
    "text/ru/stress.onnx",
    "text/ru/stress_vocab.txt",
    "text/ru/yo.dict",
    "text/ru/yo_extra.tsv",
    "text/ru/homographs.tsv",
    "text/ru/homographs_priors.tsv",
    "text/ru/stress_overrides.tsv",
    "text/ru/hyphen.tsv",
    "text/ru/no_pause_words.txt",
    "text/ru/e_to_eh.tsv",
]
LICENSE_FILES = [
    "LICENSE.txt",
    "NOTICE",
    "licenses/Apache-2.0.txt",
    "licenses/CC0-1.0.txt",
    "licenses/CC-BY-SA-3.0.txt",
    "licenses/CC-BY-SA-4.0.txt",
    "licenses/CMUdict-BSD.txt",
    "licenses/Hunspell-ru_RU-Lebedev.txt",
    "licenses/RUAccent-MIT.txt",
    "licenses/Silero-Stress-MIT.txt",
]

VOICES = [
    {"id": "voice_1", "speaker": 0},
    {"id": "voice_2", "speaker": 1},
]

# Expected graph signatures: the Rust sessions bind these names, so a silently
# changed upstream export must fail here instead of at runtime.
EXPECTED_IO = {
    "models/bert.onnx": (
        {"token_ids", "attention_mask"},
        {"encodings"},
        10,
    ),
    "models/text_qf0.onnx": (
        {"text_ids", "text_mask", "bert_emb", "bert_mask", "speaker_ids"},
        {"text_emb", "qf0_logits"},
        16,
    ),
    "models/full_text.onnx": (
        {
            "text_emb",
            "text_mask",
            "q_labels",
            "bert_emb",
            "bert_mask",
            "speaker_ids",
            "length_scale",
            "noise_scale_w",
        },
        {"m_p", "logs_p", "w_ceil", "y_lengths"},
        16,
    ),
    "models/length_regulator.onnx": (
        {"m_p", "logs_p", "w_ceil", "attn_mask", "noise_scale"},
        {"z_p", "y_mask"},
        16,
    ),
    "models/flow.onnx": (
        {"x", "x_mask", "prev_outputs", "num_frames", "overlap", "speaker_ids"},
        {"out", "latents"},
        16,
    ),
    "models/decoder.onnx": (
        {"x", "prev_outputs", "num_frames", "overlap", "speaker_ids"},
        {"wav", "latents"},
        16,
    ),
    "models/pause_predictor.onnx": (
        {"bert_embeddings"},
        {"pause_scores"},
        11,
    ),
}

# Guard against a wider file list sneaking the excluded data back in.
FORBIDDEN = (
    "english.dict",
    "abbreviations.tsv",
    "government.tsv",
    "nouns.tsv",
    "readings.tsv",
    "units.tsv",
    "words.tsv",
    "morph.dict",
    "homographs.onnx",
    "homographs.data",
    "homographs2.onnx",
    "homographs2_vocab.txt",
    "homographs.dict",
    "homographs_variants.tsv",
    "homographs_vocab.txt",
    "homographs2.data",
)


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def asset_name(path: str) -> str:
    """GitHub release assets are flat, so the bundle path becomes the name."""
    return path.replace("/", "__")


def download_snapshot(destination: Path) -> Path:
    from huggingface_hub import snapshot_download

    allowed = [f"{PART}/{path}" for path in MODEL_FILES + TEXT_FILES + LICENSE_FILES if path not in {"LICENSE.txt"}]
    allowed += [PART + "/NOTICE", "LICENSE.txt"]
    print(f"downloading {UPSTREAM_REPO}@{UPSTREAM_REVISION[:8]} to {destination}")
    snapshot_download(
        repo_id=UPSTREAM_REPO,
        revision=UPSTREAM_REVISION,
        local_dir=destination,
        allow_patterns=allowed,
    )
    return destination


def resolve_part(snapshot: Path) -> tuple[Path, Path]:
    """Return (repository root, `tts/model` part) for a snapshot."""
    if (snapshot / PART / "models" / "voice.json").is_file():
        return snapshot, snapshot / PART
    if (snapshot / "models" / "voice.json").is_file():
        # A `tts/model` directory copied on its own.
        return snapshot.parent.parent, snapshot
    fail(f"{snapshot} is not a GigaEdge snapshot (no {PART}/models/voice.json)")


def check_graph(graph_root: Path, relative: str) -> int:
    path = graph_root / relative
    if not path.is_file():
        fail(f"missing graph: {relative}")
    model = onnx.load(str(path), load_external_data=False)
    expected_inputs, expected_outputs, expected_opset = EXPECTED_IO[relative]
    inputs = {value.name for value in model.graph.input}
    outputs = {value.name for value in model.graph.output}
    if inputs != expected_inputs:
        fail(f"{relative}: inputs {sorted(inputs)} != {sorted(expected_inputs)}")
    if outputs != expected_outputs:
        fail(f"{relative}: outputs {sorted(outputs)} != {sorted(expected_outputs)}")
    opsets = {entry.version for entry in model.opset_import if entry.domain in {"", "ai.onnx"}}
    if opsets != {expected_opset}:
        fail(f"{relative}: ai.onnx opset {sorted(opsets)} != {expected_opset}")
    data_files = {entry.name for entry in model.graph.initializer if entry.data_location == onnx.TensorProto.EXTERNAL}
    for name in data_files:
        tensor = next(entry for entry in model.graph.initializer if entry.name == name)
        location = next(entry.value for entry in tensor.external_data if entry.key == "location")
        if not (path.parent / location).is_file():
            fail(f"{relative}: external data {location} is missing")
    return expected_opset


def check_model_id(part: Path) -> None:
    config = (part / "config.yaml").read_text(encoding="utf-8")
    match = re.search(r"^version:\s*(\S+)\s*$", config, re.MULTILINE)
    if not match or match.group(1) != MODEL_ID:
        fail(f"config.yaml version {match.group(1) if match else 'missing'} != {MODEL_ID}")


def check_voice_json(part: Path) -> None:
    voice = json.loads((part / "models" / "voice.json").read_text(encoding="utf-8"))
    if voice.get("model_sample_rate") != SAMPLE_RATE:
        fail(f"voice.json sample rate {voice.get('model_sample_rate')} != {SAMPLE_RATE}")
    if voice.get("n_speakers") != len(VOICES):
        fail(f"voice.json n_speakers {voice.get('n_speakers')} != {len(VOICES)}")
    alphabet = voice.get("supported_characters", "")
    if "ё" not in alphabet or "^" not in alphabet:
        fail("voice.json alphabet lacks Russian letters or the pause symbol")
    if any("a" <= ch <= "z" or "A" <= ch <= "Z" for ch in alphabet):
        fail("voice.json alphabet unexpectedly contains Latin letters")


def collect_files(part: Path, root: Path) -> list[str]:
    files: list[str] = []
    for relative in MODEL_FILES + TEXT_FILES:
        if not (part / relative).is_file():
            fail(f"missing bundle file: {relative}")
        files.append(relative)
    # `LICENSE.txt` lives at the repository root, next to `tts/`; the rest of
    # the notices live inside the part.
    if not (root / "LICENSE.txt").is_file():
        fail(f"missing upstream LICENSE.txt under {root}")
    files.append("LICENSE.txt")
    for relative in LICENSE_FILES:
        if relative == "LICENSE.txt":
            continue
        if not (part / relative).is_file():
            fail(f"missing license file: {relative}")
        files.append(relative)
    for relative in files:
        if any(relative.endswith(forbidden) or f"/{forbidden}" in relative for forbidden in FORBIDDEN):
            fail(f"forbidden file in the bundle list: {relative}")
    return files


def copy_bundle(part: Path, root: Path, out: Path, files: list[str]) -> None:
    for relative in files:
        source = root / relative if relative == "LICENSE.txt" else part / relative
        target = out / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


def build_manifest(out: Path, files: list[str], opset: int, bundle_version: int, model_version: str) -> dict:
    entries = []
    for relative in sorted(files):
        path = out / relative
        entries.append(
            {
                "path": relative,
                "asset": asset_name(relative),
                "size": path.stat().st_size,
                "sha256": sha256_file(path),
            }
        )
    return {
        "format_version": FORMAT_VERSION,
        "bundle_version": bundle_version,
        "model_id": MODEL_ID,
        "model_version": model_version,
        "upstream_repo": UPSTREAM_REPO,
        "upstream_revision": UPSTREAM_REVISION,
        "opset": opset,
        "sample_rate": SAMPLE_RATE,
        "created_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "voices": VOICES,
        "files": entries,
    }


def publish(out: Path, manifest: dict, tag: str, notes_file: Path) -> None:
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".upload-") as staging:
        staging_path = Path(staging)
        assets = []
        for entry in manifest["files"]:
            source = out / entry["path"]
            target = staging_path / entry["asset"]
            target.hardlink_to(source)
            assets.append(str(target))
        notes = notes_file.read_text()
        # Model bundles must publish as pre-release: GitHub's `releases/latest`
        # resolves the app updater's manifest endpoint, which only the
        # application release carries.
        subprocess.run(
            ["gh", "release", "create", tag, "--prerelease",
             "--title", f"GigaEdge model bundle ({tag})", "--notes", notes],
            check=True,
        )
        subprocess.run(["gh", "release", "upload", tag, *assets], check=True)
        subprocess.run(["gh", "release", "upload", tag, str(out / "manifest.json")], check=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--snapshot", type=Path, help="local Hugging Face repository snapshot root")
    source.add_argument("--download", action="store_true", help="download the pinned revision")
    parser.add_argument("--out", type=Path, required=True, help="bundle output directory")
    parser.add_argument("--bundle-version", type=int, default=1)
    parser.add_argument("--model-version", default=DEFAULT_MODEL_VERSION)
    parser.add_argument("--force", action="store_true", help="replace a non-empty output directory")
    parser.add_argument("--publish-tag", help="create a GitHub release with this tag and upload the bundle")
    parser.add_argument("--notes-file", type=Path, default=Path(__file__).with_name("RELEASE_NOTES.md"))
    args = parser.parse_args()

    out: Path = args.out.resolve()
    if out.exists() and any(out.iterdir()) and not args.force:
        fail(f"{out} is not empty; pass --force to replace it")

    snapshot = args.snapshot.resolve() if args.snapshot else download_snapshot(out.parent / f".hf-{UPSTREAM_REVISION[:8]}")
    if not snapshot.is_dir():
        fail(f"snapshot directory does not exist: {snapshot}")
    root, part = resolve_part(snapshot)

    opset = max(check_graph(part, relative) for relative in MODEL_FILES if relative.endswith(".onnx"))
    check_model_id(part)
    check_voice_json(part)
    files = collect_files(part, root)

    if out.exists() and args.force:
        shutil.rmtree(out)
    out.mkdir(parents=True, exist_ok=True)
    copy_bundle(part, root, out, files)
    manifest = build_manifest(out, files, opset, args.bundle_version, args.model_version)
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")

    total = sum(entry["size"] for entry in manifest["files"])
    print(f"bundle: {out}")
    print(f"files:  {len(manifest['files'])} (+ manifest.json)")
    print(f"size:   {total / (1024 * 1024):.1f} MiB")
    print(f"opset:  {opset}")
    print(f"voices: {', '.join(voice['id'] for voice in VOICES)}")

    if args.publish_tag:
        if not args.notes_file.is_file():
            fail(f"release notes file not found: {args.notes_file}")
        publish(out, manifest, args.publish_tag, args.notes_file)
        print(f"published: {args.publish_tag}")


if __name__ == "__main__":
    main()
