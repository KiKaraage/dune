#!/usr/bin/env python3
"""Validate a captured walkthrough bundle."""
from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def png_size(path: Path) -> tuple[int, int]:
    data = path.read_bytes()[:33]
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        raise ValueError(f"not a PNG: {path}")
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: check-walkthrough.py <bundle-dir>", file=sys.stderr)
        return 2
    out = Path(sys.argv[1])
    manifest = json.loads((out / "manifest.json").read_text())
    scenes = [
        line.strip()
        for line in Path(__file__).with_name("walkthrough-scenes.txt").read_text().splitlines()
        if line.strip()
    ]
    errors: list[str] = []
    if [s["scene"] for s in manifest["scenes"]] != scenes:
        errors.append("manifest scene order does not match walkthrough-scenes.txt")

    expected_size = tuple(int(x) for x in manifest["capture"]["size"].lower().split("x"))
    for entry in manifest["scenes"]:
        scene = entry["scene"]
        png = out / entry["png"]
        mp4 = out / entry["mp4"]
        for path, key in ((png, "png"), (mp4, "mp4")):
            if not path.is_file():
                errors.append(f"{scene}: missing {key} {path.name}")
                continue
            if path.stat().st_size != entry[f"{key}_bytes"]:
                errors.append(f"{scene}: {key} size mismatch")
            if sha256(path) != entry[f"{key}_sha256"]:
                errors.append(f"{scene}: {key} sha256 mismatch")
        if png.is_file():
            try:
                size = png_size(png)
                if size != expected_size:
                    errors.append(f"{scene}: PNG size {size} != {expected_size}")
            except Exception as exc:  # noqa: BLE001
                errors.append(f"{scene}: {exc}")

    if shutil.which("ffprobe"):
        for entry in manifest["scenes"]:
            mp4 = out / entry["mp4"]
            if not mp4.is_file():
                continue
            proc = subprocess.run(
                [
                    "ffprobe", "-v", "error", "-select_streams", "v:0",
                    "-show_entries", "stream=codec_type,duration",
                    "-of", "json", str(mp4),
                ],
                text=True, capture_output=True,
            )
            if proc.returncode != 0:
                errors.append(f"{entry['scene']}: ffprobe failed: {proc.stderr.strip()}")
                continue
            payload = json.loads(proc.stdout)
            streams = payload.get("streams", [])
            if not streams or streams[0].get("codec_type") != "video":
                errors.append(f"{entry['scene']}: MP4 has no video stream")
            elif not streams[0].get("duration") or float(streams[0]["duration"]) <= 0:
                errors.append(f"{entry['scene']}: MP4 has no positive duration")

    md = out / "walkthrough.md"
    if not md.is_file():
        errors.append("missing walkthrough.md")
    else:
        text = md.read_text()
        if not text.strip():
            errors.append("empty walkthrough.md")
        for entry in manifest["scenes"]:
            if f"<video" not in text or entry["mp4"] not in text:
                errors.append(f"walkthrough.md is missing video/embed for {entry['scene']}")
                break

    if errors:
        print("walkthrough check failed:", file=sys.stderr)
        for error in errors:
            print(f" - {error}", file=sys.stderr)
        return 1
    print(f"walkthrough OK: {len(manifest['scenes'])} scenes, {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
