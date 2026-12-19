# Rune pin update: 2c94f103df6ab0b6efc586820c396bac24b734d7

- Opencode default branch lockfile: `packages/desktop/Cargo.lock` at commit `c3a0e3dea16b4a11c63dc232bf05edd1338c2d85` (blob `f70b5be4d4aaee62b3895fa378d92cf6c9deae39`).
- Rune rev: `974a6c17c2a99c0d04e817ebe3fb7d29394bd37b` -> `2c94f103df6ab0b6efc586820c396bac24b734d7`.
- Direct Rune crates in opencode's lockfile: 81.
- Rune compare: ahead_by 442; <https://github.com/anomalyco/rune/compare/974a6c17c2a99c0d04e817ebe3fb7d29394bd37b...2c94f103df6ab0b6efc586820c396bac24b734d7>.

## Rune commits
- 4cba9d5a feat(media-surface,present): expose sampled surface frame IDs on FrameEncoded (#9953) (#10043)
- 4042099d feat(rune-el,rune-runtime): add WheelForward options and Tx::forward_wheel_with (#10044)
- f6ccb09d fix(rune-wgsl): emit scalar-pointer stores for shared MSL vector components (#10064)
- da70e9db feat(gpu,wgsl): add rune-wgsl-gpu bridge crate with public install() (#10065)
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
- efca0b55 feat(chrome): add El::modal_exempt and SplitView/Page/Toolbar window_drag (#10071)
- 0857b4b4 perf(motion,layout,runtime): skip unpresented resting cascade emits and pool commit scratch (#10089)
- bda97d85 feat(media-surface,staging): accept opaque RGBX/BGRX and padded-row ByteFrames (#10076)
- 60cc4d61 chore(docs): regenerate docs/api-index.md (#10108)
- 7f25911b perf(paint): recycle staged Shape buffers across loop_step splices (#10085)
- b7225a80 perf(rune-runtime-paint): scope rigid_corr dot-cycle guard and admit non-atlas subtrees (#10088)
- 995c1fd7 perf(rune-text): keep plain ASCII fast path on Windows and pretty wrap (#10090)
- 4fd4e01a perf(rest): allow idle rest during ambient-only loop draws (#10091)
- 47bd2f3d perf(rewind): eliminate tape shrink sawtooth, memoize scans, and recycle remap chunks (#10093)
- 05bbe92a perf(rune): scope retained chrome splice, memoize by scrollport, and skip Hold on guaranteed-draw quiet frames (#10096)
- 835ae21a perf(rune-runtime-paint): scope remaining PaintKeep global gates (#10097)
- a24f3d93 perf(present,host): release idle bridge buffers faster, inline stage scope guard, and drop no-op a11y scopes (#10110)
- 75e47922 perf(runtime): bound hover descendant picking, cache Tx focus Rc, and recycle ActionQueue (#10112)
- 1d18ad51 perf(text,paint): clamp retained by_line fill and defer wrapped mono lines (#10092)
- c138d0ae perf(rune-runtime,rune-motion): replace remaining O(N) apply/mount scans and add Scene::presence_gen (#10099)
- ab41be8f perf(shape): store gradient Op payloads in a contiguous Shape side arena (#10105)
- 391d60af perf(rune-runtime-paint): patch repeating opacity sequences and P_FILL tracks in place (#10106)
- 5e7c0a1c perf(rune-runtime): scope parked virtual-window scroll check to target viewport (#10107)
- e84438bd perf(rune-runtime): skip redundant geometry clears and reused text_epoch scans on rebuild (#10114)
- c2bbeee2 perf(rune-el,rune-runtime): reuse nested memos and cut memo scans in retained splice (#10102)
- c2d90bfe perf(damage): back off fruitless scroll voting, replace FNV-1a, and skip redundant diff/cull (#10104)
- eb14bfae perf(rune): improve PoseOnly scroll admission and survival (#10113)
- c7d778ee perf(dx12): fold present barrier into main submit and reuse dirty-rect scratch (#10086)
- b46159fd perf(runtime,host,el): outline RuntimeCore drop and reuse virtual_rows with_key scans (#10079)
- 613d1bc4 perf(rune-runtime,rune-text): scope parked Rc seeding and promote parked text layouts (#10111)
- 98e46814 feat(rune-notify): add interruptions_allowed() to read OS DND/Focus state (#10098)
- 3554e7da feat(rune,rune-el,rune-highlights): add erased Tx dialogs/URLs and component hooks (#10067)
- 3640fa19 feat(update,cli): guard Windows MSIX self-updates and add --appinstaller-url (#10094)
- 1b8ae316 perf(rune-runtime-paint): accept clean intervals crossing adjacent in-place reuse spans (#10103)
- 878028f3 feat(gpu,wgsl,vk-ffi): emit native SPIR-V f16 and offer Vulkan SHADER_F16 (#10100)
- 0114b0d8 fix(rune-wgsl): reject unknown and unsupported @builtin names (#10116)
- d5cddc72 feat(capture): add Tx::capture_subtree_with (scale, rect, tiling) and Pixels::to_png (#9905) (#10109)
- 770d5997 fix(win32,ime): place Korean IME preedit caret after composing syllable (#10118)
- 2dca1ef0 feat(rune,rune-core): add cross-target task::ComputeModule handle (#10124)
- e80d5dfb feat(runtime,host): add UI-thread stall watchdog and commit-budget diagnostics (#10095)
- 66a2acad perf(a11y): offload desktop accessibility commits to lazy rune-a11y worker (#10075)
- d26c420e fix(rune): put Windows host-hook bootstrap constructor in .CRT$XCU (#10129)
- 9ac90448 fix(i18n,core): resolve UN M.49 numeric region tags in date formats (#10130)
- 01fb7027 feat(rune-update): add injectable SignatureVerifier and DigestProvider traits (#10125)
- 5f19c186 feat(present,perf-monitor): report and count retired input on skipped frames (#10133)
- 48882d7d feat(media-av): list audio output devices, pin AudioOutput, and route Player (#10101)
- 5edcd64d perf(rune-text-fonts): mmap Apple MobileAsset system font payloads (#10126)
- c2faad0d fix(rune-hunspell): ignore trailing variation selectors in UTF-8 flags (#10132)
- bd4d3597 feat(ci): add zero-cargo public-API snapshot for rune-headless and rune-kit-core (#10127)
- 4bd6d8b5 perf(rune-el): hash StableKey paths with single-pass 8-byte dual-lane digest (#10137)
- e6116564 fix(macos,gpu): defer Intel-only GPUs to CpuPainter on macOS >= 26 under Auto (#10119)
- 6ac52900 fix(a11y,macos): bind MacEventDiff specs before self.publish (E0502) (#10139)
- 13c3fb5f fix(wayland,kit): add text_drag_and_drop opt-out, forward kit drop switches, and skip unmatching offers (#10128)
- 0062af7d test(rune): snap opacity updates with tx.instant() in close_ineligible_memo test (#10140)
- b570a9f3 feat(rune-media-av): WebVTT text tracks (captions) on native Player backends (#10134)
- 6ca56287 feat(rune,rune-kit-core): verify wasm worker BLAKE3 and math asset SHA-256 digests (#10135)
- aa7f360c perf(rune): align stick_bottom notch-1 WheelEase admission across retained paint (#10142)
- 8fba5ae9 perf(rune-runtime): skip node_is_secure_in parent walks in solve_inner when tree has no secure nodes (#10138)
- 7eb22a8f perf(rune-render-core): tighten prepare occlude, hoist, and block-hash hot paths (#10145)
- 6dbad4d4 chore(docs): regenerate docs/kit-api-index.md after #10128 (#10147)
- 7a45b823 perf(paint-keep): gate SCAN_CLEAN on prev keep and classify Other misses (#10141)
- 6c683462 test(a11y): pair worker test Gate Condvar with a single Mutex (#10144)
- a8f14a8f perf(dx12): fold predicted first-use barriers into main list and bind heaps lazily (#10148)
- 2bf4360b perf(dx12): eliminate steady-state submit heap allocations and redundant locks (#10149)
- aadb8abe perf(rune-el): cache ZST handler closures and pool HandlersMid/HandlersRare (#10154)
- c82d1c12 perf(rune-runtime-paint): coalesce shifted hover siblings and fast-reject offscreen skip (#10155)
- 8aadd71e perf(rune-runtime-paint): unblock fill/sequence fast paths under Rewind and recycle scratch (#10156)
- 65b0d9ae feat(panic): add view-only panic_boundary and recover_panic_at (#10131)
- 6bc1e3b4 feat(rune-media-av): add Player::web_custom hook and fail fast on Windows remote HLS (#10146)
- 7b2eff20 perf(text,paint): hoist Windfoil outline run lookups, reuse cached_ink, and drop deco scratch allocs (#10157)
- f7f88994 perf(rune-runtime): reuse plain nodes with identical handlers and small nested containers (#10159)
- 8f948926 feat(media-av): add AudioDeviceWatcher and Linux Player output routing (#10151)
- 1a2f6860 perf(rune-runtime): skip idle paint on live_range_value-only updates (#10164)
- 051cfd1b feat(layers): add El::layer_filter and opt-in El::layer_mips (#10136)
- e323a403 feat(rune): validate WasmWorker zero-import contract and optional rw_abi() before init (#10153)
- 9e56d786 fix(a11y): lazily expand Windows static TextRuns on TextPattern query (#10163)
- c2c3a155 perf(rune-layout,rune-runtime): raise active LayoutStore compact threshold to 3x and compact at rest (#10161)
- 66384662 feat(ios,el): add El::writing_tools and runtime-probed UIWritingToolsCoordinator (#10160)
- 25540f21 perf(rune-el): avoid allocating TextRare on empty text_highlights and text_decorations (#10167)
- 0f7b5687 perf(a11y): trailing 150 ms settle debounce, focus/announce fast paths, and pre-build defer (#10040)
- d3b3f3f7 perf(pose-scroll): certify strictly-clamped sticky_top and pinned_headers (#10166)
- b7061d2f perf(a11y,shell,rune): gate dead native host hooks off lean wasm32 builds (#10170)
- 89671a9c feat(selection): support copy-only drag of selected read-only text (#10169)
- ceacfa91 perf(rune-runtime): fall back to committed tree on first-time layout reads (#10175)
- 320de0dd feat(media-av,objc,rune): add MediaPermission, Camera device listing, and FakeCamera (#10162)
- fe4df510 fix(rune-image): emit compliant AVIF test fixtures and decode prem AVIF on Apple ImageIO (#10158)
- 90588d04 feat(rune-media-av): expose unsmoothed RMS level on Recorder (#10176)
- c8e713a3 fix(media,render,host): forward active HDR target headroom and add opt-in wayland-hdr10 (#10171)
- aa036990 test(rune): keep auto-vp key outside memo and snap updates in close_ineligible_memo_for_auto test (#10179)
- ddb0a030 perf(rune-runtime): splice parked virtual lists on matching instant scroll_key_to (#10174)
- 0eedea4f feat(ios,el): add El::on_adaptive_glyph callback bridge for Genmoji (#10177)
- c6a756e6 perf(a11y): add range_value_only fast path for live_range_value updates (#10181)
- 719168fd test(rune): add GrowthSpec to virtual_rows sticky pose test (#10184)
- ecb56a99 feat(media-av,rune): add screen capture API, fake backend, macOS ScreenCaptureKit, and web getDisplayMedia (#10182)
- 9e876035 perf(render,host): disable partial damage and CPU occlusion on discrete GPUs (#10186)
- 59abf717 fix(perf-monitor): set memory.primary to anonRss on Windows exports (#10187)
- 7f1aeede perf(dx12): inline lazy-init slots and cache swapchain default views (#10189)
- a38a2dff perf(rune): decouple frame-profile from tooling (#10188)
- 95bb1eb0 feat(a11y): support delegated text selection and editing actions (#10180)
- f563d365 perf(rune-render-core): collapse redundant Renderer::prepare instance scans (#10191)
- 332c6020 perf(markdown): enable verified-doc ChunkIndex, keyed root memo, and single-pass hints (#10193)
- 194e5f90 perf(rewind,runtime-paint): unblock scroll/offset fast paths and refcount tape slots (#10194)
- 2b8afc8b fix(a11y): fix settle cooldown, growth Frame-0 sync, and stale a11y tests (#10185)
- 5bec5b9b perf(rune-text,rune-font): support GPOS VariationIndex deltas in AsciiShapeTable and normalize shaper keys (#10190)
- c6be1abd perf(rune-runtime-paint): drop global tree_order, has_sticky, modal, and clip_fade PaintKeep kill switches (#10196)
- c9892ca7 perf(rune-sha): add x86_64 SHA-NI and aarch64 SHA2 SHA-256 acceleration (#10199)
- aa93c07b perf(rune-el,rune-runtime): right-size EL_POOL caps and add periodic adaptive trim (#10200)
- 66abdd83 perf(rune-runtime): trim O(N) prune/release loops and key-dispatch path alloc (#10192)
- 8f395144 test(a11y): check inherited-secure flags in secure portal test (#10202)
- dd58fdca perf(dx12): add ID3D12PipelineLibrary cache and Windows disk persistence (#10195)
- 847d3e35 perf(pose-scroll): certify root vertical scroll_fade via flat-backdrop scrims (#10183)
- e55f2533 perf(rune-highlights): add opt-in wasmi backend and gate generated lexers (#10204)
- 6a4bb2e1 perf(rune-runtime,rune-layout): unlock optimistic retained subtree layout and scope OOF/popover refits (#10197)
- 8a745a34 perf(rune-update): skip redundant Windows swap hashes and WinVerifyTrust, remove txf.sys gate (#10198)
- 79fceb49 perf(rune-text): track probationary layouts in 4-bucket ProbRing (#10203)
- e713b2a1 perf(rune-el): generation-bucketed cold wheel for keep_memo_since (#10201)
- 9c4ba7fa perf(rune-text): guard shaper retained-byte walk, box rare ShapedParagraph tables, and recycle owned single-paragraph prev (#10206)
- ab9fd400 perf(virtual-list): lower default overscan to 0.75 with adaptive lead and idle tail fill (#10207)
- 27f721cc fix(pose-scroll): allow below_sticky outer clip at or above header bottom (#10211)
- 4bcab786 feat(media-av): add Windows screen capture via WGC and Win32 enumeration (#10209)
- 4cb7c47f perf(rune-runtime): patch dirty DEFERRED_OFFSCREEN plain text leaves in place (#10205)
- 6240e0fd perf(rune-text): admit common UI punctuation to the ASCII fast path (#10212)
- e1f2ed33 perf(virtual-list): add 2D column windowing for virtual_grid (#10214)
- 1ba92c65 perf(rune-layout,rune-runtime): add LayoutStore partial commits and same-size in-place Retained fast path (#10213)
- 54df885e feat(media-av,rune): add Apple, web, and fake live camera capture into NativeSurface (#10208)
- 156e2f70 fix(rune-text): use lazy .then in punct audit neighbor indexing (#10218)
- d2185037 perf(markdown): allow keyed link_help, link_favicon, diagram_frame, and code_wrap in root memo (#10219)
- f2af18af feat(media-av): add Linux screen capture via ScreenCast portal and PipeWire (#10216)
- a605a5dd perf(rune-update): write Windows apply-timing.json and unify update-restart telemetry (#10217)
- db554fd4 perf(layers): add 1.5x geometric growth headroom for growing uncached targets (#10222)
- 8dd680db perf(virtual-list): splice pure prepends and sync extents incrementally (#10226)
- 7fa23d3a perf(rune-runtime-paint): skip retained scrollport capture during active arm-blocking motion (#10225)
- e3ce31b3 feat(media-av): add Windows and Linux live camera capture (#10223)
- 02e5210e perf(rune-layout,rune-runtime): persist child arena and keep parked LayoutStore slots resident (#10221)
- 521264d3 fix(tray): update open macOS menu in place on set_menu (#10220)
- fa30b63b test: align overscan, idle-wake settle, and dead_children assertions with #10207 and #10221 (#10229)
- 72e67dfd perf(dx12,rune-staging,rune-host): eliminate steady-state encode, upload, and staging allocs (#10233)
- a894c156 perf(dx12,host): offload Present1 to PresentWorker and use FLIP_DISCARD (#10232)
- d6984995 test(kit): fix 3 markdown test expectations (bidi isolates, #9381 clip, #10169 drag) (#10238)
- b69e43f0 perf(dx12): share one preamble command list across upload, lazy-init, and state barriers (#10241)
- 71fa3541 perf(rune-runtime-a11y): retain walk-cache scratch under 2x hysteresis and persist CSR key index (#10228)
- 76a20d06 fix(macos,gpu): widen Intel-only CpuPainter fallback to macOS >= 13 (#10235)
- 2955c022 perf(rune-layout,rune-runtime): drop Node.local and Node.inset_idx (136 B -> 120 B) (#10239)
- 1cbb404c fix(growth,scroll): stabilize staged fold-to-streaming handoff, collapse, and retained-splice keeps (#10242)
- 747b8bb7 perf(a11y): emit in-place BatchGeomPatch and reuse build/mailbox scratch (#10245)
- 8473613a perf(virtual-list): make virtual_rows prefix bootstrap demand-driven (#10230)
- 8bd88bce fix(rune-text-raster): cap grayscale CJK Mono hinting at 16 ppem (#10246)
- 65472095 fix(rewind): require neighboring frames before flagging clip jumps (#10248)
- 8a0a7bd7 fix(rune-text-fonts): align CJK PingFang fallback order with Apple cascade (#10247)
- 43fe3302 perf(rune-runtime): preserve NodeIndex and cache live_size indices in place (#10251)
- 1a78d86a perf(rune-runtime): park and warm-splice virtual lists with deferred overscan (#10250)
- 0f5d224f perf(render): add SpatialNode table buffer and group-0 binding 7 (#10210)
- e18b7a65 feat(text): rasterize Apple hvgl-only fonts via CoreText (#10249)
- 85ff08c8 fix(web): pin offsetX/offsetY on forwarded pointer and wheel events (#10253)
- f74d57db fix(rune-runtime): gate deferred text patch before memo eviction and snap instant animated sizes (#10254)
- 2c4d5074 perf(rune-runtime-paint,rune-runtime): add bounded PaintKeep frame bank for cross-tab reuse (#10240)
- b47dae14 test(rune): align 25 runtime unit tests and unkeyed test wrappers (#10255)
- e469516f perf(rune-el): remove #[inline] from large pool and ElColdSlot drop/clone helpers (#10259)
- 37b50b89 perf(rune-runtime-paint): skip poisoned inh hashing and bulk-copy zero-delta PaintKeep recs (#10257)
- 3e3f222b fix(virtual-list,rewind): scope prefix scroll blockers and fix 3 tests (#10258)
- e2ba11b8 perf(rune-host): pace AutoVsync unchanged drops and stamp unchanged telemetry (#10260)
- 9fefff12 perf(rune-el): remove #[inline] from cold-slot recyclers and drop_el cascade (#10266)
- 1c56d3fd fix(rune-text-fonts): split HK (HK->TC->SC) and MO (MO->TC->SC) PingFang fallbacks (#10267)
- a1fcfba7 perf(rune-runtime-paint,rune-runtime): unblock PoseOnly for stationary inner scroll fades and skip redundant trait/growth scans (#10268)
- 06a552e7 perf(rune-gpu): skip redundant Vulkan texture zero-init on full overwrite (#10269)
- 0d3b016b fix(rune-runtime): invalidate unhydrated incremental copy on reorder (#10270)
- 17be09df perf(rune-update,rune-host): buffer Windows apply log and use event-driven ready wait (#10272)
- 0a03ac92 perf(dx12): cap descriptor heap to required limits and trim upload ring (#10274)
- f33ab874 perf(rune-text): build UI punctuation ASCII fast-path table lazily (#10275)
- a3f59f27 perf(rune-gpu): batch direct Vulkan queue writes into the next submit (#10273)
- f97cd6d6 feat(rune-notify): implement open_settings() on Android (#10278)
- de6267d6 perf(render): add tagged spatial_id evaluation across shaders and CPU renderer (#10265)
- fbd96d4d perf(runtime): drop Node.target into TreeState::root_origins (120 -> 104 B, EG2-PR5) (#10282)
- 3f6455a3 test(virtual-list): settle Frame-0 overscan fill before update_retained assertion (#10284)
- 295c17c7 android: wire rune-notify lifecycle, permissions, and tap intents (#10281)
- d9d00b2b perf(rune-text): share GSUB and GPOS ASCII audit results across weights (#10286)
- 2302f0d9 test(rune): fix atlas reuse in spatial_node_tests and 4 stale runtime assertions (#10295)
- cabd3fb6 test(web): select canvas[data-rune-canvas] in web-input-smoke (#10297)
- 239ec1d0 fix(android): add single-key TLS bank and migrate top 8 crates (PR 1) (#10294)
- cbe16cce refactor(runtime): add NodeSlot alias and intrusive SlotTopo shim (EG2-PR6) (#10299)
- 382ac6e9 perf(runtime): add gated SpatialTree and content-local emission (EG1-PR3) (#10296)
- 36b64af4 perf(shape): index compound ear_clip_ring and keep dense drags in hybrid mode (#10298)
- 02098eed test(rune): seed fresh atlas on remaining spatial_node_tests and settle resized grid (#10312)
- 4bfe8831 feat: add opt-in static-html-snapshot feature and StaticHtmlError::FeatureDisabled (#10307)
- 3eb60f31 fix(android): migrate remaining TLS statics and add CI guardrails (PR 2) (#10310)
- dd0cc571 fix(web-build): guard default wasm-opt -Oz by transfer size and add --opt-by raw (#10308)
- 2210fdf5 feat(android): expose touch-event-to-presentation latency via FrameObservation (#10311)
- 682ec89d fix(web): keep opaque timer handles and capture cancel functions at registration (#10313)
- 9f48d24b fix(text): fall back to CoreText URL descriptors for Apple hvgl fonts (#10314)
- 9858691e perf(input,paint): spatial_id inverse hit-testing and zero shift_instances on pure scroll (EG1-PR4) (#10316)
- 594fa750 refactor(runtime): decouple preorder consumers in selection/virtual_list/motion/a11y (EG2-PR7B) (#10315)
- 9cc02d77 fix(markdown): opt windowed vblocks/tables out of inherited whole_rows (#10322)
- bf254e25 feat(web): parallelize split chunk compile, add --dual-gpu preloads/deprecation, and update WebGL2 docs (#10320)
- 30689d80 perf(render): persistent per-chunk GPU upload slices for 48 B pure scroll (EG1-PR5) (#10324)
- 70b8b650 refactor(runtime): decouple preorder consumers in input/scroll/elements/frame (EG2-PR7A) (#10325)
- 6db8fa97 fix(runtime): sync SlotTopo across drag preview swap and stale-topo elements() scan (#10327)
- 7485ddec fix(web-build): strip CR bytes from python3, wasm-bindgen, and rustup stdout (#10328)
- 2191eb32 fix(web): target canvas[data-rune-canvas] in web smoke scripts (#10302)
- 4c426d10 perf(virtual-list): bound VirtualFill instant-pose span, share budget, and gate explicit overscan tail (#10321)
- 5748afe1 fix(paint-keep): eliminate fractional-zoom stick-bottom mismatches (#10329)
- 0d989f94 perf(render): sticky SpatialTree cull window, smooth-glide pure scroll, and soft-fade parity (EG1-PR5B) (#10330)
- b135f58f fix(render): decode tagged Instance::kind() in runtime, paint, and host (EG1-PR5C) (#10332)
- 7a919529 test(render): use Instance::kind() instead of raw params[1] == KIND_* in tests (EG1-PR5E) (#10335)
- d8452f85 perf(render): cull text glyphs against node_vp inside spatial NO_CLIP scopes (EG1-PR5D) (#10337)
- 98390fee fix(web): track IME caret and selection inside preedit (#10346)
- 89439bfb perf(macos): offload unobstructed hard-blinking carets to Core Animation (#10334)
- 3ee4d58f fix(runtime): apply spatial_offset_xywh on window-space paint.drawn reads (EG1-PR5F1) (#10352)
- ed89ead0 fix(web): measure non-joining CJK and fullwidth punctuation individually in platform_face (#10355)
- 6b550695 fix(paint): sync spatial offscreen sids, spill cache layers, and refresh pure-scroll hover (EG1-PR5F3) (#10354)
- 5de132dc fix(runtime,a11y,paint): spatial offsets for a11y, input, native_view, and rest visibility (EG1-PR5F2) (#10353)
- f4a78752 fix(runtime): preserve focus on offscreen virtualized non-input controls (#10349)
- efabe33d test(web): use Runtime::update and pre-frame web_edit_context in mirror tests (#10356)
- d0bb640a fix(runtime,paint): close remaining spatial-node parity gaps (EG1-PR5G) (#10358)
- 47f36505 test(render): pass spatial_nodes to CpuScene and update spatial-unaware test helpers (EG1-PR5H) (#10359)
- a2c59a47 fix(runtime,paint): exact spatial drawn offset, steady hit_geom_gen, and remaining spatial parity (EG1-PR5I) (#10362)
- e738e3bf perf(procwatch): shard Counting allocator counters across 128-byte-aligned slots (#10363)
- df92b734 perf(render): enable RUNE_SPATIAL_NODES by default and disable auto-PoseOnly (EG1-PR6) (#10326)
- dbc123fe perf(runtime,kit): warm-splice parked subtrees with nested virtual_rows (#10361)
- 61ddc2eb fix(kit): keep floating SplitView sidebar and toggle below modal dialogs (#10350)
- 811f41ae test(web): preserve focused flag when replacing TextEdit in clamped mirror tests (#10367)
- 0e644dd1 android: implement Tx::share with Intent.createChooser and RuneShareProvider (#10365)
- 66e15b2a perf(damage): O(dirty) damage rects and exact ScrollBlit hints from PaintKeep + SpatialNode (EG1-PR7) (#10368)
- 47da6993 refactor(a11y): decouple preorder consumers in rune-runtime-a11y onto SlotTopo (EG2-PR7C-a) (#10369)
- 210931cb refactor(paint): decouple preorder consumers in rune-runtime-paint core onto SlotTopo (EG2-PR7C-b) (#10370)
- d58f7ea8 fix(paint): gate CA host caret offload on !spatial.has_open() (#10371)
- e084a4c4 docs(rune-present): clarify FrameEncoded timing with PresentWorker offload (#10380)
- eb4f4795 Android: distinguish Choreographer frame start from expected presentation time (#10381)
- b8a1011e fix(linux): defer within_app promised-file drag writes until accepted drop (#10379)
- 7c8a6e63 perf(runtime): skip P_HOVER tracks for resting unchanged hover_motion nodes (#10384)
- 90fe8dce perf(rune-image): linear-time cached GPU atlas upload budgeting (#10385)
- 2c94f103 image: support pre-validated default SVG text fonts in ImageCache (#10382)

## opencode Cargo.lock diff
```diff
_No previous opencode commit recorded; first bump._
```

## Regenerated shell Cargo.lock diff
```diff
--- /tmp/old-shell-Cargo.lock	2026-12-19 22:20:54.146466554 +0000
+++ rune-overlay/tools/rune-shell/Cargo.lock	2026-12-19 22:35:49.756001891 +0000
@@ -1037,7 +1037,7 @@
 [[package]]
 name = "procwatch"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1141,7 +1141,7 @@
 [[package]]
 name = "rune"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1173,7 +1173,7 @@
  "rune-runtime-a11y",
  "rune-runtime-paint",
  "rune-shape",
- "rune-shell 0.0.1 (git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b)",
+ "rune-shell 0.0.1 (git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7)",
  "rune-spell",
  "rune-staging",
  "rune-text",
@@ -1190,7 +1190,7 @@
 [[package]]
 name = "rune-a11y"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-dbus",
@@ -1201,17 +1201,12 @@
 [[package]]
 name = "rune-alloc"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
-
-[[package]]
-name = "rune-brotli"
-version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-codecs"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-deflate",
 ]
@@ -1219,10 +1214,11 @@
 [[package]]
 name = "rune-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
+ "rune-alloc",
  "rune-json",
  "rune-motion",
  "rune-time",
@@ -1234,7 +1230,7 @@
 [[package]]
 name = "rune-cpu-boot"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1247,7 +1243,7 @@
 [[package]]
 name = "rune-dbus"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "rune-core",
@@ -1256,12 +1252,12 @@
 [[package]]
 name = "rune-deflate"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-devtools"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1289,7 +1285,7 @@
 [[package]]
 name = "rune-edit"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "rune-core",
@@ -1300,7 +1296,7 @@
 [[package]]
 name = "rune-el"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-a11y",
@@ -1322,15 +1318,16 @@
 [[package]]
 name = "rune-font"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
+ "rune-alloc",
  "rune-unicode",
 ]
 
 [[package]]
 name = "rune-gpu"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1351,7 +1348,7 @@
 [[package]]
 name = "rune-headless"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune",
 ]
@@ -1359,7 +1356,7 @@
 [[package]]
 name = "rune-host"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1398,12 +1395,12 @@
 [[package]]
 name = "rune-hunspell"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-image"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-codecs",
@@ -1417,20 +1414,21 @@
 [[package]]
 name = "rune-json"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-justify"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-kit-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune",
+ "rune-core",
  "rune-headless",
  "rune-motion",
  "rune-unicode",
@@ -1439,16 +1437,17 @@
 [[package]]
 name = "rune-layout"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-media-av"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
  "rune-core",
+ "rune-dbus",
  "rune-gpu",
  "rune-image",
  "rune-media-surface",
@@ -1460,7 +1459,7 @@
 [[package]]
 name = "rune-media-surface"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1475,17 +1474,20 @@
 [[package]]
 name = "rune-motion"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
+dependencies = [
+ "rune-alloc",
+]
 
 [[package]]
 name = "rune-objc"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-paint"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "rune-core",
@@ -1495,7 +1497,7 @@
 [[package]]
 name = "rune-present"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1507,7 +1509,7 @@
 [[package]]
 name = "rune-preview"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "rune-json",
@@ -1516,7 +1518,7 @@
 [[package]]
 name = "rune-render-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1535,10 +1537,11 @@
 [[package]]
 name = "rune-render-fx"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
+ "rune-alloc",
  "rune-core",
  "rune-gpu",
  "rune-image",
@@ -1554,7 +1557,7 @@
 [[package]]
 name = "rune-runtime"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1578,7 +1581,7 @@
 [[package]]
 name = "rune-runtime-a11y"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-a11y",
@@ -1594,7 +1597,7 @@
 [[package]]
 name = "rune-runtime-paint"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1616,7 +1619,7 @@
 [[package]]
 name = "rune-shape"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
 ]
@@ -1639,7 +1642,7 @@
 [[package]]
 name = "rune-shell"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1666,7 +1669,7 @@
 [[package]]
 name = "rune-spell"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "procwatch",
@@ -1682,15 +1685,16 @@
 [[package]]
 name = "rune-staging"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
+ "rune-core",
  "rune-gpu",
 ]
 
 [[package]]
 name = "rune-svg"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
 ]
@@ -1698,7 +1702,7 @@
 [[package]]
 name = "rune-text"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "procwatch",
@@ -1721,11 +1725,10 @@
 [[package]]
 name = "rune-text-fonts"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "procwatch",
- "rune-brotli",
  "rune-core",
  "rune-font",
  "rune-objc",
@@ -1737,7 +1740,7 @@
 [[package]]
 name = "rune-text-raster"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1758,7 +1761,7 @@
 [[package]]
 name = "rune-text-types"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-motion",
@@ -1769,12 +1772,12 @@
 [[package]]
 name = "rune-time"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-transfer"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1792,12 +1795,12 @@
 [[package]]
 name = "rune-unicode"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-unix"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1805,7 +1808,7 @@
 [[package]]
 name = "rune-vector"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-deflate",
@@ -1817,7 +1820,7 @@
 [[package]]
 name = "rune-vk-ffi"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1825,7 +1828,7 @@
 [[package]]
 name = "rune-wayland"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1833,7 +1836,7 @@
 [[package]]
 name = "rune-win-com"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-win32",
@@ -1842,12 +1845,12 @@
 [[package]]
 name = "rune-win32"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-window"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1867,7 +1870,7 @@
 [[package]]
 name = "rune-x11"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1875,7 +1878,7 @@
 [[package]]
 name = "rune-xkb"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
```

## Overlay diff
```diff
diff --git a/rune-overlay/tools/rune-shell/Cargo.lock b/rune-overlay/tools/rune-shell/Cargo.lock
index 20ceade..61265cb 100644
--- a/rune-overlay/tools/rune-shell/Cargo.lock
+++ b/rune-overlay/tools/rune-shell/Cargo.lock
@@ -1037,7 +1037,7 @@ dependencies = [
 [[package]]
 name = "procwatch"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1141,7 +1141,7 @@ checksum = "d902046e6a28a1e4c3cab97258a0ce11e994903f01c2d97a9447a0b3df85f4f6"
 [[package]]
 name = "rune"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1173,7 +1173,7 @@ dependencies = [
  "rune-runtime-a11y",
  "rune-runtime-paint",
  "rune-shape",
- "rune-shell 0.0.1 (git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b)",
+ "rune-shell 0.0.1 (git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7)",
  "rune-spell",
  "rune-staging",
  "rune-text",
@@ -1190,7 +1190,7 @@ dependencies = [
 [[package]]
 name = "rune-a11y"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-dbus",
@@ -1201,17 +1201,12 @@ dependencies = [
 [[package]]
 name = "rune-alloc"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
-
-[[package]]
-name = "rune-brotli"
-version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-codecs"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-deflate",
 ]
@@ -1219,10 +1214,11 @@ dependencies = [
 [[package]]
 name = "rune-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
+ "rune-alloc",
  "rune-json",
  "rune-motion",
  "rune-time",
@@ -1234,7 +1230,7 @@ dependencies = [
 [[package]]
 name = "rune-cpu-boot"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1247,7 +1243,7 @@ dependencies = [
 [[package]]
 name = "rune-dbus"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "rune-core",
@@ -1256,12 +1252,12 @@ dependencies = [
 [[package]]
 name = "rune-deflate"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-devtools"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1289,7 +1285,7 @@ dependencies = [
 [[package]]
 name = "rune-edit"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "rune-core",
@@ -1300,7 +1296,7 @@ dependencies = [
 [[package]]
 name = "rune-el"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-a11y",
@@ -1322,15 +1318,16 @@ dependencies = [
 [[package]]
 name = "rune-font"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
+ "rune-alloc",
  "rune-unicode",
 ]
 
 [[package]]
 name = "rune-gpu"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1351,7 +1348,7 @@ dependencies = [
 [[package]]
 name = "rune-headless"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune",
 ]
@@ -1359,7 +1356,7 @@ dependencies = [
 [[package]]
 name = "rune-host"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "js-sys",
@@ -1398,12 +1395,12 @@ dependencies = [
 [[package]]
 name = "rune-hunspell"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-image"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-codecs",
@@ -1417,20 +1414,21 @@ dependencies = [
 [[package]]
 name = "rune-json"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-justify"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-kit-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune",
+ "rune-core",
  "rune-headless",
  "rune-motion",
  "rune-unicode",
@@ -1439,16 +1437,17 @@ dependencies = [
 [[package]]
 name = "rune-layout"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-media-av"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
  "rune-core",
+ "rune-dbus",
  "rune-gpu",
  "rune-image",
  "rune-media-surface",
@@ -1460,7 +1459,7 @@ dependencies = [
 [[package]]
 name = "rune-media-surface"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1475,17 +1474,20 @@ dependencies = [
 [[package]]
 name = "rune-motion"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
+dependencies = [
+ "rune-alloc",
+]
 
 [[package]]
 name = "rune-objc"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-paint"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "rune-core",
@@ -1495,7 +1497,7 @@ dependencies = [
 [[package]]
 name = "rune-present"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1507,7 +1509,7 @@ dependencies = [
 [[package]]
 name = "rune-preview"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "rune-json",
@@ -1516,7 +1518,7 @@ dependencies = [
 [[package]]
 name = "rune-render-core"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1535,10 +1537,11 @@ dependencies = [
 [[package]]
 name = "rune-render-fx"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
+ "rune-alloc",
  "rune-core",
  "rune-gpu",
  "rune-image",
@@ -1554,7 +1557,7 @@ dependencies = [
 [[package]]
 name = "rune-runtime"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1578,7 +1581,7 @@ dependencies = [
 [[package]]
 name = "rune-runtime-a11y"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "procwatch",
  "rune-a11y",
@@ -1594,7 +1597,7 @@ dependencies = [
 [[package]]
 name = "rune-runtime-paint"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "procwatch",
@@ -1616,7 +1619,7 @@ dependencies = [
 [[package]]
 name = "rune-shape"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
 ]
@@ -1639,7 +1642,7 @@ dependencies = [
 [[package]]
 name = "rune-shell"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1666,7 +1669,7 @@ dependencies = [
 [[package]]
 name = "rune-spell"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "procwatch",
@@ -1682,15 +1685,16 @@ dependencies = [
 [[package]]
 name = "rune-staging"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
+ "rune-core",
  "rune-gpu",
 ]
 
 [[package]]
 name = "rune-svg"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
 ]
@@ -1698,7 +1702,7 @@ dependencies = [
 [[package]]
 name = "rune-text"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "procwatch",
@@ -1721,11 +1725,10 @@ dependencies = [
 [[package]]
 name = "rune-text-fonts"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
  "procwatch",
- "rune-brotli",
  "rune-core",
  "rune-font",
  "rune-objc",
@@ -1737,7 +1740,7 @@ dependencies = [
 [[package]]
 name = "rune-text-raster"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "bytemuck",
  "libc",
@@ -1758,7 +1761,7 @@ dependencies = [
 [[package]]
 name = "rune-text-types"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-motion",
@@ -1769,12 +1772,12 @@ dependencies = [
 [[package]]
 name = "rune-time"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-transfer"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1792,12 +1795,12 @@ dependencies = [
 [[package]]
 name = "rune-unicode"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-unix"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1805,7 +1808,7 @@ dependencies = [
 [[package]]
 name = "rune-vector"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-deflate",
@@ -1817,7 +1820,7 @@ dependencies = [
 [[package]]
 name = "rune-vk-ffi"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1825,7 +1828,7 @@ dependencies = [
 [[package]]
 name = "rune-wayland"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1833,7 +1836,7 @@ dependencies = [
 [[package]]
 name = "rune-win-com"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "rune-core",
  "rune-win32",
@@ -1842,12 +1845,12 @@ dependencies = [
 [[package]]
 name = "rune-win32"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 
 [[package]]
 name = "rune-window"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "js-sys",
  "libc",
@@ -1867,7 +1870,7 @@ dependencies = [
 [[package]]
 name = "rune-x11"
 version = "0.0.1"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
@@ -1875,7 +1878,7 @@ dependencies = [
 [[package]]
 name = "rune-xkb"
 version = "0.1.0"
-source = "git+https://github.com/anomalyco/rune?rev=974a6c17c2a99c0d04e817ebe3fb7d29394bd37b#974a6c17c2a99c0d04e817ebe3fb7d29394bd37b"
+source = "git+https://github.com/anomalyco/rune?rev=2c94f103df6ab0b6efc586820c396bac24b734d7#2c94f103df6ab0b6efc586820c396bac24b734d7"
 dependencies = [
  "libc",
 ]
diff --git a/rune-overlay/tools/rune-shell/Cargo.toml b/rune-overlay/tools/rune-shell/Cargo.toml
index dcc6e43..f9ba55d 100644
--- a/rune-overlay/tools/rune-shell/Cargo.toml
+++ b/rune-overlay/tools/rune-shell/Cargo.toml
@@ -15,10 +15,10 @@ publish = false
 # (not a vendored source tree). Bump only when a milestone/big feature lands,
 # i.e. roughly every day or two, and keep every Rune line on the same rev.
 [dependencies]
-rune = { git = "https://github.com/anomalyco/rune", rev = "974a6c17c2a99c0d04e817ebe3fb7d29394bd37b", default-features = false, features = ["accessibility", "dbus", "hunspell", "media", "png", "x11", "tooling", "cpu-boot"] }
+rune = { git = "https://github.com/anomalyco/rune", rev = "2c94f103df6ab0b6efc586820c396bac24b734d7", default-features = false, features = ["accessibility", "dbus", "hunspell", "media", "png", "x11", "tooling", "cpu-boot"] }
 # Vector glyph catalog for shell chrome icons (mic/search/plus/etc.);
 # Hanken Grotesk has no emoji coverage, so emoji text placeholders tofu.
-rune-kit-core = { git = "https://github.com/anomalyco/rune", rev = "974a6c17c2a99c0d04e817ebe3fb7d29394bd37b", default-features = false }
+rune-kit-core = { git = "https://github.com/anomalyco/rune", rev = "2c94f103df6ab0b6efc586820c396bac24b734d7", default-features = false }
 # Real state seam (option b, RFC journal J8): this standalone workspace
 # depends on the shipped crates in one graph. client-core is the single
 # UI-thread state owner; test-support seeds synthetic demo states through
diff --git a/rune-overlay/tools/rune-spikes/Cargo.toml b/rune-overlay/tools/rune-spikes/Cargo.toml
index 178721e..bb79426 100644
--- a/rune-overlay/tools/rune-spikes/Cargo.toml
+++ b/rune-overlay/tools/rune-spikes/Cargo.toml
@@ -34,12 +34,12 @@ name = "login_coexistence"
 path = "src/bin/login_coexistence.rs"
 
 # Spikes run against anomalyco/opencode's exact Rune pin (journal J26:
-# 974a6c17c2a99c0d04e817ebe3fb7d29394bd37b on dev; docs/rune-ui-rfc.md §3,
+# 2c94f103df6ab0b6efc586820c396bac24b734d7 on dev; docs/rune-ui-rfc.md §3,
 # §11). Bump with the shell in the same commit, at milestone boundaries.
 [dependencies]
-rune = { git = "https://github.com/anomalyco/rune", rev = "974a6c17c2a99c0d04e817ebe3fb7d29394bd37b" }
-rune-edit = { git = "https://github.com/anomalyco/rune", rev = "974a6c17c2a99c0d04e817ebe3fb7d29394bd37b" }
-rune-kit-core = { git = "https://github.com/anomalyco/rune", rev = "974a6c17c2a99c0d04e817ebe3fb7d29394bd37b", features = ["markdown"] }
+rune = { git = "https://github.com/anomalyco/rune", rev = "2c94f103df6ab0b6efc586820c396bac24b734d7" }
+rune-edit = { git = "https://github.com/anomalyco/rune", rev = "2c94f103df6ab0b6efc586820c396bac24b734d7" }
+rune-kit-core = { git = "https://github.com/anomalyco/rune", rev = "2c94f103df6ab0b6efc586820c396bac24b734d7", features = ["markdown"] }
 
 [workspace]
 
```

Full pinned checks (tests, release tarball, Flatpak) passed in this run.
