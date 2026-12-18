#!/usr/bin/env python3
"""Write manifest.json for a captured Rune walkthrough bundle."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import subprocess
from datetime import datetime, timezone
from pathlib import Path


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--scenes", required=True)
    ap.add_argument("--binary", required=True)
    ap.add_argument("--commit", required=True)
    ap.add_argument("--run-id", required=True)
    ap.add_argument("--repo", required=True)
    ap.add_argument("--size", required=True)
    ap.add_argument("--scale", required=True)
    ap.add_argument("--theme", required=True)
    ap.add_argument("--fps", required=True)
    ap.add_argument("--frames", required=True)
    args = ap.parse_args()

    out = Path(args.out_dir)
    scenes = [line.strip() for line in Path(args.scenes).read_text().splitlines() if line.strip()]
    binary = Path(args.binary)
    entries = []
    for scene in scenes:
        png = out / f"{scene}.png"
        mp4 = out / f"{scene}.mp4"
        if not png.is_file() or not mp4.is_file():
            raise SystemExit(f"missing capture for {scene}: {png} / {mp4}")
        entries.append(
            {
                "scene": scene,
                "png": png.name,
                "mp4": mp4.name,
                "png_bytes": png.stat().st_size,
                "mp4_bytes": mp4.stat().st_size,
                "png_sha256": sha256(png),
                "mp4_sha256": sha256(mp4),
            }
        )

    manifest = {
        "schema": "dune-walkthrough-v1",
        "generator": "tools/capture-walkthrough.sh + tools/write-walkthrough-manifest.py",
        "source_commit": args.commit,
        "run_id": args.run_id,
        "repo": args.repo,
        "binary": {
            "path": os.path.basename(str(binary)),
            "sha256": sha256(binary),
            "bytes": binary.stat().st_size,
        },
        "capture": {
            "engine": "rune-headless",
            "size": args.size,
            "scale": int(args.scale),
            "theme": args.theme,
            "fps": int(args.fps),
            "frames": int(args.frames),
            "flags": [
                "--scene", "--size", "--scale", "--theme", "--settle",
                "--snap", "--video",
            ],
        },
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "host": platform.platform(),
        "scenes": entries,
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"wrote {out / 'manifest.json'} ({len(entries)} scenes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
