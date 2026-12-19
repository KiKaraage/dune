# dune — Serein × Rune what-if

A what-if Rune port on top of upstream [Serein](https://github.com/ViceVerse-cz/Serein).
The Rune side is a **file overlay**, not a patch series: CI checks out upstream
Serein at the recorded base, copies the canonical Rune-owned files, and fails
closed if upstream has drifted.

This repo is the overlay home, not a fork to merge. Its GitHub Actions workflow
applies the overlay onto upstream Serein and builds x64 Linux artifacts only: a
tarball and a Flatpak.

- `rune-overlay/` — canonical Rune-owned files. `manifest.tsv` maps each
  destination to the base sha256 (`-` for new files), `base` pins the upstream
  commit, and `README.md` explains the format.
- `tools/apply-rune-overlay.sh` — fail-closed overlay applier with a base-hash
  drift check (`--allow-drift` overrides for maintenance).
- `tools/gen-rune-overlay.sh` — rebuilds the overlay from a source checkout at
  the recorded base (excludes build/font noise).
- `patches/archive/rune/` — archived `0001`–`0007` patch series (history only;
  CI does not apply it).
- `assets/fonts/` — static font assets copied by CI after the overlay.
- `.github/workflows/rune-nightly.yml` — pinned + canary lanes; applies the
  overlay, runs the Rune shell tests, and builds the x64 tarball/Flatpak.

See `rune-overlay/README.md` for the overlay format and
`patches/archive/rune/README.md` for the archived series.

## Documentation

- [CI and overlay workflow](docs/ci-overlay-workflow.md)
- [Flatpak Vulkan/resize](docs/flatpak-vulkan-resize.md)
- [Renderer setting](docs/renderer-setting.md)
- [Testing/UI pitfalls](docs/testing-pitfalls.md)
- [Screen slices](docs/screen-slices.md)
- [Rune port journal](docs/rune-port-journal.md)
