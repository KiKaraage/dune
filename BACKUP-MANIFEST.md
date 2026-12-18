# Serein x Rune porting docs backup

Backed up from: ~/repo/serein (branch `rune`, HEAD `9b88697b2e4768aabe48fc298223e6ac3de92c4d`)
Destination: ~/serein-rune/dune/ (same subfolder structure as source)

Files:
- docs/rune-ui-rfc.md (live, copied verbatim)
- tools/rune-spikes/README.md (live, copied verbatim)
- vendor/rune/SEREIN-PATCH.md (historical: deleted in 9b88697b2e4768aabe48fc298223e6ac3de92c4d / J26 vendoring reversal; restored from parent 5a07083e1b888db4c4cb72cd3c581e7d353868aa)

Excluded: upstream Rune/vendor markdown deleted with vendor/rune/ in J26 (not Serein-authored porting docs), and non-doc Rune code (tools/rune-shell, tools/rune-spikes sources).

Split (dune-only, 2026-12-18): docs/rune-ui-rfc.md remains verbatim above; derived pair added alongside:
- docs/rune-ui-rfc-body.md (lines 1-633: §§1-14)
- docs/rune-port-journal.md (lines 639-1674: J1-J26, with title/provenance header)

Patch series (dune-only, 2026-12-18): patches/rune/0001-0007 + BASE (fb2faa47) + README.
Text-only 7-patch series (build, locales, docs, spikes, rune-shell, flatpak, lockfile); verified git am clean onto upstream/main fb2faa47. Owner revised the font decision: fonts moved out of the patch series to static assets under assets/fonts/ (InterVariable + Hanken Grotesk TTFs and OFL texts); CI overlays and commits them after git am so Flatpak git ls-files includes them.
Refresh/apply helpers: tools/refresh-rune-patches.sh (clone upstream -> git am -> format-patch --binary; fails closed on rejects; CI-only lockfile mode) and tools/apply-rune-patches.sh (git am only, fail closed).
Nightly workflow: .github/workflows/rune-nightly.yml (tarball + Flatpak x64, pinned lane at BASE + canary lane at latest main; separate rust-cache workspaces for serein and serein/tools/rune-shell; default-branch cache save-if; static font overlay; manual CI-only lockfile artifact job).
Step 0 decisions (2026-12-18): patch home KiKaraage/dune (public for free-tier Actions, description "a what-if repo", default branch main); pinned BASE fb2faa47 with canary tracking latest main; fonts static assets (revised from binary patch 0003).
Ongoing conversion (2026-12-18): server context menu + 10-page server settings shell (server_settings.rs) and onboarding/rules-screening modal (onboarding.rs) in tools/rune-shell, folded into patch 0005; fixed parallel i18n test isolation. Final loop run 50267590674 green on both pinned and latest lanes (tests/tarball/pinned Flatpak). Repo public for free-tier Actions; default main unchanged pending Step 3 owner confirmation.
Target cleanup 2026-12-18: removed serein-wt-header-search/target (7.4G); kept t3-b1778fe6 target (36G, latest). Main rune checkout has no target/. No local Cargo commands run for this setup.
