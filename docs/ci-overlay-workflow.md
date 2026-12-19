# CI and overlay workflow

Canonical source of truth for the Rune side is `rune-overlay/` in this repo.
`patches/archive/rune/` is historical; `tools/apply-rune-patches.sh` and
`tools/refresh-rune-patches.sh` are archival helpers, not used by CI.

## Layout and application

- `rune-overlay/base` pins the upstream Serein commit.
- `rune-overlay/manifest.tsv` maps every applied destination to the base
  sha256 (`-` for new files). The applier refuses to overwrite an existing
  destination whose current sha256 differs (upstream drift) unless
  `--allow-drift` is passed.
- `tools/apply-rune-overlay.sh <checkout> rune-overlay` copies the overlay
  onto a clean checkout. New files need a manifest row; editing an existing
  file does not change the manifest.
- `tools/gen-rune-overlay.sh <source> <base> rune-overlay --exclude assets/fonts`
  rebuilds the overlay from `base..HEAD` plus uncommitted/untracked files.
  It preserves `README.md` and clears generated entries. The dune overlay is
  canonical; `serein-rune` (if present) is only a regeneration mirror — do
  not regenerate from a stale mirror.
- Fonts live in `assets/fonts/` and are copied by CI separately; they are not
  in the overlay manifest.
- CI applies the overlay and commits the result plus fonts before building.
  Flatpak's `build.py` uses `git ls-files`, so uncommitted files would be
  dropped.

## CI loop rules

- One slice per CI loop. A slice is one logical change (or one clearly
  separable group), committed and pushed, then validated before the next.
- Commit identity: `git -c user.name="KiKaraage" -c
  user.email="kikaraage@tuta.io" commit ...`.
- HARD: no local Cargo build/test/check/clippy/update/vendor, no lockfile
  regeneration, no tarball/Flatpak build. All Cargo work happens in GitHub
  Actions. Use CI logs only for fixes; never reproduce builds locally.
- The workflow now lives on and triggers from default `main`; cron is
  disabled pending owner confirmation. Do not enable cron without
  confirmation. The old default branch is `not-main`; the working branch is
  `main`.
- Watch runs in the background with no 600s tool cap:
  `gh run watch <id> --exit-status`. A foreground tool timeout SIGTERM’d a
  watcher. Observed timings: latest/main ~9m38s, pinned/Flatpak ~22m34s,
  walkthrough ~45s, publish ~8s; the pinned Flatpak build is the long pole.
  If a run is red, read the failing job/log; do not start a local build.
- The pinned lane uses `rune-overlay/base`; the latest lane tracks upstream
  main and fails closed on drift in a manifest destination. That is the
  drift signal, not a flake.
- Lockfile changes, if any, are overlay files; the old CI
  lockfile-regeneration job is gone. Patch `0007` is historical in the
  archive.

## Recent validation

The overlay migration was green on both lanes plus walkthrough/publish.
Subsequent slices are validated by their own runs; see the commit/PR history
for the current green run rather than relying on a number in this doc.