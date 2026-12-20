# Rune pin update: 1eb32f6e31fa77f8274c1f03f22a0182d0b825f7

- Opencode default branch lockfile: `packages/desktop/Cargo.lock` at commit `` (blob ``).
- Rune rev: `974a6c17c2a99c0d04e817ebe3fb7d29394bd37b` -> `1eb32f6e31fa77f8274c1f03f22a0182d0b825f7`.
- Direct Rune crates in opencode's lockfile: 81.
- Rune compare: ahead_by 446; <https://github.com/anomalyco/rune/compare/974a6c17c2a99c0d04e817ebe3fb7d29394bd37b...1eb32f6e31fa77f8274c1f03f22a0182d0b825f7>.
- Full pinned checks (tests, release tarball, Flatpak) passed in this run.
- Full report: `.github/rune-pin-update.md` in this branch (opencode Cargo.lock diff, regenerated shell Cargo.lock diff, overlay diff, and all Rune commits).

## Rune commits (latest 20)
- 019d4aa7 fix(text-fonts): check PingFang outline tables via CoreText (#10059)
- d96e6e5a fix(rune-image): honor AVIF CICP gamut tags and PQ/HLG tone mapping (#10057)
- bf0360af perf(a11y): Windows UIA query-silence dormancy and web spatial-motion deferral (#10062)
- b1ca86fe perf(a11y): skip static Role::TextRun fan-out on Windows without a screen reader (#10072)
- 1639ef32 fix(rune-el,rune-runtime): standalone selection_copy_html, InlineImage::help, Paragraphs trailing, and virtualize docs (#10068)
- 5f6b7822 feat(render): add renderer-aware BlurPolicy and Cx::blur_allowed (#10053)
- 1cb958b0 fix(native_view): apply enclosing rounded ancestor clips (#10060)
- 981ce4a3 fix(android): add CPU fallback and render error callback on Vulkan failure (#10063)
- 9c66617a fix(win32): render El::help tooltips in an owned layered popup HWND (#10066)
- 73448f07 fix(rune-wgsl): reject unimplemented enable subgroups directive (#10080)
- 6daa9fce fix(web): set translate="no" on [data-rune-a11y] mirror root (#10081)
- 989ac65d fix(rune-runtime): allow retained_only splice for surviving focused non-input controls (#10073)
- 65818fee fix(a11y): add indent_with_tab opt-out for rich text fields (#10078)
- 15f6a42f perf(rune-render-fx,web): minify inline FX WGSL on wasm32 and add esbuild/--build-std to web-build.sh (#10074)
- cf74e270 feat(rune-media-av): add Recorder production controls (#10061)
- 05506b32 feat(rune-gpu): restore backend-neutral RenderBundle API (#9785) (#10056)
- 0e5da4f8 perf(text-raster): raise non-wasm32 steady glyph atlas page caps to 4/5 (#10084)
- d4c7cd09 perf(rune,paint,runtime,el): gate wasm32 paint checks and optional subsystems (#10055)
- 835304d3 feat(apple): gate private Apple APIs behind apple-private-apis (#10069)
- bb20f4a0 feat(web): add JavaScript-facing island API and React host example (#10087)
