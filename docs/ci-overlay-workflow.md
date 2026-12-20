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

## Daily Rune pin updater

`.github/workflows/rune-pin-update.yml` runs daily at 03:00 UTC (plus
workflow_dispatch). It reads the pinned `anomalyco/rune` rev from
`anomalyco/opencode`'s `packages/desktop/Cargo.lock` (default branch,
unauthenticated public reads) and compares it with the rev pinned in
`rune-overlay/tools/rune-shell/Cargo.toml` and `rune-spikes/Cargo.toml`.

- If the rev is unchanged, the run does nothing.
- If it changed, the workflow checks out Serein at `rune-overlay/base`,
  applies the canonical overlay, rewrites both rev lines, regenerates the
  shell `Cargo.lock` with `cargo update`, and runs the full pinned checks:
  Rune shell tests, release tarball, and Flatpak.
- Only if all checks pass does it commit the updated overlay files, the
  updated `.github/rune-pin-state.json`, and a `.github/rune-pin-update.md`
  report on `rune-pin/<rev>`, then open/update a PR. If any check is red,
  the run fails and no PR is opened. There is no auto-merge; the owner
  reviews and merges.
- The report includes the opencode commit/blob, old/new revs and crate count,
  the Rune compare/commits, the opencode Cargo.lock diff from the recorded
  commit, the regenerated shell Cargo.lock diff, the overlay diff, and check
  results. The first bump has no prior opencode commit, so its opencode diff
  notes that.
- The main build workflow's cron remains disabled; this is the only daily
  cron. The updater commits with a bot identity on the PR branch; all Cargo
  work stays in CI.
- The first updater PR (#1, rev `2c94f103`) was opened manually because the
  repo does not allow Actions to create PRs. The workflow now writes a
  concise PR body (full report committed in the branch) to stay under GitHub's
  65,536-character limit. PR #2 (rev `1eb32f6e`, run `50560205084`) supersedes
  #1 and is open for owner review/merge; main still pins `974a6c17` until one
  of them merges. While they are open, main's pin state is stale (still the
  initial rev/null), so the #2 report has no prior opencode commit.
- Flatpak cargo target cache: the manifest builds with
  `--target-dir target/rune-shell`, so the in-sandbox target is
  `tools/rune-shell/target/rune-shell`. Restoring that target still rebuilt
  every unit (warm Build Flatpak 9m25s vs cold 8m57s with a 1.35 GB restore),
  so the CI cache is disabled (`eea649b`); `build.py` keeps the corrected path
  and `--target-cache` for a future retry.