"""Export the optional RUAccent neural accentuation component.

The component is the four-model RUAccent pipeline as converted to ONNX by the
`stressonnx` project (MIT).  Two variants are published: `int8` (the default,
about 150 MB) and `fp32` (about 500 MB).  Each variant carries the same
tokenizers, configs and dictionaries; only the two large graphs differ.

Usage:
    uv run python -m teratts.export.export_ruaccent_nn --download --out tmp/ruaccent-nn
    uv run python -m teratts.export.export_ruaccent_nn --snapshot <dir> --out tmp/ruaccent-nn
    uv run python -m teratts.export.export_ruaccent_nn --download --out tmp/ruaccent-nn \
        --publish-tag ruaccent-nn-v1
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
from datetime import datetime, timezone
from pathlib import Path

UPSTREAM_REPO = "TigreGotico/stressonnx-models"
UPSTREAM_REVISION = "cb1594ddf81928e678a3a7ee7a22415e6e3a218f"
HF_SUBDIR = "ru_ruaccent"
FORMAT_VERSION = 1

COMMON_FILES = [
    "nn_omograph/tokenizer.json",
    "nn_stress_usage/tokenizer.json",
    "nn_stress_usage/config.json",
    "nn_yo_homograph/model.onnx",
    "nn_yo_homograph/tokenizer.json",
    "nn_yo_homograph/config.json",
    "nn_accent/model.onnx",
    "nn_accent/vocab.txt",
    "nn_accent/config.json",
    "dictionary/accents_nn.json.gz",
    "dictionary/omographs.json.gz",
    "dictionary/yo_words.json.gz",
    "dictionary/yo_homographs.json.gz",
]

VARIANT_MODELS = {
    "int8": ["nn_omograph/model.int8.onnx", "nn_stress_usage/model.int8.onnx"],
    "fp32": ["nn_omograph/model.onnx", "nn_stress_usage/model.onnx"],
}

NOTICE = """RUAccent neural accentuation models
====================================

RUAccent by Den4ikAI — https://github.com/Den4ikAI/ruaccent — MIT.
ONNX conversion and the int8 weights by the stressonnx project —
https://github.com/TigreGotico/stressonnx — MIT.
Models retrieved from https://huggingface.co/{repo} at revision {revision}
(subdirectory {subdir}).

The models are used by RuVox to resolve Russian homograph stress from context.
"""


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def asset_name(variant: str, relative: str) -> str:
    """GitHub release assets are flat, so the variant and path become the name."""
    return f"{variant}__{relative.replace('/', '__')}"


def download_snapshot(destination: Path) -> Path:
    from huggingface_hub import snapshot_download

    patterns = [f"{HF_SUBDIR}/{path}" for path in COMMON_FILES]
    for files in VARIANT_MODELS.values():
        patterns.extend(f"{HF_SUBDIR}/{path}" for path in files)
    snapshot_download(
        repo_id=UPSTREAM_REPO,
        revision=UPSTREAM_REVISION,
        local_dir=destination,
        allow_patterns=patterns,
    )
    return destination / HF_SUBDIR


def build_variant(out: Path, snapshot: Path, variant: str) -> dict:
    target = out / variant
    if target.exists():
        shutil.rmtree(target)
    files = COMMON_FILES + VARIANT_MODELS[variant]
    for relative in files:
        source = snapshot / relative
        if not source.is_file():
            raise SystemExit(f"error: missing {source}")
        destination = target / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination)
    (target / "NOTICE.txt").write_text(
        NOTICE.format(repo=UPSTREAM_REPO, revision=UPSTREAM_REVISION, subdir=HF_SUBDIR)
    )
    entries = []
    for relative in sorted(files + ["NOTICE.txt"]):
        path = target / relative
        entries.append(
            {
                "path": relative,
                "asset": asset_name(variant, relative),
                "size": path.stat().st_size,
                "sha256": sha256_file(path),
            }
        )
    return {
        "id": variant,
        "size": sum(entry["size"] for entry in entries),
        "files": entries,
    }


def publish(out: Path, manifest: dict, tag: str) -> None:
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".upload-") as staging:
        staging_path = Path(staging)
        assets = []
        for variant in manifest["variants"]:
            for entry in variant["files"]:
                source = out / variant["id"] / entry["path"]
                target = staging_path / entry["asset"]
                target.hardlink_to(source)
                assets.append(str(target))
        # Model bundles must publish as pre-release: GitHub's `releases/latest`
        # resolves the app updater's manifest endpoint, which only the
        # application release carries.
        subprocess.run(
            ["gh", "release", "create", tag, "--prerelease",
             "--title", f"RUAccent neural accentuation ({tag})",
             "--notes", "Optional RUAccent neural accentuation models for RuVox (MIT)."],
            check=True,
        )
        subprocess.run(["gh", "release", "upload", tag, *assets], check=True)
        subprocess.run(["gh", "release", "upload", tag, str(out / "manifest.json")], check=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--snapshot", type=Path, help="local stressonnx snapshot directory")
    source.add_argument("--download", action="store_true", help="download the pinned revision")
    parser.add_argument("--out", type=Path, required=True, help="output directory")
    parser.add_argument("--publish-tag", help="create a GitHub release with this tag and upload the files")
    args = parser.parse_args()

    out: Path = args.out.resolve()
    if out.exists() and any(out.iterdir()):
        raise SystemExit(f"error: {out} is not empty")
    out.mkdir(parents=True, exist_ok=True)

    snapshot = args.snapshot.resolve() if args.snapshot else download_snapshot(out.parent / f".hf-{UPSTREAM_REVISION[:8]}")
    if not snapshot.is_dir():
        raise SystemExit(f"error: snapshot directory does not exist: {snapshot}")

    variants = [build_variant(out, snapshot, variant) for variant in VARIANT_MODELS]
    manifest = {
        "format_version": FORMAT_VERSION,
        "component": "ruaccent-nn",
        "upstream_repo": UPSTREAM_REPO,
        "upstream_revision": UPSTREAM_REVISION,
        "created_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "variants": variants,
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    for variant in variants:
        print(f"{variant['id']}: {variant['size'] / 1e6:.1f} MB, {len(variant['files'])} files")
    print(f"manifest: {out / 'manifest.json'}")

    if args.publish_tag:
        publish(out, manifest, args.publish_tag)
        print(f"published {args.publish_tag}")


if __name__ == "__main__":
    main()
