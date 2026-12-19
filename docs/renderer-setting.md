# Renderer setting

Location: Settings > General > Graphics (three radio rows plus a
restart-required note).

Options: Automatic (default), Hardware GPU, CPU / Software.

## Mapping and semantics

- Automatic → Rune `CpuFirst::Auto`: hardware when available, CPU/software
  otherwise.
- Hardware GPU → `CpuFirst::Gpu`: prefers the hardware/GPU path; Rune falls
  back to CPU only if no GPU device can be created (documented `Gpu`
  behavior, not a silent hang). Direct-GPU/no-CPU semantics would be
  `CpuFirst::Off`; the shipped setting chooses `Gpu` and documents that
  fallback.
- CPU/Software → `CpuFirst::Only`: forces the CpuPainter at startup/idle;
  Rune still hands over for a GPU-only frame when required.

## Persistence and apply

- Persisted in `$XDG_CONFIG_HOME/cz.viceverse.serein/renderer` (Flatpak sets
  `XDG_CONFIG_HOME` to the app config dir) or
  `$HOME/.config/cz.viceverse.serein/renderer`; contents are `auto`, `gpu`,
  or `only`. Missing/invalid → Automatic.
- Read in `main` before the Rune window/renderer is created and mapped to
  `CpuFirst`; the App UI reads the same setting. Changing it requires a
  restart/next launch; there is no re-exec/self-restart. The UI says so.
- `SEREIN_RUNE_RENDERER` is a test/debug launch override (`auto`/`gpu`/
  `only`); the persisted config is the user setting.

## Flatpak interaction

The Flatpak default ICD pin (see the Flatpak runbook) is separate from this
setting. The setting changes Rune's CPU-first/GPU choice, not the ICD list.
CPU mode uses the CpuPainter; Hardware/Automatic use the pinned hardware ICD
(Intel by default). For non-Intel GPUs, override the Flatpak ICD list or use
the tarball; the setting alone cannot change the Flatpak ICD list after
launch. The tarball/native default remains Automatic/Auto; existing behavior
is unchanged.

## Tests and limitations

- Unit tests: parse/default/round-trip/`as_str` and mapping to `CpuFirst`;
  no GPU required. Config load/save is not covered by a GPU test; isolate the
  config path in any future test.
- Non-English catalogs currently carry English fallback for the three new
  renderer labels; add translations in an i18n pass. The shell's active
  language is English in this milestone.
- Save errors are ignored (the in-session selection still applies); the
  setting persists when the config dir is writable (normal on desktop and
  Flatpak).
- No new settings page/scene/walkthrough entry: the option lives in the
  existing General > Graphics page. The existing GPU/API selects remain
  stubs; the renderer radios are the effective startup setting.