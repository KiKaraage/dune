#!/usr/bin/env python3
"""Render walkthrough.md and walkthrough.html from manifest.json."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

TITLES = {
    "channels": "Channels",
    "settings": "Settings",
    "server-menu": "Server menu",
    "server-settings": "Server settings",
    "server-notifications": "Server notification settings",
    "server-privacy": "Server privacy",
    "server-leave": "Leave server",
    "server-invite": "Create invite",
    "server-invite-settings": "Invite link settings",
    "thread-create": "Create thread",
    "onboarding": "Onboarding / rules",
    "menu": "Message menu",
    "spoiler": "Spoiler",
    "voice": "Voice",
    "call": "Call",
    "forum": "Forum",
    "search": "Search",
    "friends": "Friends",
    "thread": "Thread",
    "home": "Home / DMs",
    "polls": "Polls",
    "components": "Components",
    "sticker": "Stickers",
    "forward": "Forward message",
    "profile": "Profile",
    "join": "Join server",
    "picker": "Picker",
    "edit": "Edit message",
}


def title(scene: str) -> str:
    return TITLES.get(scene, scene.replace("-", " ").title())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", required=True)
    args = ap.parse_args()
    out = Path(args.out_dir)
    manifest = json.loads((out / "manifest.json").read_text())
    scenes = manifest["scenes"]
    clip_seconds = manifest["capture"]["frames"] / manifest["capture"]["fps"]

    md = [
        "# Serein Rune shell walkthrough",
        "",
        f"Captured from `{manifest['source_commit']}` "
        f"(run `{manifest['run_id']}`) with Rune's headless capture engine.",
        f"Viewport: `{manifest['capture']['size']}` at scale "
        f"{manifest['capture']['scale']}, theme `{manifest['capture']['theme']}`.",
        "",
        "Each section has a still and a short clip. The media files live beside",
        "this page in the same artifact bundle; download the artifact and open",
        "`walkthrough.html` for the playable gallery.",
        "",
        "## Index",
        "",
    ]
    for i, entry in enumerate(scenes, 1):
        md.append(f"{i}. [{title(entry['scene'])}](#{entry['scene']})")
    md.append("")
    for entry in scenes:
        scene = entry["scene"]
        md.extend(
            [
                f"## {scene}",
                "",
                f"![{scene}]({entry['png']})",
                "",
                f"[Download the {clip_seconds:.0f}s clip]({entry['mp4']})",
                "",
            ]
        )
    (out / "walkthrough.md").write_text("\n".join(md))

    html = [
        "<!doctype html>",
        '<html lang="en">',
        "<head>",
        '<meta charset="utf-8">',
        '<meta name="viewport" content="width=device-width, initial-scale=1">',
        "<title>Serein Rune shell walkthrough</title>",
        "<style>",
        "body{font-family:system-ui,-apple-system,Segoe UI,sans-serif;margin:0;background:#18181b;color:#e4e4e7}",
        "main{max-width:1100px;margin:0 auto;padding:32px 20px 64px}",
        "h1{margin:0 0 8px;font-size:28px}",
        "h2{margin:40px 0 12px;font-size:22px;scroll-margin-top:16px}",
        "p,.meta{color:#a1a1aa;margin:0 0 12px;line-height:1.5}",
        "img,video{width:100%;height:auto;display:block;border-radius:10px;background:#0b0b0d}",
        "video{margin:12px 0 24px;background:#0b0b0d}",
        "a{color:#7cb3ff}",
        ".meta{font-size:14px;color:#71717a}",
        "</style>",
        "</head>",
        "<body><main>",
        "<h1>Serein Rune shell walkthrough</h1>",
        f"<p class=\"meta\">Commit <code>{manifest['source_commit']}</code> · run "
        f"<code>{manifest['run_id']}</code> · {len(scenes)} scenes</p>",
    ]
    for entry in scenes:
        scene = entry["scene"]
        video = (
            f"<video controls preload=\"none\" src=\"{entry['mp4']}\" "
            f"aria-label=\"{scene} clip\"></video>"
        )
        html.extend(
            [
                f"<h2 id=\"{scene}\">{scene}</h2>",
                f"<img src=\"{entry['png']}\" alt=\"{scene}\">",
                video,
            ]
        )
    html.extend(["</main>", "</body>", "</html>", ""])
    (out / "walkthrough.html").write_text("\n".join(html))
    print(f"wrote {out / 'walkthrough.md'} and {out / 'walkthrough.html'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
