# Rune overlay

Canonical Rune-owned files for the Serein × Rune what-if. CI checks out
upstream Serein at `base`, copies this tree over it with
`tools/apply-rune-overlay.sh`, copies `assets/fonts/`, and builds/tests.

## Layout

- `base` — upstream Serein commit the overlay is pinned to.
- `manifest.tsv` — one row per destination: `<dest>\t<base-sha256|->`.
  `-` means the file did not exist at the base (new file). The header lines
  record the base and the source commit used to generate the overlay.
- Files mirror their destination paths in the Serein checkout.
- `README.md` — this file (not applied to the checkout; dune-side docs).

## Apply

```sh
bash tools/apply-rune-overlay.sh <serein-checkout> rune-overlay
```

The applier requires a clean checkout and fails closed if an existing
destination's sha256 differs from the manifest base (upstream drift). Use
`--allow-drift` only for deliberate maintenance, and regenerate the manifest
afterwards. `--diff FILE` writes a diff of the applied tree.

## Regenerate

From a canonical source checkout at the recorded base:

```sh
./tools/gen-rune-overlay.sh <source-tree> <base> rune-overlay --exclude assets/fonts
```

The generator includes `base..HEAD` plus uncommitted/untracked files (excluding
the given paths) and writes the manifest/base. It preserves this `README.md`
and clears previously generated entries. Keep `assets/fonts` out: fonts are
static assets copied by CI separately, and build outputs are ignored.

## M1 status

The Channel dialog (M1) is in the overlay: create/edit/duplicate/delete channel
or category, Overview/Permissions/Integrations, the permission editor
(@everyone/role/member, tri-state Allow/Inherit/Deny), delete confirmation,
integrations load/copy/delete/create-webhook and scoped admin handback, reset/
discard, and generation-reset close. The 9 targeted `channel_dialog` tests pass
in the canonical tree and in an overlay-applied clean-base tree. Commands are
drained/logged, not executed. Known gaps: forum tag add/rename/remove uses
id-0 for new tags; integrations are webhooks-only (no app editor/follows); no
full egui parity.

## Archived patches

`patches/archive/rune/` holds the old 0001–0007 series for provenance. CI does
not apply it; the overlay is authoritative.