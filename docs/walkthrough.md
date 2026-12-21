# Serein Rune shell walkthrough

This page is the curated index for the headless visual captures of the Rune shell. The captures are produced by `tools/capture-walkthrough.sh` from the x64 tarball using Rune's own offscreen capture engine (`--scene`, `--snap`, and `--video`), so they do not depend on Xvfb, xdotool, or a window manager.

The nightly workflow runs a `walkthrough` job after the pinned build. It downloads `serein-rune-pinned-tarball`, extracts the `serein` binary, captures every scene in `tools/walkthrough-scenes.txt`, validates the bundle, and uploads the `rune-walkthrough` artifact. That artifact contains:

- `walkthrough.md` — the generated per-scene index with still and clip links.
- `channels.png` / `channels.mp4` and one pair per scene.
- `manifest.json` — scene order, capture flags, source commit, run ID, binary hash, and per-file SHA-256/size.
- `*.log` — capture output for debugging a failed scene.

Download the artifact from the latest successful `rune-nightly` run and open `walkthrough.md` locally; it contains the stills and embedded clips. Each green run commits the same bundle to the triggering branch (`main`) at `walkthrough/latest/` (MD, PNGs, MP4s, logs, and `manifest.json`), so the latest result can be read directly from the branch. The artifact is the source of truth for a run; the checked-in page is the durable index and reproduction guide. The previous `walkthrough-latest` branch is no longer updated by this workflow; delete it when you no longer need the historical snapshot.

## Scene list

The capture list is `tools/walkthrough-scenes.txt`. It currently covers the shell surfaces landed so far: chat/channels, the channel settings/Edit Channel dialog, user settings, the server menu and its notification/privacy/leave/invite dialogs, the create-thread modal, onboarding, the sign-in screen (J52), the verification challenge modal, message menu/spoiler, voice/call, forum, search, friends, threads, home/DMs, polls, components, stickers, forwarding, profile, join-server, the picker, inline edit, the custom title bar, and the Settings > General / Profile pages.

| Scene | What to look for |
| --- | --- |
| `channels` | Demo guild, channel rail, grouped timeline, composer, and member pane at the default width. |
| `channel-dialog` | Edit Channel settings dialog (M1) opened for the selected/demo channel: Overview/Permissions/Integrations pages sharing one draft, with unsaved-change guards on close. |
| `settings` | 16-page user settings shell, two-pane modal, nav, and representative controls. |
| `server-menu` | Server context menu with notification/privacy/leave/invite entries. |
| `server-settings` | Ten-page server settings shell and navigation. |
| `server-notifications` | Notification level and mute/suppress controls. |
| `server-privacy` | Per-server DM/request/activity/joining switches. |
| `server-leave` | Leave-server confirmation and pending/close behavior. |
| `server-invite` | Create-invite picker, eligible channel, friend statuses, and link actions. |
| `server-invite-settings` | Invite expiry/uses/temporary settings. |
| `thread-create` | Create-thread modal with starter-name prefill and create/cancel actions. |
| `new-message` | New Message picker: friend search, selection, 1:1 vs group create, and group recipient add. |
| `onboarding` | Rules-screening/onboarding modal over the client-core flow. |
| `verification` | Invite verification challenge (M4): idle lock card with Verify/Open Discord; Verify activates the solver (demo stays offline). |
| `menu` | Message context menu. |
| `spoiler` | Spoiler message state. |
| `voice` | Voice detail/participant surface. |
| `call` | Call demo state. |
| `forum` | Forum overview. |
| `search` | Search pane. |
| `friends` | Friends home and tabs. |
| `thread` | Thread view. |
| `home` | Home/DM navigation. |
| `polls` | Poll message. |
| `components` | Interactive component message. |
| `sticker` | Sticker message. |
| `forward` | Forward-message picker. |
| `profile` | Profile pane. |
| `profile-viewer` | Full profile viewer (M2 shell): centered modal with Board/Activity/Friends/Servers tabs; loading/empty states only until the seam carries board/activity/mutual data. Webhooks never open it. |
| `join` | Join-server flow. |
| `picker` | Emoji/picker surface. |
| `edit` | Inline message edit. |
| `titlebar` | Custom 36px Serein title bar: back/forward, offline badge, centered guild title, minimize/maximize/close. Drawn in Custom mode (the default); every other scene shows it too. |
| `settings-general` | Settings > General: title-bar mode radios (Custom / Hide Serein title bar / No title bar), launch-frame note, tray switch, and the Close app button. |
| `settings-profile` | Settings > Profile editor, reached from the own avatar/name in the user panel. |

## Reproducing locally

Use the x64 tarball from a successful run (or build it with the nightly workflow), then:

```sh
tar -xzf serein-rune-pinned-tarball -C /tmp/dune-walkthrough-bin
bash tools/capture-walkthrough.sh /tmp/dune-walkthrough-out /tmp/dune-walkthrough-bin/serein
python3 tools/check-walkthrough.py /tmp/dune-walkthrough-out
```

The script reads `tools/walkthrough-scenes.txt`, validates every scene with `--list-scenes`, captures a still and a 60-frame clip per scene with `RUNE_CPU_FIRST=only` (the runner has no GPU adapter), and writes `manifest.json` and the `walkthrough.md` walkthrough itself (stills plus embedded video). Set `WALKTHROUGH_SIZE`, `WALKTHROUGH_SCALE`, `WALKTHROUGH_THEME`, `WALKTHROUGH_FPS`, or `WALKTHROUGH_FRAMES` to change the capture contract.

## Next additions

The channel settings / Edit Channel modal now has a `channel-dialog` scene, and verification now has a `verification` scene. The same pattern applies to the profile edit, search filters, New Message/group picker, media viewer, and moderation/contact slices.

The `walkthrough` job is intentionally non-gating for product behavior: it fails if capture or bundle validation breaks, so a missing scene or a zero-byte media file is visible, but it does not assert visual pixels.
