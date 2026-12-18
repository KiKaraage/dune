# dune — Serein × Rune what-if

A what-if patch series on top of upstream [Serein](https://github.com/ViceVerse-cz/Serein) exploring a switch from the egui UI base to Rune.

This repo is the patch home, not a fork to merge. Its GitHub Actions workflow applies the series onto upstream Serein and builds x64 Linux artifacts only: a tarball and a Flatpak.

- `patches/rune/` — the maintained text-only patch series and pinned upstream `BASE`
- `assets/fonts/` — static font assets overlaid after `git am` in CI
- `tools/apply-rune-patches.sh` — fail-closed `git am` application helper
- `tools/refresh-rune-patches.sh` — upstream refresh helper; Cargo lockfile regeneration only runs in CI
- `.github/workflows/rune-nightly.yml` — pinned + canary lanes and CI-only lockfile patch artifact

See `patches/rune/README.md` for the series layout and refresh procedure.
