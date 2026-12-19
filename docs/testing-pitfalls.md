# Rune shell testing/UI pitfalls

- Headless Runtime idle frames do not run the app poll. Tests that depend on
  poll/sync (generation reset, integrations load, etc.) must call the sync
  directly or trigger an input event; an idle `frame` alone won't close the
  dialog/request the load.
- Offscreen clickable rows: permission add/permission rows can be below the
  scroll viewport even when the window is tall. Use a test seam (open the
  add panel / set the bit through the same production helper) or scroll; do
  not assert offscreen pointer hits. M1 used test-only helpers that call the
  same `add_overwrite_target`/`set_bit` logic.
- Duplicate sibling keys: permission rows must include the group and bit in
  their keys (otherwise multiple bits collide and get `#dupN`, breaking
  lookups); don't reuse a fixed key for repeated hairlines; dedupe target
  choices (current user vs member slots) and keep role IDs distinct from
  guild IDs (the `@everyone` role id must not equal the guild id).
- Config/test isolation: the renderer setting reads
  `$XDG_CONFIG_HOME`/`$HOME`; use `SEREIN_RUNE_RENDERER` or isolate the path
  in tests, and don't write the real config in parallel tests.
- Pure setting tests need no GPU and should stay fast; keep GPU/render tests
  in the existing headless/CI path.
- Preserve regressions: modal `Transition::none()` instant open/close,
  `instant_changes()` navigation, app_id/taskbar, title-bar modes/custom
  frame, settings/profile/gear navigation. CI runs the full suite; targeted
  local runs only if the no-local-Cargo rule is lifted.