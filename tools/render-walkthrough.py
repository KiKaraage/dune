#!/usr/bin/env python3
"""Render walkthrough.md from manifest.json (the walkthrough itself)."""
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
    "titlebar": "Title bar",
    "settings-general": "Settings > General (title bar)",
    "settings-profile": "Settings > Profile",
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
        "Each section has a still and an embedded short clip. The media files",
        "live beside this page in the same artifact bundle; download the artifact",
        "and open this Markdown file locally or in a viewer that renders raw HTML",
        "video tags. The download link is a fallback for viewers that block video.",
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
                f'<video controls preload="none" src="{entry["mp4"]}" '
                f'aria-label="{scene} clip"></video>',
                "",
                f"[Download the {clip_seconds:.0f}s clip]({entry['mp4']})",
                "",
            ]
        )
    (out / "walkthrough.md").write_text("\n".join(md))

    print(f"wrote {out / 'walkthrough.md'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
