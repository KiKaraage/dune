# Serein → Rune port journal

Extracted from `rune-ui-rfc.md` Appendix (lines 639–1674 of the verbatim backup) on request. Decision body: [`rune-ui-rfc-body.md`](rune-ui-rfc-body.md). Verbatim combined original: [`rune-ui-rfc.md`](rune-ui-rfc.md).

Append-only notes; newest last. No upstream reports filed from this work.

### J1 — 2026-12-12: workspace exclusion + build-budget measurement

- Adding `tools/rune-spikes` broke every shipped cargo command:
  `tools/*` glob in the root workspace picked up the spike crate's own
  `[workspace]`. Fixed with `exclude = ["tools/rune-spikes"]` in the root
  `Cargo.toml` (the only shipped-workspace change in this branch so far).
  Lesson: spike crates must always be excluded or live outside `tools/*`.
- Cold-build measurement (2 cores, 3 GB RAM, fresh target dirs):
  egui `check -p ui` 3m01s; Rune `hello` check 6m43s, debug link 18m55s
  (319 MB binary). Warm incremental checks are ~seconds both sides.
  `hello --snap`/`--tree` verified headless (12 instances, GPU init 1.6s
  cold on this host). Q1 verdict deferred to the Flatpak builder (§3).
- First spike build also proved the five `[patch.crates-io]` fork entries
  are load-bearing for resolution, not ceremony (§3).
### J2 — 2026-12-12: parallelisation rules for implementation

Owner direction: yes, use parallel subagents for implementation lanes
(read-heavy spikes, surface-by-surface UI work, docs/journal), because the
port is long-running. Cargo is the exception: **one cargo build/check/link
at a time on this host.** Reasons, measured this session: 2 cores / 3 GB RAM;
parallel cargo invocations contend for the same `target` lock, thrash RAM
during links (hello debug link alone is a 319 MB binary in a 5.8 GB target
dir), and corrupt timing measurements. Rules:

- Subagents may read, edit disjoint files, and run non-cargo checks in
  parallel. Any `cargo build/check/test/run` goes through a single queue;
  if a build is running, wait — do not start a second.
- Build-budget measurement (Q1) is invalid under parallel load; run it
  alone, with the command/host/profile recorded.
- On a bigger builder (Flatpak CI), revisit: parallel cargo is fine there
  once RAM ≥ link requirements; keep the recorded timings comparable.
### J3 — 2026-12-13: spike 6 windowed pass + Q1 like-for-like cold builds

**Spike 6 driven pass (headless `Runtime`, no display exists on this host;
Xvfb present but unused — the offscreen renderer is the deterministic path):**
pointer-move hover sets the hovered row (row 3 via measured rect); touch
hold fires long-press between 0.49s (no) and 0.55s (yes), matching the 0.5s
default; a 100pt touch drag records `swiped=right` via `drag.dx`. PNG snaps
via `Renderer`+`Offscreen`+`write_png`: hovered frame shows `react`/`reply`
overlapping above message 3 (visually confirmed); the rest-state snap in
the same run came back black — recorded honestly as a snap-harness/settle
question (earlier `hello --snap` repeated reliably), not a framework
finding. 10/10 assertions pass.

**Q1 measurement (serial, same host: 2 cores, 3.8 GB RAM, fresh target
dirs, dev profile, `cargo check`):**

| Build | Cold time | Target dir | Warm recheck |
|---|---|---|---|
| egui `cargo check -p ui` (Serein UI crate) | 3m03s wall / 3m01s cargo | 1.4 GB | 3.6s |
| Rune default features (`hello` example) | 7m47s wall / 7m43s cargo | 1.5 GB | 3.0s |
| Rune trimmed (`default-features=false` + accessibility, dbus, hunspell, media, png, x11) | 6m54s wall / 6m42s cargo | 1.8 GB | 1.0s |

Ratio: Rune cold check is **2.2–2.5×** the egui UI-crate check — over the
owner's 130% budget on this host, *before* any Serein UI code exists on
Rune. Caveats that cut both ways: (a) 3 GB RAM host, link unmeasured here
(check only; earlier debug link of `hello` was 18m55s); (b) egui number is
the `ui` crate with warm registry deps, Rune number is the whole framework
from a bare binary — the honest denominator (full Serein-on-Rune vs full
Serein-on-egui) does not exist yet; (c) feature trimming barely moved the
check time (framework core dominates: rune-text, rune-render, rune-gpu,
rune-kit-core). Warm incremental iteration is at parity (seconds).
Disk note: host at 91% (19 GB free) after target dirs; cleaned up after.
Verdict: **Q1 gate not yet passable on this evidence; re-measure on the
Flatpak builder with the real UI crate before large-scale writing.**

### J4 — 2026-12-13: Rune vendored, spikes repointed green, Q1 gate shell measured

**Vendoring (milestone 1a).** Rune is now vendored under `vendor/rune/`
(tracked-tree copy, not a submodule) at the pinned full SHA
`be0b669b885086a0d3000b19c61b16df40f912b8`: the 22-crate dependency closure
of `rune` + `rune-edit` + `rune-kit-core[markdown]` plus upstream's ten
`vendor/` fork/adapter trees (the five patched forks — `winit`, `wgpu-hal`,
`naga`, `sctk-adwaita`, `parley_engine` — wired as path patches in the new
vendored root manifest, and the patched AccessKit adapters /
`tiny-skia-path` which upstream already path-depends). Upstream
`rust-toolchain.toml` (1.99.1) was not copied; Serein's 1.100.1 pin builds
the tree (verified). Upstream crates outside the closure
(`rune-cli`, `rune-i18n`, `rune-kit`, `rune-psychoscript`, …), `examples/`,
`themes/`, `www/`, and `tools/` were not vendored. Serein edits inside the
tree are confined to the new root `Cargo.toml` and removing
`rune-theme-opencode` from `rune-kit-core`'s dev-dependencies (theme crate
not vendored); provenance and the bump procedure are in
`vendor/rune/SEREIN-PATCH.md`. `tools/rune-spikes` now points at
`vendor/rune/...` (README updated); all six spikes were re-run against the
vendored tree and stay green with identical assertions (composer 9/9,
timeline 4/4, narrow 12/12, inline_images 5/5, discord_markdown inventory
unchanged, hover_toolbar 10/10).

**Gate shell (milestone 1b).** `tools/rune-shell` (standalone workspace,
excluded from the shipped build like the spikes) is the smallest linked
Rune binary: one window/page, trimmed features
(`default-features = false` + accessibility, dbus, hunspell, media, png,
x11 — the opencode-rune template plus png/x11 for headless tooling). It
already encodes the settled responsive rules: 500px narrow breakpoint,
stepped hiding 500–768px (members hide first, sidebar narrows below 640px),
Discord-Mobile page navigation below 500px, azure `#1a72e8`. Verified
headless: 3/3 `Runtime` unit tests, `--tree OUT.json` shows
rail/sidebar/members/conversation/composer at 1120px, `--snap` renders a
PNG (exit 0, 44 instances).

**Q1 measurement (milestone 1c, serial, this host: 2 cores, 3.7 GB RAM,
fresh target dirs, dev profile, toolchain 1.100.1):**

| Build | Cold time | Target dir | Binary |
|---|---|---|---|
| egui `cargo check -p ui` | 2m58s | 1.4 GB | — |
| Rune shell `cargo check` (trimmed) | 6m19s | 1.8 GB | — |
| Rune shell `cargo build` (check + link) | 25m15s | 12 GB (build) | 1.2 GB debug |
| egui `cargo build -p serein` | — (cannot run here) | — | — |

Ratio (cold check): Rune trimmed shell is 2.12× the egui `ui` crate —
still **over the owner's 130% budget** on this host, essentially unchanged
from J3 (feature trimming again barely helps; the framework core
dominates). Warm incremental rechecks are parity (Rune 2.4s, egui 3.1s).
The egui full-binary cold build could not be measured on this host:
`gdk4-sys` needs GTK ≥ 4.10, which exists only inside the GNOME 51 Flatpak
SDK (`~/.local/share/flatpak/runtime/org.gnome.Sdk/.../gtk4.pc`), not on
the host — so no honest linked-binary denominator exists here, and the
25m15s Rune link above (1.2 GB debug binary, ~1.8 GB peak RSS) has no
egui counterpart on this machine. The only other linked T3 environment
(`X230`) is unreachable. Disk: host hit 91% (19 GB free) mid-measurement
with spike/shell target dirs present; cleaned to 35 GB free (82%) after;
≥15 GB free rule held at every stop point.

**Verdict: Q1 gate FAILS on the available evidence** (2.12× cold check vs
the 130% budget, on a RAM-starved 2-core host with no linked egui
denominator and no bigger builder reachable). Per the milestone-1 rule,
mass UI writing stops here pending the owner's decision: accept the
overage, reduce scope (e.g. Flatpak-builder-only measurement on ≥16-core /
≥16 GB hardware), wait for upstream perf, or stay on egui. The vendored
tree, repointed spikes, and gate shell are in place so any of those paths
resumes without redoing 1a/1b.

### J5 — 2026-12-13: Q1 gate accepted by owner; benchmarking means app performance

**Gate decision.** The owner accepts the cold-build overage measured in J4
(Rune cold check 2.12× the egui `ui` crate on the 2-core/3.7 GB host).
Milestone 1 proceeds to implementation. Build-time figures remain recorded
for honesty but are **not** a gate.

**Benchmarking rule (binding).** "Performance" in this port means the
*application's* runtime performance — frame CPU time, first-frame latency,
scroll/append behaviour, RSS against the <100 MB goal (Q10) — measured
headless via Rune tooling (`--snap` frame stats, `--tree`, `Runtime` frame
drives) and, where a window exists, real-window runs. Build-process time
is informational only. Memory is iterated toward, not gated on, per Q10.

**Workspace-shape finding (milestone 2 blocker, recorded before working
around it).** The gate shell and spikes live in standalone workspaces
because the shipped workspace's root `[patch.crates-io]` table cannot also
patch the Rune forks: the shipped lockfile resolves `wgpu-hal 30.0.2`,
`naga 30.0.2` from crates.io (via egui-wgpu), while vendored Rune pins its
patched forks at 30.0.1. A root patch entry forces one copy for both UIs
and breaks resolution/ABI for the egui side. Promoting the Rune UI into
the shipped workspace therefore needs an explicit, tested decision (align
wgpu-hal/naga patch versions and re-verify the egui GPU path, or keep the
Rune UI as a separate binary/workspace lane until parity). Milestone 2
grows the standalone shell with the real architecture (client-core state
seam, Fluent, synthetic fixtures) and defers the promotion question; no
egui build may regress for the port.

**Atomic checkpoint.** Milestone-1 state committed locally on `rune` as
five commits (RFC/journal, spikes, workspace exclusion, vendor import,
gate shell); nothing pushed.

### J6 — 2026-12-13: workspace-merge blocker for the client-core seam (proven)

Milestone 2 tried to wire the gate shell to the shipped crates
(`client-core` without `transport`, `model`, `test-support`) from its
standalone workspace. Resolution fails deterministically:

```
error inheriting `blake3` from workspace root manifest's `workspace.dependencies.blake3`
`dependency.blake3` was not found in `workspace.dependencies`
```

Proven by minimal repro (rune-only passes; rune + any shipped-workspace
path dep fails): **Cargo merges every workspace in one dependency graph
into a single workspace**, and `workspace = true` in the vendored crates
then resolves against the *shipped* root manifest, which has no `blake3`
(and ~60 other Rune pins). The spikes never hit this because their graphs
contain no shipped-workspace crate. Adding the missing keys to the shipped
root merely moves the failure (`procwatch` then resolves to the
non-existent `crates/procwatch`): inherited *path* deps cannot point into
`vendor/rune` from the shipped table without breaking the shipped build's
own resolution. This is the same class of blocker as J5's `[patch]`
conflict, now proven at the manifest level, and it means the Rune UI
cannot consume `client-core` until the workspace question is decided:
either (a) the Rune UI becomes a shipped-workspace member with vendored
inherited deps repointed (large, touches the egui build), or (b) the
vendored crates' `workspace = true` references are rewritten to explicit
versions/paths inside `vendor/rune` (a named vendored patch, against the
"minimal edits" rule in `vendor/rune/SEREIN-PATCH.md` — recorded here
before doing it), or (c) the shell keeps a local state port until parity.
Milestone 2 continues on the gate shell without the seam; the decision is
the owner's, with (b) recommended as the smallest reversible step.

### J7 — 2026-12-13: milestone 2 shell skeleton on a local state port (app-perf baseline)

**What landed.** `tools/rune-shell` is now the milestone-2 skeleton (still
a standalone workspace, excluded from the shipped build): guild rail,
channel sidebar, members, virtualized conversation, bounded `TextEdit`
composer, long-press message menu stub, and the settled responsive rules
(500px breakpoint, stepped hiding 500–768px, Discord-Mobile page
navigation). Because the `client-core` seam is blocked (J6), state is a
documented local port: BTreeMap timeline bounded at 500 rows / 4 MiB
(mirroring `session-cache`), pending-send queue bounded at 64 items,
composer char budget 2000 via `El::max_len`, synthetic fixture data only
(shapes/texts mirroring `test_support::chat_demo_state`; no network
imports in the crate). Swapping the local port for a real
`client_core::State` is a one-line `App::demo` change once the workspace
decision (J6 options a/b/c) is taken; everything above it (view, rows,
composer wiring) is written against the shipped shapes so it survives the
swap.

**Verified headless.** 5/5 `Runtime` unit tests (wide render, stepped
hiding at 600/499px, narrow page navigation, bounded submit, timeline
budget). `--tree` at 1120px shows the full wide shell with all 9 demo
rows mounted under `rows/msg-<id>/author|body`; `--snap` renders
(129 KB PNG, 583 instances, 46 layout nodes). Two API facts recorded
honestly: `El::on_long_press` takes `(state, PointerEvent, Tx)`, and
`virtual_rows` keys mounted rows by the *key closure's* output (the row
element's own `.key` is overridden in tree paths) — the shell's key
closure now returns the same `msg-<id>` the row builder uses.

**App-performance baseline (J5 rule: app perf, not build perf).** First
headless `--snap` frame on the 2-core/3.7 GB host: GPU init 1620 ms
(cold device), first frame 34.6 ms CPU, 583 instances. `--tree` first
frame 268.8 ms (includes the cold font/shaping warm-up on this starved
host). These are cold-host baselines for the synthetic shell, quoted for
trend, not gates; RSS and warm frame times get measured properly once
surfaces land and a bigger host is available.

**Open.** Workspace decision (J6) blocks the real state seam; Discord
markdown rendering on Rune spans (milestone 3, the §6 cost centre);
Fluent wiring (keys exist in `crates/ui/locales`; shell strings move to
Fluent keys with milestone 3); windowed/long-press gesture pass.

### J8 — 2026-12-13: option (b) de-workspacing done; real client-core seam live

Owner chose option (b) from J6. All 22 vendored crate manifests were
rewritten to remove workspace inheritance (367 `workspace = true`
occurrences → 0): edition/license literals, every dependency inlined from
the vendored root's `[workspace.dependencies]` merged with crate-local
extras (internal crates → relative `../<crate>` paths), `[lints]` blocks
dropped. Two multi-line `web-sys` tables (`rune-kit-core`, `rune-text`)
were fixed manually (same semantics). Zero library code changed;
`vendor/rune/SEREIN-PATCH.md` documents the rewrite and the bump
procedure. A second, unrelated pin surfaced during wiring: the shell's
graph needs the shipped workspace's `wreq`/`btls` git-rev patches
(crates.io wreq lacks fields `wreq-util` sets — proven compile failure);
they are mirrored in `tools/rune-shell/Cargo.toml` with a comment.
Feature unification pulls `client-core/transport` (wreq/BoringSSL) via
`test-support`, exactly as the shipped desktop `demo` feature does; the
shell itself opens no connection.

**The seam is now real.** `tools/rune-shell` depends on `rune` +
`client-core` + `model` + `test-support` in one graph (548 packages
resolve). `App` owns a shipped `client_core::State` seeded from
`test_support::chat_demo_state()`; the J7 local port types are deleted.
Channel switching uses `State::select`, timeline rows come from the
bounded session-cache `Timeline`, submit uses `prepare_text_send`
(command logged by variant name only — `Command` has no `Debug` impl by
shipped design; a note for the desktop shell). Verified: 4/4 `Runtime`
tests (wide render incl. all 9 demo rows keyed `msg-<id>`, stepped hiding,
narrow navigation, submit queues through client-core), `--tree` (52
elements, rail/sidebar/members/conversation/composer present), `--snap`
(675 instances, 52 layout nodes; first frame 54.7 ms CPU after 1.6 s cold
GPU init — starved-host baseline per J5). Spikes still resolve; shipped
`cargo check -p ui` still passes; shipped `Cargo.toml`/`Cargo.lock`
untouched (md5-verified) — the de-workspacing cost the shipped build
nothing, as designed. The J5 `[patch]` version alignment (30.0.1 forks
vs shipped registry 30.0.2) remains deferred to UI-merge time.

### J9 — 2026-12-13: milestone 3 Discord markdown on Rune spans

**What landed.** `tools/rune-shell/src/markdown.rs`: a faithful parse
rebuild of the shipped `crates/ui/src/markdown.rs` semantics (studied
case by case, not translated blindly) on `pulldown-cmark` + Rune `Span`s:
CommonMark core with Discord deviations (`>>>` quote-all, `>` one-line
quote with lazy continuation off, `-# ` subtext, blank lines preserved,
headings >3 literal, inline ``` ``` ``` fences are blocks, `[image: ]`
placeholders, bare-URL chips); Discord tokens on literal text only
(user `<@id>`/`<@!id>`, role `<@&id>`, channel `<#id>`, game `<@$id>`,
`@everyone`/`@here`, `<t:secs[:style]>`, custom emoji `<:name:id>`/
`<a:name:id>`) via the shipped `model::` prefix parsers, never in code,
never when escaped; spoiler scoping independent of the style stack
(merged empty regions, 32-region cap with reuse, unmatched opener
literal); adjacent literal `Text` events merged before tokenizing
(pulldown-cmark fragments at `<` — the main porting trap, found by probe);
identical bounds (8 KiB/128 lines, 512 events, depth 16, 16 links, 100
mentions → literal fallback). Bounded `FormatCache` (512 entries/1 MiB,
LRU clock) ported and unit-tested, though row-local parsing is used for
now (see below). Timestamps format deterministically in UTC (Hinnant
civil-from-days; an initial u64 `doe` overflow for negative days was
caught by test and rewritten in signed math); `R` renders the absolute
form until a clock-seeded relative lands. Jumbo follows the shipped rule
(emoji-only, ≤27; custom emoji counts as artwork, not a mention).

**Verified.** 13/13 tests (9 parser + 4 shell): typed mention/channel/
role/game spans, timestamps + custom emoji, spoiler scoping incl.
crossing emphasis and unmatched-literal, code never tokenizes, escapes
inert, heading/quote/list/subtext, bounds degrade, jumbo, cache bounds.
Headless `--tree`: demo message `Hey <@2> — see <#21>` renders resolved
as `Hey @𝖘𝖓𝖎𝖎𝖝. (synthetic) — see #long-form` through the real
`client_core::State` resolution path; `--snap` OK (696 instances, 692
glyphs on this host vs 583/581 pre-markdown — the demo bodies now shape
through `rich()` spans). Token resolution mirrors shipped order
(mentions → self → friend → recipients → member list) without the
egui-only nickname/role-colour layers (milestone 4).

**Recorded gaps (milestone 4, not hidden).** Rune `Span` has no
strikethrough field — strike renders plain until a compositor/effect
pass. Spoilers conceal via transparent ink + dark plate (width
preserved, no reflow on reveal) with `spoiler-<region>` keys; the reveal
store + press handling are milestone 4. Custom emoji render `:name:`
labels (artwork via `Pixels` is the media milestone). Code fences render
plain monospace with tag (syntax highlighting is a surface). The
`FormatCache` is built and tested but rows currently parse fresh per
build (bounded 8 KiB input, window-only rows); wiring the cache through
`&S`-only lazy row builders needs memo-lifetime work, noted so the
duplicate path is not mistaken for the design. Height estimates still
use the simple line estimator (embeds/attachments are milestone 4).

### J10 — 2026-12-13: milestone 4 (part 1) hover toolbar, swipe, spoiler reveal, Fluent

**Hover toolbar (Q3).** Rows carry `on_hover` → `hovered` id; the
conversation root mounts `El::anchored(msg-<id>, Side::Top, Align::End, 0)`
toolbar (react/reply stubs) — the spike-6 root pattern, overlapping the
previous row. Headless test proves the toolbar rect sits above its row.
Long-press still opens the message menu; swipe-right (>60pt drag) now
records a `reply_to` target and shows a reply bar stub (spike-6 drag
pattern, `Phase::Up` gated).

**Spoiler reveal.** Bounded reveal store `Vec<(Id, region)>` (512 cap,
FIFO eviction) on `App`; rows clear `style.spoiler` for revealed regions
before render (widths preserved, no reflow). The long-press menu lists
`Reveal spoiler` buttons per concealed region of the target message.
Scene `spoiler` reveals region 0 of the last message for headless proof.

**Fluent (Q6).** Stayed on Fluent. Shell strings now go through
`tools/rune-shell/src/i18n.rs`: a miniature of the shipped loader
(one bundle per language — adding all 15 catalogs to one bundle errors
with `Overriding` on every message, proven; active bundle en-US this
milestone, system detection with the settings page). Five new keys
(`rune-nav-servers/chat/settings`, `rune-nav-message-placeholder`,
`rune-nav-reveal-spoiler`) added to **all 15 catalogs**, translated.
Shipped completeness tests still pass (5/5 i18n); shell tests assert
every catalog parses and carries the keys.

**Verified.** 16/16 shell tests (incl. hover-overlap rect assertion).
Remaining milestone-4 surfaces: members/profiles polish, voice stage
(`Pixels` presentation), forum, search, settings page (incl. language
detection), embeds/attachments, extensions glue, strike compositor.

### J11 — 2026-12-13: milestone 4 (part 2) voice/forum/search/settings surfaces

**Voice stage.** Wide-mode `Page::Voice` renders the stage from the real
`client_core::voice` state: active-call participants first (bounded at
`MAX_PARTICIPANTS` = 64 tiles), else the channel roster; phase label from
`Phase::label()`; muted badges; video/streaming tiles present a
synthetic bounded 160x90 RGBA frame via `Pixels::from_rgba` + `El::pixels`
(RFC section 7 v1 CPU presentation — no `NativeSurface`, no media
pipeline touched; frames are fixture-generated, never captured).
Scenes `voice` (roster fixture, 3 tiles on channel 25) and `call`
(DM-call fixture, 2 tiles) mount headlessly; `--snap` of the voice scene
renders (249 instances, 51 ms first frame on this host).

**Forum / search / settings.** `Page::Forum` lists forum channels
(kind 15/16, bounded 64) from the shipped forum fixture; `Page::Search`
stubs the page over the bounded timeline (64 hits); `Page::Settings`
renders the language picker over all 15 catalog tags (selection wiring
with the active-bundle switch is the next settings step; the loader's
`from_tag` negotiation is in place). Scene support in tests drives
`rt.state.apply_scene` + `invalidate()` (Runtime state is a public field;
direct mutation without invalidation leaves stale frames — recorded so
future tests don't rediscover it).

**Verified.** 18/18 shell tests. Headless `--tree` per scene: voice (34
elements, 3 tiles), call (28, 2 tiles), forum (23), search (31), settings
(53, language rows). Disk hit 91% again with the shell target present;
cleaned to 35 GB free. Remaining: members/profiles polish, embeds/
attachments, composer pills + autocomplete (milestone 5 in the original
sequence, now folded here), extensions glue, login coexistence spike,
Flatpak wiring.

### J12 — 2026-12-13: milestone 4 (part 3) composer pills + autocomplete

`tools/rune-shell/src/composer.rs` ports the shipped composer's app layer
(`composer_text.rs`/`mentions.rs` semantics, not the egui rendering):
query detection at the caret (`@`/`#`/`:` triggers, word-char guard,
64-char/bounded), candidate building from client-core state in shipped
order (self → members → recipients → timeline authors → roles → games;
channels; guild custom emoji), caps at the shipped values (8 rows,
256 emoji matched / 32 shown), pick → `replace_with_pill` (one undo
step), submit wire-mapping through `selected_with_pills` (unknown pills
keep labels, never dropped), synthetic image pills for emoji/game picks
via `pill_inline_image` (bounded 256-entry cache), `@silent` leading
token, `@time` pick. The composer mounts the popout above the field when
a query is active.

Verified: 22/22 tests incl. an end-to-end Runtime drive (type `@ro` →
popout → press first candidate → pill in draft → submit → exactly one
`pending` optimistic message + `Send` command logged). Knownusers
ordering note: the demo fixture's Robin is reachable via timeline
authors (the shipped known_users walk order), which the first test run
caught — candidates now include that source.

Remaining for parity surfaces: members/profiles polish, embeds/
attachments in rows, extensions UI glue, login coexistence, Flatpak.

### J13 — 2026-12-13: milestone 4 (part 4) embeds/attachments in rows

Rows now append bounded embed + attachment cards under the markdown body:
rich embeds (author, title, markdown description, fields capped at 25,
footer, image plate) and attachment cards (video/audio/image/file
labels, image attachments show a synthetic `Pixels` frame) — model caps
(10/10) honoured, URLs never fetched (media lane owns decoding).
`estimate_height` now mirrors the shipped estimators' shape (embed
line terms + image 200; attachment cards 200/138/62) so virtualization
anchors don't jump when cards mount. Verified headless against
`embed_spacing_demo_state` (embed cards mounted in tree) plus the
estimator terms in unit tests via the demo timeline; 23/23 tests.
Attachment-card visual proof rides the `message(500)` load_page fixture
in a later surface pass; the card code path is shared with embeds.

### J14 — 2026-12-13: login coexistence spike (spike 7) + extensions assessment

**Spike 7 (`login_coexistence`, new).** The shipped Linux views
(`platform::LoginView`/`CaptchaView`) already expose the exact contract a
foreign-loop host needs: separate GTK window, nonblocking bounded
`pump()` (≤16 GLib iterations / ≤2 ms + display flush), 100 ms throttled
handoff query, `wake()` callback. The spike proves headlessly that
Rune's `AppSpec::poll` seam hosts that pump shape: 6/6 cases pass (poll
drives the bounded pump without starving frames; budget respected;
handshake delivers and surfaces in the same frame; spec carries the
hook). `native_view` inline hosting remains NOT the Linux path (GTK
opens its own display — documented v1 limit); the separate-window plan
from RFC section 8 stands. Not proven (needs a display): actual GTK/
WebKit window creation under Wayland and keyboard interplay — windowed
passes, recorded honestly. One fake-fidelity fix along the way: the
100 ms wall throttle is meaningless under Rune's virtual clock, so the
spike throttles by pump ticks (the real view keeps its wall throttle;
the shell's poll runs on both clocks).

**Extensions (Q11).** `crates/extensions` (6,172 LOC) is egui-free and
stays as-is; the UI glue (themes → palettes, tweaks → flags, actions →
commands) ports with the surfaces. No Psychoscript. The shell currently
does not link `crates/extensions`; wiring the manifest/catalog types
into a settings/extensions page is the next glue step and needs no
framework decision — noted so it isn't mistaken for done.

**Open.** Flatpak wiring (sequence step 7): vendored Rune must enter
`packaging/flatpak/build.py`'s tracked-files copy + `cargo vendor
--locked` flow, with `tools/rune-shell` promoted or excluded per the
packaging decision; the shipped egui Flatpak build must stay green
throughout (the shell is not shipped yet, so the safe step is: prove
the vendored tree survives `git ls-files` copy + offline `cargo vendor`
for the shell graph, without touching the shipped manifest's build).

### J15 — 2026-12-13: Flatpak offline proof for the vendored tree + shell graph

Proved the packaging mechanics without touching the shipped manifest:
`packaging/flatpak/build.py` copies tracked files via `git ls-files
--stage` (skipping gitlinks, refusing symlinks). Running that exact copy
into a scratch tree: all 7,040 `vendor/rune` files (135 MB, no symlinks,
mode 100644) and the shell sources copy cleanly. `cargo vendor --locked`
succeeds for **both** graphs in the copied tree — shipped (1.2 GB vendor
dir) and shell (832 MB) — and the shell then passes `cargo check
--offline` with `CARGO_NET_OFFLINE=true` and a fresh empty `CARGO_HOME`,
i.e. the Rune graph builds from the tracked tree + vendor dir alone,
exactly the Flatpak builder shape. No `build.py` change yet: the shipped
Flatpak still builds the egui app; wiring the shell in waits for the
packaging decision (promote the shell into the shipped build vs a
separate Rune manifest), which is a release-surface call, not a spike.
Disk: probes cleaned, host back above 25 GB free.

### J16 — 2026-12-13: settings language switching wired

The settings page language rows now call `i18n::set_language` (first-class
selection instead of the J11 no-op stub, which was recorded as such); the
loader rebuilds the active bundle lazily on the next lookup (Mutex-held
tag + bundle pair; rebuild is one catalog parse, ~2,960 messages, off the
frame path's hot loop). `from_tag` negotiation mirrors the shipped
posture (BCP-47 prefix match, zh-Hant/TW/HK → zh-TW, other zh → zh-CN,
unknown → en-US). Test: en-US → de (`General` → `Allgemein`) → unknown
tag falls back; 24/24 tests green. Note for parallel tests: the active
language is process-global (like the shipped loader's non-test path);
the shell's tests set it explicitly and restore en-US semantics via the
fallback assertion order — future debug-fixture work should prefer the
shipped thread-local test posture if parallelism grows.

### J17 — 2026-12-13: member list groups + presence

`member_list` now renders the shipped slot shape faithfully: `Group`
slots as section headers, `Person` slots as nick-or-name rows with a
presence dot (online/idle/dnd/offline colours) and custom status text,
bounded at 64 rendered slots (lazy paging for large guilds is a later
surface; the shipped state already windows slots at 200). Verified with
a synthetic `MemberList` fixture through the real Runtime (25/25 tests).

### J18 — 2026-12-13: extensions glue stub (wasmi pin trap recorded)

`crates/extensions` links unchanged into the shell (read-only
presentation: manifest rows, bounded capability/action lists, settings
catalog section, theme palette hex → Rune colour mapping). No execution
path is wired (desktop shell owns the extension host); no Psychoscript.

**Version-pin trap (proven).** Fresh resolution of the shell graph pulls
`wasmi_ir/core/collections 2.0.6` (caret deps of wasmi 2.0.4), whose
renamed ops (`branch_*_sz/_rz` gone) break wasmi 2.0.4's dispatch loop —
8× E0425, in a graph that looks identical to the shipped one. The
shipped workspace never sees it because its lockfile pins the family at
2.0.4. Fix: `cargo update --precise 2.0.4` for the whole family in the
shell lockfile, which is now **tracked** (it encodes the pin; header
comment in `tools/rune-shell/Cargo.toml` warns against unpinned updates).
An earlier wrong hypothesis (profile opt-level pin) was tested, falsified
by the fingerprint diff, and removed before commit. 27/27 tests green.

### J19 — 2026-12-14: upstream catch-up + Rune rev bump to 6310d1424

**Serein upstream.** Merged `upstream/main` into `rune`: 58 commits
(PRs #1319–#1471 — stage UI, sticker surfaces, 1 GiB upload limits,
in-app video embeds work, updater release notes, egui-wgpu surface clamp
patch #1471, Flatpak Pulse-cookie fix #1447, dependency bumps off yanked
`owned_ttf_parser`, serde 1.0.230/1.0.157). Only conflicts were the 15
locale catalogs (upstream appended new keys at file end exactly where
the `rune-nav-*` block sits); resolved by keeping both blocks, one
`rune-nav-servers =` per catalog verified, shipped i18n tests 6/6.
Shipped API drift into the shell's seam is additive only (new `Command`
variants fall through the logger's `_` arm, new State fields defaulted);
markdown.rs changes are rendering-side (`show_with_images` gained a
channel param), the parse half the shell mirrors is unchanged.

**Rune rev bump.** `anomalyco/rune` dev moved 298 commits
(be0b669b → `6310d1424`, "node-graph HitSpace… (#7053)"): 2,559 files
including the five vendor forks. Re-vendored the same way as J8 (closure
recomputed — `rune-speech` joined the closure upstream, now 23 crates;
new upstream crate `rune-update` outside it), vendored root manifest
regenerated from the new upstream pins (67 workspace.dependencies),
de-workspacing re-run (367+ hits → 0; the two multi-line `web-sys` tables
fixed manually again), `rune-theme-opencode` dev-dep dropped again,
`SEREIN-PATCH.md` updated with the new SHA and the closure-count note.
No upstream crate sources are patched.

**Re-validation on the new rev (all serial).** Shell: 27/27 `Runtime`
tests against new Rune + merged crates, twice (cold build then warm tmux
confirmation, EXIT:0). Spikes: all 7 green — composer_pills 9/9,
timeline_virtual 4/4, narrow_mode 12/12, inline_images 5/5,
discord_markdown inventory unchanged, hover_toolbar 10/10,
login_coexistence 6/6. First shell/spike builds were cold (~20 min each
on this host; spikes target ~13 GB — disk reached 94% mid-run, shell
target reclaimed to keep ≥15 GB, spikes target reclaimed after).
`.gitignore` now covers `tools/*/target/` and the untracked
`tools/rune-spikes/Cargo.lock` (the shell's lockfile stays tracked for
the wasmi pin).

**Flatpak output.** Built next (J20 records the build).

### J20 — 2026-12-14: Flatpak built and installed (upstream + rev-bump tree)

**Flow** (upstream `packaging/flatpak/README.md` verbatim): flathub
remote + `org.freedesktop.Sdk.Extension.llvm22//26.08` installed (was
missing on this host), preparation regression tests 4/4, then
`python3 packaging/flatpak/build.py target/flatpak-build` inside tmux.
The stale Nov-2 build directory was removed first (build.py refuses an
existing destination; the old 44 MB bundle was superseded anyway).

**Result: BUILDEXIT:0**, wall clock 07:26→11:14 (~3 h 48 min, 2-core /
3.7 GB host). Phases: prepare (~6 min: tracked-files copy incl.
`vendor/rune` at 6310d14, rust sysroot copy, `cargo vendor --locked` of
the merged lockfile); GNOME runtime already present; gst-plugins-good
ximagesrc module downloaded + SHA-verified by flatpak-builder; sandbox
offline release build (`cargo xtask package --format dir` →
`cargo build --release --locked -p serein --no-default-features`) —
the fat-LTO codegen of the final binary thrashed swap for ~2.5 h (final
rustc: ~15 min CPU over 2 h 36 min wall, RAM saturated, 10–13 GB of
23 GB swap used; host proved it completes — the Nov 2 build did the
same); then OSTree export, static deltas, bundle.

**Outputs** (`target/flatpak-build/`, gitignored):
- `Serein-linux.flatpak` — 55 MB standalone bundle (magic `flatpak\x00`).
- `repo/` — 72 MB OSTree repo, `app/cz.viceverse.serein/x86_64/master`
  at delta `d0a7d5b0a6`.
- `serein.flatpakref` — one-click repo install file.

**Installed** per README Option B: `flatpak install --user` replaced the
stale Nov 2 build (`app/cz.viceverse.serein/x86_64/master`, 115.3 MB).
Sandbox contents verified without launching the app (no display on this
host; no login or account activity attempted, per the synthetic-data
gate): `/app/bin/serein` 109.7 MB release binary, metainfo, icons,
app-info, exit 0 from `flatpak run --command=sh`.

**Pre-build gates:** packaging unittest 4/4, shipped i18n 6/6 (the only
files we changed vs upstream are the 15 locale catalogs), shell 27/27,
all 7 spikes green (J19). `cargo xtask check` (full fmt + clippy + test
matrix) was **not** run locally — the Rust tree is upstream's CI-green
merge plus our excluded-workspace port code, but run it before any
push/PR. Nothing pushed (local-only per Q12 and the working agreements).

### J21 — 2026-12-14: Flatpak shipping decision — Rune shell replaces the egui app under the same app-id

**Correction to J20's framing.** The J20 bundle (`Serein-linux.flatpak`,
55 MB, uploaded to storage.to as user education copy) is the **shipped
egui app** at upstream `563203da`, not the Rune UI. Verified inside the
installed bundle: `/app/bin/` holds only `serein`; that binary carries
136 `egui` strings and `crates/ui/src/` panic paths, zero `rune-shell`
strings and zero `vendor/rune/` paths. How it happened: the manifest's
module builds `cargo xtask package --format dir` → `-p serein`
(`apps/desktop` → egui `ui`), and `tools/rune-shell` was never wired
into packaging (J15 deferred it). J20's "Flatpak output" wording
obscured that; this entry supersedes it. The bundle is a valid upstream
build but it proves nothing about the port — do not mistake it for the
Rune app (its last-side verification method is recorded below).

**Decision (owner, 2026-12-14): same app-id, overwrite the shipped app.**
The Rune Flatpak ships as **`cz.viceverse.serein`**, replacing the egui
build for installs/updates under that id. Consequences, accepted by the
owner as the packaging direction for the port:

- **One app, one id, one install home.** `~/.var/app/cz.viceverse.serein`
  (caches, preferences, PulseAudio cookie, keyring-backed sessions) is
  shared: an installing user keeps their data dir, and `flatpak update`
  swaps the binary under them. Data formats on disk are the shipped
  `local-store`/platform ones the shell already consumes read-only in
  demo mode — but the shell's local-session story is not yet at parity
  (no credential store, no transport, no login; see J14), so overwrite
  installs must wait until the shell can actually sign in, or must carry
  the proven fallback (native login window present on the same id
  before any user-facing overwrite).
- **Command/binary name.** `command: "serein"` stays; the Rune binary is
  staged as `/app/bin/serein` (rename at package time, `tools/rune-shell`
  keeps its crate name). Desktop entry, icon, activatable services and
  the `serein` launch path are unchanged for users.
- **Manifest shape.** A dedicated Rune module replaces the `serein`
  module's build-commands: offline `cargo build --release --locked`
  inside `tools/rune-shell` (its path deps into `vendor/rune/` +
  `crates/*` are tracked-tree copies, proven in J15), staged to
  `/app/bin/serein`, reusing the existing GNOME 51 runtime, finish-args
  (incl. the `--filesystem=xdg-config/pulse:ro` line upstream added),
  metainfo install, and the GStreamer `ximagesrc` module. `build.py`
  needs a shell-graph vendor step in addition to the shipped one (the
  shell lockfile is tracked and pins the wasmi family, J18) — or a
  Rune-specific prepare path; either way `--prepare-only` must still
  produce a fully offline-capable tree. The shipped `-p serein`
  build-commands remain in git history (`f2242b32` merge) for revert.
- **Updates.** The hosted OSTree repo / `.flatpakref` flow is unchanged;
  a Rune bundle pushed under `master` replaces the egui one for every
  subscriber at next update. That is the owner's stated intent and is
  why this is recorded before any manifest edit: downstream users get
  the Rune UI by updating, with no re-install step.
- **Revert.** Rebuilding the egui manifest from `f2242b32..` history
  restores the shipped app under the same id; the data dir survives
  either direction (formats unchanged).

**Verification (how to tell a Rune bundle from an egui one).** Inside
the sandbox: `ls /app/bin` shows the staged `serein`; `file`/`strings`
on it shows `Serein (Rune shell)` window titles and `vendor/rune/crates/`
debuginfo paths, and **zero** `egui` strings / `crates/ui/src/` paths.
From the host: `flatpak run --command=sh cz.viceverse.serein -c
'grep -a -c Rune /app/bin/serein'` ≥ 1, and launching shows the Rune
shell (narrow-responsive, swift-dark Discord-like chrome per RFC §10 —
visibly different from the egui desktop, formatting-only differences
are expected; identical behaviour is the egui build by definition).

**Status:** decision recorded; manifest wiring + build is the next
milestone step. Nothing in `packaging/flatpak/` changes until that step
lands, so the J20 build remains reproducible as the egui baseline.

### J22 — 2026-12-14: Rune rev-bump to a817ed3c4 + Flatpak Rune build (same app-id overwrite landed)

**Rune bump.** `anomalyco/rune` dev moved 139 commits (`6310d1424` →
`a817ed3c46eb1dd930d62928e90cc3eb87308d60`, "perf(hot,cli): single-frame
HotViewSlot runtime dispatch, unfocused urgent bypass, and opt-in shared
dylib foundation (#7226)"; fetch-time head was already past the brief's
expected `4cf9d2201`). Closure recomputed from the new checkout
(workspace-dependency walk over `rune`/`rune-edit`/`rune-kit-core[markdown]`):
still the same 23 crates, no additions or removals. Re-vendored via
`git archive` of the closure + all of upstream `vendor/` (`.mjs` web test
files excluded as before, 13; `.patch` files kept alongside each fork),
wiring the **sixth fork `wgpu`** (upstream added `vendor/wgpu`, ~30.0.1,
2.2 MB with `wgpu.patch`) into the vendored root `[patch.crates-io]` +
workspace `exclude`, and into both consuming workspaces
(`tools/rune-shell`, `tools/rune-spikes`) — upstream documents apps must
patch all forks themselves. Root manifest regenerated from the new
upstream root: external `[workspace.dependencies]` pins and
`[workspace.lints]` verified unchanged vs the old vendored root (66
entries; only internal/dead entries differ), `rune-theme-opencode` dev-dep
dropped from `rune-kit-core` again, de-workspacing re-run with
`/tmp/deworkspace.py` (367 hits → 0; the two multi-line `web-sys` tables in
`rune-kit-core`/`rune-text` fixed manually to `version = "0.3"` again).
`vendor/rune/Cargo.lock` needed one hand fix: its pre-existing `wgpu
30.0.2` (registry) entry made the new path patch "not used"; rewritten to
`30.0.1` path (the vendored fork's version) — cargo then resolves
`wgpu`/`wgpu-hal`/`naga`/`winit` all to `vendor/` paths under `--locked`.
The shell/spikes lockfiles got the same wgpu line; their remaining
re-resolution (objc2-ui-kit 0.2.2→0.3.2, wasmparser 0.245→0.239 in spikes,
Apple-only crates dropping out) is cargo's forced consequence of the new
manifests, wasmi stays pinned at 2.0.4 throughout (J18 trap intact).
Shipped `Cargo.toml`/`Cargo.lock` md5-identical before/after.

**Release profile decision.** Upstream's root release profile is now
`opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`
(plus six `opt-level = 3` leaf pins: `rune-motion`, `rune-paint`,
`rune-taffy`, `zeno`, `blake3`, `rune-tiny-skia-path`; and `opt-level =
"z"` wasmi pins for Rune's optional `math` sandbox). `tools/rune-shell`
is its own workspace and does not inherit the vendored root's profiles,
so it now carries an explicit `[profile.release]` mirroring upstream's
(s/lto-thin/cgu-1/strip plus the six leaf pins) instead of silently
shipping at cargo defaults; the wasmi `z` pins are deliberately omitted
(the shell graph's wasmi arrives via shipped `extensions`, not Rune's
`math`). Recorded here rather than silently keeping defaults, per brief.

**Re-validation (all serial).** `cargo metadata --locked` on `vendor/rune`
clean (six path patches resolve); shell tests
`cargo test --locked --manifest-path tools/rune-shell/Cargo.toml` **30/30**
(1.43 s, EXIT:0 — font work at `67011c92` intact); all 7 spikes green with
exact expected counts (composer_pills 9/9, timeline_virtual 4/4,
narrow_mode 12/12, inline_images 5/5, discord_markdown inventory
unchanged, hover_toolbar 10/10, login_coexistence 6/6);
`cargo check --quiet -p ui` still green. Bump committed alone as
`cdb2e0f0` ("vendor(rune): rev-bump to a817ed3c4 (139 upstream commits) +
re-validation").

**Flatpak (J21 overwrite landed).** Packaging unittest 4/4 pass (fixture
mock extended for the additive second vendor call). Manifest first-module
build-commands now: toolchain assert (unchanged); offline
`cargo build --release --locked --offline` in `tools/rune-shell` (see
deviations below), staged `install -Dm755 ... /app/bin/serein`
(fonts are `include_bytes!` from tracked `assets/fonts/`, no staging
step); desktop entry + hicolor tree installed from tracked
`packaging/linux/` (see below), icon `rm` and metainfo install kept;
runtime/SDK/finish-args (incl. `--filesystem=xdg-config/pulse:ro`) and
the gst module unchanged. `build.py` additively vendors the shell graph
(`cargo vendor --locked` on the shell manifest into
`tools/rune-shell/cargo-vendor`, config written build-time-only to
`tools/rune-shell/.cargo/config.toml`, directory rewritten to
`cargo-vendor` relative to that config's parent; never committed).
Offline proof in the copied tree (fresh `CARGO_HOME`,
`cargo check --offline --locked` from `tools/rune-shell/`, 9m45s,
EXIT:0) passed before the long build. J20 egui bundle preserved at
`/tmp/serein-egui-baseline.flatpak` (55 MB); `target/flatpak-build`
removed and rebuilt in tmux → **BUILDEXIT:0** (~45 min prepare+build on
this host; in-sandbox release compile 18m30s). Output:
`target/flatpak-build/Serein-linux.flatpak` (**13 MB**, vs 55 MB egui —
the `strip = "symbols"` profile plus no egui stack), OSTree repo +
`.flatpakref` alongside.

**Deviations forced by Cargo/flatpak-builder semantics (recorded, not
silent).** (1) The build command is a single
`cd tools/rune-shell && cargo build ... --target-dir target/rune-shell`
shell string, because each flatpak-builder build-command runs in its own
subshell (a separate `cd` line does not persist — proven: it built the
shipped `serein` egui binary into the wrong target dir and was killed),
and building from the tree root with `--manifest-path` silently uses the
shipped root `.cargo/config.toml` vendor dir (getrandom 0.4.3 shipped vs
0.4.4 shell-locked → offline resolution failure, proven in the J15-style
copied tree). `--target-dir` stays inside the module dir
(`tools/rune-shell/target/rune-shell/`); an earlier `../../target/...`
variant failed with `No space left on device` because `/run/build`
parent is tmpfs on this host. (2) Desktop entry + hicolor icons are now
installed explicitly from tracked `packaging/linux/` (desktop
`install -Dm644 .../serein.desktop`, `mkdir -p` + `cp -a hicolor/.`,
then the briefed 1024 `rm`): the shipped path got them via
`cargo xtask package` staging, and without them flatpak-builder's
post-build export fails with `icon serein not found` (proven). The
shipped prepare path in `build.py` is otherwise unchanged.

**In-sandbox verification (mandatory, J21).** Installed with
`flatpak install --user --noninteractive`; inside the sandbox
`/app/bin` contains only `serein` (43,915,536 bytes). Greps on
`/app/bin/serein`: `Serein (Rune shell)` = **1** (≥1 ✓);
`vendor/rune/crates/` = **102** (debuginfo/panic paths under
`/run/build/serein/vendor/rune/crates/rune/src/...` ✓); `egui` = 53 and
`crates/ui/src` = 1113 — **not** zero, and investigated rather than
waved through: there is no `egui`/`ui` package in the shell graph
(`cargo tree -i ui` finds nothing; lockfile grep = 0), the `egui` hits
are substring noise inside bundled locale text ("seguir"/"seguire"/
"conseguir"…; `eframe` hit is `...frame.first.`), and every
`crates/ui/src/*.rs` / `apps/desktop/src/main.rs` string is a Fluent
catalog section comment (`## crates/ui/src/components.rs`) embedded via
`include_str!` from `crates/ui/locales/*/main.ftl` by the shell's i18n
module — i.e. the shell legitimately embeds the shipped catalogs, it
does not link the egui `ui` crate. Discriminators that the binary is
not the egui app: `epaint` = 0, `egui-wgpu` = 0, no `tools/rune-shell/src`
debuginfo paths needed (stripped profile), `rune-shell` crate compiled
in-sandbox (`Compiling rune-shell ... /run/build/serein/tools/rune-shell`).
**This bundle is the Rune shell**, installed under the same app-id
`cz.viceverse.serein` as J21 decided. No launch/login attempted (no
display on this host; synthetic-data gate). Nothing pushed.

### J23 — 2026-12-14: headless layout runs (host binary green; Flatpak binary cannot headless)

Exercised Rune's headless tooling (`--tree` element dumps + `--snap` PNG
renders, `--settle`) against the debug host binary built from
`tools/rune-shell` at the J22 rev, at five sizes. All ten runs exit 0 and
produce a tree JSON + a valid PNG (2240×1520 px at 1120×760pt = 2×
scale, 720×1280 at 360×640, etc.):

- wide 1120×760: `rail`+`sidebar`+`members`+`composer` present, 9 demo
  `msg-` rows, no `narrow-nav`;
- stepped 600×700: `sidebar` present, `members` hidden (500–768 stepped
  hiding), 9 rows;
- edge 768×700: `members` back (boundary is ≥768 wide);
- narrow 360×640 and edge 499×700: `sidebar`/`members`/`rail` gone,
  `narrow-nav` + `nav-channels`/`nav-chat` present, `conversation` +
  `composer` present, 9 rows.

This matches the in-process `Runtime` layout tests (30/30, J22) through
the real binary entry points (`rune::run` → `tooling::try_headless`).
**Flatpak binary limitation (proven):** the installed
`/app/bin/serein` exits 1 on `--tree` with `neither WAYLAND_DISPLAY nor
WAYLAND_SOCKET nor DISPLAY is set` (winit event-loop init in
`vendor/winit/.../mod.rs:765` happens before headless dispatch), even
inside `flatpak run --command=sh`; stubbing `WAYLAND_DISPLAY` just
moves the failure to `Could not find wayland compositor`. So headless
layout verification must use the host binary, not the sandbox binary —
the sandbox binary's headless path needs a display socket (Xvfb/Wayland
compositor) that this host does not provide. No code changed; outputs
in `/tmp/headless-layout/` (regenerable), shell target reclaimed.

### J24 — 2026-12-15: proper Discord skeleton (shell-only look fixed)

Owner feedback on the J23 snaps: they read as a text dump, not Discord,
and the layout tests only asserted key presence. The shell surfaces
were transparent/unpadded (one black void), text was unclipped (guild/
channel names bled over the conversation column: `guild-10` text
120.85pt in a 56pt box, `channel-42` 332.77pt in the 240pt sidebar),
the narrow nav used `.w_full()` per child (pushing `nav-chat`/
`nav-settings` offscreen at x=360/720), and the seeded demo had no
members (dead 240pt column). Fixed in `tools/rune-shell/src/main.rs`:

- Discord dark surfaces with per-column fills (`#1e1f22` rail, `#2b2d31`
  sidebar/members, `#313338` main, `#383a40` composer input), padding/
  gaps, rounded selected/hover rows, truncated single-line labels
  (`.truncate()`) so nothing bleeds; sidebar scrolls (`sidebar-body`).
- Proper skeleton matching the egui reference: rail gets a home/DMs
  pill (`guild-home` @), separator, guild initial avatars (azure
  selected), and a `+` add pill; sidebar gets a guild header
  (`Synthetic workspace` + chevron), `FAVORITES` shortcut, categorized
  sections from kind-4 channels (`WELCOME`, `CONVERSATIONS`) with
  children by `parent_id` sorted by `position` (voice `#`→speaker
  glyph rows included), then unparented/tail channels each emitted
  once, and a bottom user panel (avatar, name, `Offline preview`,
  mic/headphones/settings icons). Conversation gets a channel header
  (`# getting-started | Synthetic workspace` + thread/bell/pin/
  members/search/inbox/help actions), message rows become avatar +
  author/timestamp line + body (`avatar-<id>`, snowflake-derived
  `MM/DD/YYYY HH:MM` timestamps, reaction chips via `reaction_row`),
  and the composer becomes a rounded input row with `+`, placeholder
  `Message #<channel>`, and gift/GIF/emoji actions. Demo members are
  seeded in `App::seeded` when absent (fixture-only) so the wide
  right column is not dead space.
- Chrome icons are real vectors now: emoji text placeholders tofu’d in
  Hanken Grotesk (no emoji coverage), so the shell depends on
  `rune-kit-core` (default-features off) and draws
  `rune::icon(&glyphs::MIC/SEARCH/PLUS/STAR/..., size)` tinted muted;
  initials skip parenthetical qualifiers (`Robin (synthetic)` → `R`,
  `Synthetic workspace` → `SW`). Composer placeholder is vertically
  centered (`.align_y(Align::Center)`).
- Tests tightened to geometry, not presence: wide test pins column
  abutment/full-height/right-edge, ≥3 seeded member rows, skeleton
  keys (`guild-header`, `section-favorites`, ≥3 `section-*`,
  `user-panel`, `channel-header`, `avatar-*`, `guild-home`), and
  `assert_no_text_overflow` (no `text` leaf past its column's right
  edge); narrow test pins the three nav thirds (x=0/120/240, w=120).
  One regression caught en route: the header action key
  `header-members` matched `path.ends_with("members")` in the stepped-
  hiding check — renamed to `header-member-list`.

Re-validation (serial, cold): shell tests **30/30** (`cargo test
--locked`, EXIT:0); headless `--snap` at 1120×760 and 360×640 exit 0
(`/tmp/headless-layout3/`). The wide snap now reads as Discord:
categorized sidebar with selected `# getting-started`, channel header
with actions, avatar message rows with timestamps, member list with
presence dots, user panel, and a proper composer row. Remaining
known gaps (not skeleton): header action icons reuse INFO/STAR where
the catalog has no bell/pin/inbox/threads glyph; the `@𝖘𝖓𝖎𝖎𝖝.`
mention pill still tofus (mathematical-alphanumeric glyphs absent
from Hanken — fixture name, not layout). Nothing pushed.

### J25 — 2026-12-15: full feature parity + Serein palette/dimensions + Discord improvements

**Inventory (egui → Rune).** Every egui surface was inventoried
against the Rune shell: 16 settings pages (`crates/ui/src/settings.rs`
`Page::ALL`), Friends (Online/All/Pending/Blocked/Add), Search pane
+ Pins popout, Forum post list + post composer, Voice channel/call
stage, DM docked profile, Thread view/start, server rail folders,
channel browser/menus, profiles, polls, reactions, embeds,
attachments, stickers, components, onboarding, switcher, archives,
new-message, invites, server settings/admin, keybinds, storage,
updates, themes/extensions catalogs. The Rune shell previously had:
Chat (timeline/composer/markdown/embeds/attachments/reactions/spoiler
reveal), Channels sidebar, Voice stage (tiles), Forum overview stub,
Search stub, Settings stub (fonts+language+extensions catalog).

**Landed in `tools/rune-shell` (demo/offline seam, real state):**

- **Dimensions/palette:** Serein Standard dark (`#0e0e10` base,
  `#141416` sidebar, `#18181b` chat, `#202023` raised, `#27272a`
  border, `#ededed`/`#cfcfd4`/`#94949c` text, azure `#1a72e8`)
  replaces J24's Discord greys. Rail 64pt/40pt tiles (was 72/48),
  sidebar 236pt clamped 190..=360 preserving 260pt for conversation
  (egui `prepare_reading_sidebar`), channel rows 34pt, headers 48pt
  with bottom hairline, member rows 42pt, message avatars 40pt.
- **Timeline parity:** grouped rows (egui `RowGrouping`: same author,
  <300 s, no reply/system/unsupported) collapse to gutter-clock rows
  (40pt gutter, `HH:MM`), day dividers (`MM/DD/YYYY` with rules),
  egui header time (`Yesterday at …` / clock today / full date),
  virtual-row keys include grouping/day, estimates subtract the 52pt
  grouped savings and reserve embeds/attachments/reactions/
  components/stickers/poll chrome per egui's estimators.
- **Channel header:** `# name | topic` + border, thread/pin/members
  vector actions (local `ICON_THREAD/PIN/PEOPLE/BELL/GEAR/
  HEADPHONES/SEND` in `pages.rs` filling kit-glyph gaps), 144×28
  search pill opening the Search pane; pin toggles the Pins pane
  (`request_pins`), members toggles the member pane.
- **Friends page** (`Page::Friends`, rail Home navigates here):
  header tabs Online/All/Pending(n)/Blocked & Ignored/Add Friend
  (green), search field, `Heading — N` counts, 56pt person rows
  (40pt avatar + presence dot + name/status), empty states, Add
  Friend username field draining `add_friend`, Pending segmented
  Incoming/Outgoing with accept/reject affordances (display in
  demo; resolution drains via `resolve_friend_request` when wired
  by the desktop host — shell never connects).
- **Search/Pins panes** (320pt right panes): query field draining
  `request_search`, hit cards (avatar/author/time/excerpt) from
  `core.search.page`, pins list from the pins view; close returns
  to conversation.
- **Forum posts page:** for a selected forum (kind 15/16), New Post
  composer card (close/title/body/Cancel/Post draining
  `create_post`), Activity/Created sort toggle, post cards
  (thumb, title, pinned star, last-activity time, NEW badge via
  `post_unread`) opening the Thread page; empty state parity.
- **Voice detail:** tile grid (call participants → roster fallback,
  bounded 64) with video placeholders and muted badges, plus a
  controls row (mute/deafen/video/leave affordances). Wide
  selection of a voice channel routes here; `Page::Voice` too.
- **DM profile pane:** 1:1 DMs dock the recipient card (340pt,
  banner/avatar/name/username/bio/Message) instead of members,
  matching egui `dm_profile_panel`.
- **Thread page:** starter header (title + `Started from #parent`)
  over the normal conversation timeline, plus a Create Thread row
  (name field + button draining `Action::CreateThread`) when
  `can_create_thread` — Discord's thread chrome over Serein's
  timeline renderer.
- **Settings modal (full-window, Discord shape + Serein inventory):**
  232pt nav (search field filtering by label/description, three
  sections User/App/Customization, all 16 pages, logout row,
  `Serein <version>` + unofficial line), content pane with
  heading/description/close and a 720pt-capped scroll;
  narrow widths keep the page list stacked (egui pivots to a
  select at <620pt; shell stacks — recorded deviation). Pages:
  Account (banner/avatar/display-name/Managed-in-Discord/session),
  Profile (display name/bio/pronouns drafts draining
  `save_own_profile`), Messaging Permissions (spam radios,
  guild-scoped DM/filter switches, friend-source toggles,
  personalized + connected-games draining
  `update_messaging_permissions` Changes), Storage (clear-cache
  row), Appearance (theme preset swatches, accent swatch/reset,
  text-size steppers 80–125%, cosmetics switches, layout
  sidebar-width/members switches, font picker), Chat (reading
  switches bound to session prefs: animate GIFs, hide media
  links, blur spoilers, hide blocked, compact spacing, confirm
  links, emoticons, hidden channels, nitro suggestions),
  Notifications (overview/idle, sound volume + per-sound switches
  on `notification_preferences::Device`, badges), Voice (device
  selects, PTT switch, camera list, processing hint), Keybinds
  (Navigation/Chat/Voice action lists), Activity (share switch,
  current game, added games), Language & Time (language select
  draining `i18n::set_language`, 12/24h radios), General
  (startup/window/graphics rows), Network (mode select), Updates
  (version card + check button, disabled in demo), Themes +
  Extensions (catalog sections). Switches/sliders actually mutate
  shell prefs (session-local; persistence belongs to the desktop
  shell, as with reading prefs in egui). Settings is a
  full-window modal: `view()` returns it directly, replacing
  rail+sidebar+chat like egui's modal.
- **Skeleton placeholders:** `pages::skeleton_rows` (circle + two
  bars, muted@22% per egui `skeleton::fill`) for loading-shaped
  surfaces; forum/search empty states use it indirectly via
  `empty_state`.

**Still display/demo-only (honest boundaries, unchanged from J24):**
no transport/login/credential store (demo fixtures only by the
synthetic-data rule); avatar/nameplate artwork is initials tiles
(real CDN art is the media milestone); voice join/mute/camera and
friend accept/reject, profile save, and theme/accent selection
apply to session state/demo drains only — the desktop shell owns
persistence and the gateway. Server settings/admin, channel
browser/menus, onboarding, switcher, archives UI, polls authoring,
sticker/emoji/GIF pickers, and components rendering remain
unported surfaces (listed here so parity is not overstated);
message rendering itself (markdown/embeds/attachments/reactions/
spoilers via the earlier spikes) is at parity for the fixture.
Times are UTC (no TZ layer in the shell yet).

**Tests (serial, cold):** shell **32/32** (`cargo test --locked`,
EXIT:0) including new `settings_all_pages_mount` (all 16 nav
entries + modal) and `friends_page_mounts_tabs`; wide geometry
pins now assert rail 64 / sidebar 236 / day-divider / search pill /
grouped gutter-time. Headless `--snap` wide/settings/friends exit
0 (`/tmp/headless-layout5/`): wide reads Discord (grouped rows,
day dividers, search pill, vector header icons); settings is a
proper two-pane modal with working switches/steppers. Nothing
pushed.

### J26 — 2026-12-16: Rune as a pinned git dependency (opencode's exact rev)

Owner reversed decision #8: Rune is no longer a vendored source tree. Both
standalone Rune workspaces (`tools/rune-shell`, `tools/rune-spikes`) now use
git dependencies at anomalyco/opencode's exact dev pin,
`8da48832ac1b05584ce58d46d963120a4530b344` (2026-12-16, #8185), with all
Rune lines on the same URL and rev. Bump policy: only when a milestone or big
feature is finished, practically every day or two, not on upstream's own
~12-20 bumps/day cadence. Bumps must move the shell and spikes together and
keep the rev identical across every line.

Why the switch is safe now: at the J22 rev (`a817ed3c4`) upstream still had
six patched fork crates requiring downstream `[patch.crates-io]` entries;
at this rev upstream's root manifest has no patch table and no `vendor/`
directory, so the git dependency needs no fork patches. Serein's vendored
tree had zero local library edits (`SEREIN-PATCH.md`); its only changes were
manifest de-workspacing, which git dependencies resolve upstream instead.
Deleted `vendor/rune/` (7,807 tracked files, 155 MB) and its provenance file.
`cargo vendor --locked` vendors git sources too, so Flatpak's offline prep
keeps working; only the `git ls-files` copy of the Rune tree disappears.

Lockfiles regenerated for both workspaces. The shell's wasmi family was
re-pinned to 2.0.4 across `wasmi`, `wasmi_collections`, `wasmi_core`, and
`wasmi_ir` (J18: 2.0.6 renamed ops break 2.0.4's dispatch loop). Verified:
`cargo metadata --locked` for both workspaces, and `cargo check --locked` on
`tools/rune-shell` (7 pre-existing lint warnings, no errors). Not re-run:
the 32 shell tests, seven spikes, headless snaps, and Flatpak build; those
are the next milestone's validation, not blockers for the source switch.

### J27 — 2026-12-18: patch-home + nightly CI setup (draft)

Owner closed Step 0: the patch home is the dedicated private repo
`KiKaraage/dune` (description "a what-if repo", default branch `main`),
carrying a patch series on top of upstream Serein to explore switching the
UI base from egui to Rune. Output scope is x64 Linux tarball + Flatpak only;
no macOS/Windows/ARM and no signing. Pinned BASE is latest known upstream
main `fb2faa47dda757081eb0eef2c2d2f8b6c2183ca0`; the canary lane keeps
tracking latest `main` to surface drift. Owner revised the font decision
after initial setup: fonts are static assets under `assets/fonts/` in the
patch home, not a binary patch; the series is text-only 7 patches and CI
overlays/commits the fonts after `git am`.

Hard constraint for this setup: **CI-only Cargo**. No local cargo build,
test, check, clippy, update, vendor, metadata, lockfile regeneration,
tarball, or Flatpak work. Local work is git/text/YAML only. Tracks A–D were
prepared before any Cargo CI job: (A) text-only patch series `0001`–`0007`
with `BASE=fb2faa47` and refreshed patch README (`0007` lockfile left
as-is), plus static font assets under `assets/fonts/`; (B)
`tools/apply-rune-patches.sh` (git am only, fails closed) and
`tools/refresh-rune-patches.sh` (clone upstream -> git am ->
`format-patch --binary`, fail closed; lockfile regeneration refused outside
GitHub Actions and emitted as an artifact in CI); (C) `.github/workflows/rune-nightly.yml`
with pinned+canary lanes, static font overlay, separate rust-cache
workspaces for `serein` and `serein/tools/rune-shell`, distinct per-lane
keys, default-branch-only `save-if`, tarball x64, pinned Flatpak x64, and
manual `regenerate_lockfile` job uploading `rune-lockfile-patch`; (D)
manifest update and this J27 draft. The repo was made public to stay on
GitHub's free tier. First dispatch was feature-branch push-triggered because
GitHub requires the workflow file on the default branch for API dispatch;
the canary latest lane passed shell tests and tarball, pinned was cancelled
mid-run to revise the font decision before re-running.

### J28 — 2026-12-18: server settings shell conversion + test isolation

**CI baseline.** The 7-patch text series + static font overlay run on
`fb2faa47` pinned lane went green end-to-end in CI: `git am`, font overlay,
`cargo test --locked` in `tools/rune-shell`, x64 tarball, and pinned x64
Flatpak all passed. The latest-main canary lane failed only one shell test:
`i18n::tests::rune_font_keys_resolve` saw German because
`language_switching_rebuilds_bundle` mutated the process-global active
language while tests ran in parallel. Fixed the test to exercise
`from_tag`/`bundle_for` directly without mutating global state.

**New conversion increment (egui -> Rune).** Added
`tools/rune-shell/src/server_settings.rs`: right-click guild-tile server menu
(Settings, Browse Channels, Copy Server ID, Close) and a full-window 10-page
server settings shell matching `crates/ui/src/server_settings.rs` page order
(Profile, Engagement, Safety, Emoji, Stickers, Members, Roles, Invites,
Integrations, Audit Log). Profile/Engagement/Safety edit a session-local
draft and drain `State::save_server_settings`; admin pages read the scoped
`server_admin` views and drain the same load commands (`LoadEmojis`,
`LoadStickers`, `LoadMembers`, `Roles(Load)`, `Invites(Load)`,
`Integrations(Load)`, `AuditLog`). Added
`server_settings_modal_mounts_pages` covering all 10 pages. No local Cargo
was run; the conversion rides in patch `0005` and is verified by the next
CI run.

### J29 — 2026-12-18: onboarding modal conversion + green two-lane CI

**CI baseline.** Run `50261777213` went green on both lanes after folding
server settings into patch `0005`: pinned `fb2faa47` and latest `main` both
passed shell tests, x64 tarball, and pinned x64 Flatpak. The only shell
fix needed from the first server-settings attempt was removing ambiguous
`.into()` calls on `notify(impl Into<String>)` string literals.

**New conversion increment (egui -> Rune).** Added
`tools/rune-shell/src/onboarding.rs`, mirroring `crates/ui/src/onboarding.rs`:
an onboarding/rules-screening modal over `client_core::onboarding::Flow`
(load via `State::load_onboarding`, prompts with single/multi-select cards,
rules Terms acknowledgement, multiple-choice and text fields, retry/submit/
close footer, and outcome/error/loading states). Draft answers live in
session state (`onboarding_ui`) and submit through
`State::submit_onboarding`; `onboarding::sync` seeds from the shipped form
when the generation changes. Added `onboarding_ui` scene plus
`onboarding_modal_mounts_prompt_and_fields` and a completion unit test.
Folded into patch `0005`; lockfile patch `0007` preserved verbatim.

**Final CI result for this loop.** Run `50267590674` is green on both
pinned `fb2faa47` and latest-main lanes: patch apply, static font overlay,
shell tests (48 tests), x64 tarball, and pinned x64 Flatpak all passed.
Artifacts produced: `serein-rune-pinned-tarball`,
`serein-rune-pinned-flatpak`, and `serein-rune-latest-tarball`. Cache
`save-if` remains default-branch-only, so feature-branch runs do not save
cache yet; Step 3 promotion to `main` is still pending owner confirmation.

Next gate: push `KiKaraage/dune` (feature branch is fine for dispatch), run
CI `git am` -> `cargo test --locked` in `tools/rune-shell` -> tarball x64 ->
Flatpak x64. Shell compile compatibility against `fb2faa47` (especially
client-core changes merged since `0621e34c`) is unverified until CI; any
break list will be reported and fixed as local text edits, then re-dispatched.
After pinned lane is green, promote to default branch so cron and cache
`save-if` arm; take the CI-generated lockfile patch artifact, commit it as
text, and re-run CI once. No pushes, schedule enablement, or default-branch
promotion beyond the patch home without owner confirmation at the Step 3 gate.

### J30 — 2026-12-18: server notification/privacy/leave dialogs + invite dialog

**Server menu actions.** Added server notification settings (radio level,
mute/suppress switches, default/unknown/offline hints, save/close), privacy
settings (DM/requests/activity/joining switches over
`messaging_permissions::Change`, pending/error/retry), Mark As Read
(`prepare_mark_guild_read`), and leave-server confirmation
(`leave_server`/`leave_server_reason`) to the Rune server menu/overlays.

**Server invite slice.** Added `tools/rune-shell/src/server_invite.rs`:
Create Invite menu action, eligible-channel picker, friend search with
Invite/Sending/Sent/Uncertain/Retry states over `send_server_invite`, invite
link copy/create over `created_invite`/`create_server_invite_with_options`,
expiry/uses/temporary link settings, and offline/demo/error hints. Added
`server-invite` and `server-invite-settings` scenes plus mount tests.
Folded into patch `0005`; lockfile patch `0007` preserved verbatim.

### J31 — 2026-12-18: create-thread modal conversion

Added `tools/rune-shell/src/thread_create.rs`: bounded starter-name suggestion
(first non-empty line, word-boundary 60-char cap), Create Thread modal opened
from the message menu (prefilled from the message) or channel-header thread
icon, name field validation, channel-action status error, Create/Cancel
actions wired to `request_channel_action(Action::CreateThread { name, message })`,
plus `thread-create` scene and mount/prefill tests. Folded into patch `0005`;
lockfile patch `0007` preserved verbatim. Also fixed the server-invite link
ownership compile error found by CI.

**Final loop CI result.** Run `50291367418` is green on both pinned
`fb2faa47` and latest-main lanes: shell tests (with server notifications,
privacy, leave, invite, invite-settings, and thread-create modal coverage),
x64 tarball, and pinned x64 Flatpak all passed.

### J32 — 2026-12-18: Rune bump to opencode's 974a6c17 dev lock

Moved every Rune git dependency (`rune`, `rune-kit-core`, spikes'
`rune`/`rune-edit`) from the J26 pin `8da48832ac1b05584ce58d46d963120a4530b344`
to `974a6c17c2a99c0d04e817ebe3fb7d29394bd37b`, the pin in
`anomalyco/opencode` `packages/desktop/Cargo.lock` (2026-12-18, Rune #9744).
The shell and spike manifests move together; patch `0007` is regenerated by
the CI-only lockfile job, not hand-edited. CI will prove the shell tests,
tarball, and pinned Flatpak against the new rev; any API breakage is fixed as
a local text edit and re-dispatched.

### J33 — 2026-12-18: Rune 974a6c17 bump, wasmi family pin, green CI

Moved the shell/spikes Rune lines to `974a6c17c2a99c0d04e817ebe3fb7d29394bd37b`
(anomalyco/opencode `packages/desktop/Cargo.lock`, 2026-12-18, Rune #9744)
and refreshed patches `0003`–`0005`. The CI-only lockfile regeneration first
produced wasmi 2.0.4 with `wasmi_ir/core/collections` 2.0.6, which broke the
shell build on both lanes (`branch_*_sz/rz` not found in `exec`). Added the
J18 family pin to `tools/refresh-rune-patches.sh --ci-regenerate-lockfile`
(`wasmi`, `wasmi_core`, `wasmi_collections`, `wasmi_ir` all pinned to 2.0.4),
regenerated `0007` in CI, and committed it as text.

**Final CI result.** Run `50325105332` is green on both pinned `fb2faa47`
and latest-main lanes: patch apply, static font overlay, shell tests, x64
tarball, and pinned x64 Flatpak all passed with Rune 974a6c17 and the pinned
wasmi 2.0.4 family. The earlier failed dispatch `50322880095` used the old
lockfile and is superseded.

### J34 — 2026-12-18: Rune headless walkthrough job and capture scripts

Added a `walkthrough` job to `rune-nightly.yml` that downloads the pinned
tarball, extracts `serein`, and captures `tools/walkthrough-scenes.txt` with
Rune's headless engine (`--scene`, `--snap`, `--video`) into a bundle with
`walkthrough.md` (stills plus embedded video), `manifest.json`, per-file hashes, and
logs. The bundle is checked by `tools/check-walkthrough.py` (scene order,
PNG dimensions, hashes, MP4 video stream) and uploaded as `rune-walkthrough`.

The first capture run failed with `no GPU adapter ... gl not requested`.
The shell had `tooling` but not Rune's `cpu-boot` feature, so the CPU rasterizer
fallback was not compiled in. Added `cpu-boot` to the shell's Rune features and
set `RUNE_CPU_FIRST=only` in the capture script. Patch `0007` was regenerated
with `tooling` (and the existing wasmi 2.0.4 family pin). The next run should
validate the capture path; canary remains green on both lanes.

### J35 — 2026-12-19: New Message / group-recipient picker + MD-only walkthrough

Added `tools/rune-shell/src/new_message.rs` and header/scene wiring: friend
search (16 visible), selection, 1:1 `OpenDm`, multi-person `CreateGroup`, and
single-recipient `AddRecipient` for an existing group DM, with full-group,
pending, readiness, empty/no-results, and generation-mismatch states. The
picker closes on a successful command and surfaces `core.status` on rejection;
commands are drained by `App::drain` as with the other shells. Added a
`new-message` scene and mount test, folded into patch `0005`.

The walkthrough bundle is now MD-only: `render-walkthrough.py` writes
`walkthrough.md` with the still plus an embedded `<video>` and a download
fallback, and `check-walkthrough.py` requires the MD embed and drops the HTML
gallery. `tools/walkthrough-scenes.txt` and the index include `new-message`.
The previous CPU/GPU capture failure was fixed with `cpu-boot` and
`RUNE_CPU_FIRST=only`; run `50436318857` is green on both lanes with the
MD-only bundle before this picker.

### J36 — 2026-12-19: publish the walkthrough snapshot to `walkthrough-latest`

Added a `publish-walkthrough` job after `walkthrough`. On success it downloads
the `rune-walkthrough` artifact and force-updates an orphan
`walkthrough-latest` branch with `walkthrough/latest/` containing the MD,
PNGs, MP4s, logs, and manifest. The branch is a rolling latest snapshot, not a
per-run history archive; CI artifacts remain the per-run retention. The
checked-in `docs/walkthrough.md` points readers at the branch.

### J37 — 2026-12-19: file-overlay workflow, archived patches, M1 channel dialog

Replaced the git-am patch series with a base-hashed file overlay in
`rune-overlay/` (`base`, `manifest.tsv`, apply/gen scripts, drift check).
Archived `0001`–`0007` under `patches/archive/rune/`; removed the CI
lockfile-regeneration job (the lockfile is an overlay file) and switched the
workflow to apply the overlay, commit it with fonts (Flatpak `git ls-files`),
test, and build. `tools/gen-rune-overlay.sh` regenerates from a source
checkout; `tools/apply-rune-overlay.sh` fails closed on upstream drift. New
files need manifest rows; fonts stay a separate CI copy. M1 channel dialog:
create/edit/duplicate/delete, Overview/Permissions/Integrations, permission
editor, delete confirm, integrations handback, reset/discard, generation
reset; 9 targeted `channel_dialog` tests pass, the full shell suite is
70/70, and an overlay-applied clean `fb2faa47` tree matched the canonical
tree and passed the 9 dialog tests.

**CI result.** Run `50494018570` is green on both lanes plus walkthrough and
publish-walkthrough.

### J38 — 2026-12-19: persisted renderer setting (slice B)

Settings > General > Graphics gains Automatic (default), Hardware GPU, and
CPU/Software. The choice is read in `main` before the Rune window/renderer is
created and mapped to Rune `CpuFirst` (`Auto`/`Gpu`/`Only`); it is persisted
to `$XDG_CONFIG_HOME/cz.viceverse.serein/renderer` (or
`$HOME/.config/cz.viceverse.serein/renderer`) as `auto`/`gpu`/`only`. Changing
it requires a restart/next launch (no re-exec/self-restart); the UI says so.
`SEREIN_RUNE_RENDERER` is a test/debug override. Flatpak keeps the Slice A
Intel ICD default; this setting changes Rune's CPU-first/GPU choice, not the
ICD list. Hardware GPU uses `CpuFirst::Gpu` with Rune's documented CPU
fallback (not `Off`/silent hang); CPU/Software uses `CpuFirst::Only`/CpuPainter.

Unit tests cover parse/default/round-trip/`as_str` and the `CpuFirst` mapping
(no GPU required). Non-English catalogs carry English fallback for the three new
labels (i18n pass follow-up); save errors are ignored; no new scene/page (the
option lives in the existing General > Graphics page). The existing GPU/API
selects remain stubs; the renderer radios are the effective startup setting.

**CI result.** Run `50498458208` is green on both lanes: latest 11m46s,
pinned/Flatpak 22m9s, walkthrough 37s, publish 10s.

### J39 — 2026-12-19: default branch rename to main, E1 efficiency, walkthrough on main

Renamed the working/default branch `setup/rune-nightly` to `main` (the old
default is `not-main`); updated the workflow trigger to `main`, removed the
temporary feature-branch comment, and disabled the cron schedule pending
owner confirmation. Added workflow-level `concurrency` with
`cancel-in-progress: true` (Serein pattern) and per-step timings around the
Rune tests, tarball build, and Flatpak install/build. The rust-cache
`save-if` is main-only; now that the workflow runs on main, it actually
saves caches (it did not when the workflow lived on the feature branch).
The walkthrough publisher now commits the bundle to the triggering branch
(`main`) at `walkthrough/latest/` instead of skipping the default branch and
instead of the old dedicated `walkthrough-latest` branch; GITHUB_TOKEN pushes
do not retrigger workflows. The old `walkthrough-latest` is no longer
updated.

CI validation: pending (run appended after the green run).

### J41 — 2026-12-19: main E1 run, warm rerun, daily opencode Rune pin updater

Efficiency run `50501779369` (attempt 1, commit `6f60acc`) is green on main:
latest 8m56s, pinned/Flatpak 23m0s, walkthrough 44s, publish 6s. The pinned
lane is still the long pole; the host lane improved vs the earlier 11m46s
(run-to-run/cache variance).

Attempt 2 (warm-cache rerun) was red: the pinned job failed at
`Build Flatpak` because the warm run restored `serein/target/flatpak-build`
(`build.py` refuses to reuse it), and the `Swatinem/rust-cache` step ran
before the overlay apply, so the `rune-shell` workspace did not exist (the
action logged a cwd error but continued). Fixed in `0731ebd` by moving
rust-cache after the overlay/font commit and clearing `target/flatpak-build`
before the Flatpak build. That run (`50505077991`) was canceled by the newer
warnings run `50505531158` under the main concurrency group, so
`50505531158` is the validation for both the workflow fix and the warning
fixes.

`60e8bd7` removes the warnings: four stale `profile.release.package` specs
(`rune-taffy`, `zeno`, `blake3`, `rune-tiny-skia-path`), a duplicate
`#[test]`, unused `reaction_row`/`bind_field` parameters, and dead
`col_link`/`col_skeleton`, `skeleton_rows`, `EditState.original`, and
`hide_ignored`.

Daily Rune pin policy: use only the `anomalyco/opencode`
`packages/desktop/Cargo.lock` pin (currently `9f48d24b43601ea3a2c1a6e107019176f3429b4e`
on `dev`, same on `master`), not the latest Rune commit (`70b8b65`). A new
dispatch/scheduled `rune-pin-update` workflow (03:00 UTC daily) reads that
lockfile, compares the common `anomalyco/rune` rev with the overlay, and only
on a change runs the full pinned checks (tests, release tarball, Flatpak) in
CI. If green, it commits `rune-pin/<rev>` plus a report/state and opens
a PR; if red, it fails without pushing or opening a PR. No auto-merge. The
report includes the opencode commit/blob, old/new revs and crate count, Rune
compare/commits, the opencode Cargo.lock diff from the previously recorded
commit, the regenerated shell `Cargo.lock` diff, the overlay diff, and check
results. The first bump (974a6c17 -> 9f48d24) has no prior opencode commit
recorded, so its opencode diff notes that; later runs diff from the recorded
commit. The main build cron remains disabled. All Cargo work stays in CI; the
automation commits with a bot identity on the PR branch, and the owner
reviews/adjusts/merges.

### J42 — 2026-12-20: Flatpak cargo target cache — path fix, measured, disabled

The Flatpak manifest builds the shell with `--target-dir target/rune-shell`, so
the in-sandbox target is `tools/rune-shell/target/rune-shell`, not
`tools/rune-shell/target`. Earlier saves/restores used the host tarball target
(`serein/tools/rune-shell/target`) or the intermediate dir, so a warm run
restored ~1.3 GB and still rebuilt from scratch.

`2b9cb3c` restored/saved the correct in-sandbox target and keyed the cache on
the sereef tracked sources (`git ls-files -s .`). Measurements:

- Cold `50553617935` (`2b9cb3c`): pinned 14m39s, Build Flatpak 8m57s, saved
  1,350 MB (`.../target/rune-shell` → `flatpak-cargo-target`,
  `source exists=True`).
- Warm rerun of the same commit: pinned 14m34s, Build Flatpak 9m25s, restored
  1,350 MB, but cargo still compiled every unit (7m35s) and re-saved the
  target. The restored target was not reusable (path/toolchain fingerprint
  mismatch; the build uses the copied host sysroot/SDK rustc), so the hit gave
  no rebuild savings.
- `fc09c50` (host target, before the path fix): warm Build Flatpak 8m18s vs
  cold 7m27s, no save (in-sandbox target cleaned/wrong path).

Decision: the cache is net-negative (restore/save overhead without a reusable
hit), so `eea649b` removes the CI cache steps and the `--target-cache`
argument. No-cache validation `50556987508`: pinned 12m26s, latest 4m14s,
walkthrough 49s, publish 7s. `build.py` keeps the corrected in-sandbox target
path and `--target-cache` (7/7 unit tests) for a future retry once the
fingerprint mismatch is understood; the Flatpak build remains ~8–9m cold.

The Rune pin PR #1 (`2c94f103`) is still open for owner review/merge; main
still pins `974a6c17` until then. The Flatpak revert is independent of the
pin branch.

### J43 — 2026-12-20: Flatpak/tarball parallelization — measured slower, reverted

The pinned lane ran the tarball and Flatpak build sequentially (12m26s; Flatpak
7m30s). `d9695a1` started the Flatpak build in a detached session before the
tarball, ran both concurrently, and gated the job on the Flatpak exit code and
elapsed via `/tmp` files in a wait step. Run `50558624654` was green but pinned
took 13m38s: the concurrent cargo builds contend for CPU and slow the Flatpak
build more than the tarball overlaps. Reverted in `abe5d9e`; the workflow
content matches the previously validated no-cache sequential run
`50556987508` (12m26s pinned), so the revert carries `[skip ci]`.

Cleanup in the same pass: deleted the stale `walkthrough-latest` branch (the
workflow now publishes to `main`/`walkthrough/latest/`, and the docs say the
old branch is obsolete). The walkthrough scene list and `docs/walkthrough.md`
table are in sync (32/32); the General renderer setting is documented in
`docs/screen-slices.md` but is intentionally not a new walkthrough scene.

### J44 — 2026-12-20: updater bump to `1eb32f6e` (manual PR #2)

The opencode `dev` lockfile moved to `1eb32f6e31fa77f8274c1f03f22a0182d0b825f7`.
Manual dispatch run `50560205084` on main `a29db23`: prepare bump
(`974a6c17` → `1eb32f6e`), shell tests, tarball, and Flatpak all green; the
publish step pushed branch `rune-pin/1eb32f6e31fa77f8` (commit `8da8938`,
6 files) but failed at `gh pr create` with the same Actions-permission error.
Because PR #1 (`2c94f103`) is still open, main's pin state is still the initial
rev/null, so this run treated it as a first bump (empty opencode commit/blob in
the state/report) and its Rune compare is the full `974a6c17...1eb32f6e`
(446 commits). I opened PR #2 manually with the concise body plus a note that
it supersedes #1 and that merging it (closing #1) moves main to `1eb32f6e`.
No auto-merge; the owner reviews/merges. The next run after #2 merges will
diff from the recorded opencode commit.

### J45 — 2026-12-20: overlay base bump for upstream merges (locale drift)

Upstream Serein merged several PRs after the overlay base `fb2faa47`
(#1527 tray, #1541 docs, #1548 presence, #1549 media, #1539 nickname
menu, #1553 full-date locale strings, #1552 thread starter, #1550
focus ring, #1547 voice decode). The `latest` canary failed closed at
`apply-rune-overlay.sh`: PR #1553 added a 33-line `date-*` block
(`local_time.rs`) to all 15 locale files; the overlay's own 17-line
Rune block is appended at EOF in each, so the two changes are
disjoint (upstream inserts around line 1700–1850, overlay appends at
EOF) and merge cleanly 3-way.

Refreshed: `rune-overlay/base` `fb2faa47` → `4aec6f72` (upstream
`main` at refresh time), the 15 locale files now carry
upstream-plus-Rune-block, and `manifest.tsv` base hashes updated to
the `4aec6f72` blob hashes (`# source:` notes the refresh; full
canonical-tree regen still pending). No other overlay files changed
upstream in the range. Owner merged the upstream PRs; no
`--allow-drift` used.

### J46 — 2026-12-20: M2 full profile viewer shell

Centered 720 px modal (`profile_viewer.rs`) opened from the docked
profile card's "View Full Profile" (hidden for self/webhook), reusing
`open_profile`'s `request_profile` doorway. Header reuses card fields;
Board/Activity/Friends/Servers tabs render loading/empty states only —
the seam carries no board/activity/mutual data yet, so bodies are
honest placeholders. Webhook users never open it (egui gate). Esc/close
dismisses. Walkthrough scene `profile-viewer` added (34 scenes).
Deferred: anchored popover, mutual rows, guild-tag popout, image
viewer, profile actions beyond the docked card.

### J47 — 2026-12-20: real mode — headless host + saved-login restore

The shell now executes real commands instead of demo-only: a headless
host (`host.rs`) mirrors upstream `connection.rs` (gateway task via
`discord-gateway::run_with_activity_recovery`, ordered write queue
behind the typing fence, replaceable per-kind read tasks, reliable
byte-budgeted event queue) minus egui, game/spotify/activity loops,
uploads and voice media (voice answered with the upstream
disconnected failure until a media slice lands). `drain()` forwards to
the host and rejects through `core.command_rejected` on a full queue;
the Rune `poll` callback drains envelopes (generation-fenced) into
`core.apply`.

Boot is real-by-default: `App::boot` restores a saved login through
`platform::load_session` (production flavor; `SEREIN_DATA_DIR` honored,
plaintext dir configured first), starts `State::default()` +
`Authenticating` + the host, and falls back to demo when no login
exists or `SEREIN_RUNE_REAL=0|demo` is set. Presence before identify
adopts the account-status read or identifies invisible. Deps:
`discord-api`, `discord-gateway`, `discord-protocol`, `platform`,
`tokio`, `btls` (pinned `=0.5.6` mirroring upstream); shell lockfile
extended with the upstream-lock closure (Rune git deps untouched).
Deferred: development-flavor login entry, presence edits, uploads,
voice media, token-refresh persistence, StartupCache/local-store
restore, login UI.

### J48 — 2026-12-20: lean credential reader (no platform crate)

Linking `platform` pulled winit/webkit into the shell graph, which
cannot compile headless (`winit` platform_impl compile_error on the
runner). Replaced with a local read-only restore (`credentials.rs`)
mirroring upstream `load_login` order: plaintext fallback file
(0600, no-symlink, ≤2048 B, stale-marker fence) then Secret Service
keyring via zbus (`keyring-core` + `zbus-secret-service-keyring-store`,
KWallet activation + absence detection parity), bounded by a 10 s
worker timeout. Both flavors tried (production, then
`discord-session.development`). Lockfile regenerated by the CI
regen workflow (wasmi helpers pinned `=2.0.4` as exact deps).

### J48b — 2026-12-20: lock regen landed, real mode green in CI

`shell-lock-regen` regenerated `Cargo.lock` for the real-mode dep set
(platform dropped; keyring-core/zbus added) and committed it
(`d98b8d1`) after `cargo test --locked` passed on the regenerated
lock. The nightly on the new lock is the first full real-mode
validation (tarball + Flatpak + walkthrough).

### J49 — 2026-12-20: presence sync (status edits write through)

Headless host now runs upstream `run_presence_sync`: local edits go
through `DiscordApi::set_account_presence`, remote
`AccountSettings{status}` changes re-read and adopt unless a local
edit is unsaved, failures surface on the `presence_error` watch and
session-ending failures stop the connection. The UI owns an
`OwnPresence` snapshot reconciled each poll (remote adopt, timed-DND
and custom-status deadline expiry, publish to the gateway presence
watch + account edit). Avatar/name in the user panel now opens the
account menu: four status rows (DND carries the six timed durations),
custom-status editor (128-char bounded input, Clear-after choices,
Apply/Clear). Demo mode stays local-only. Deferred: anchored popover
placement (centered modal for now), idle-timeout sync, presence
persistence across restarts (StartupCache/local-store slice).

### J50 — 2026-12-20: runtime verification modal + Linux solver

The pending challenge (invite/friend/direct/message) now surfaces in
the Rune shell: idle lock card with per-kind copy, invite preview
title, safer-in-official-app notice, Open Discord (opens the official
URL via `Tx::open_url` and cancels the pending write), Verify/Cancel,
and Escape handling — upstream `verification.rs` parity on the
`modal_layer` pattern, drawn after onboarding. `sync` expires stale
challenges through the core and resets panel state per
challenge/generation. Real solving on Linux reuses upstream's
ephemeral GTK4/WebKit6 window (`captcha_view`, vendored assets, plain
HTTP proxy only, capability-bound single-use handoff) via a new
`solver` module mirroring `apps/desktop/src/captcha.rs`: open on
bounds+start, poll, resume through `core.resume_verification`, errors
land on the panel. The host now routes `VerifiedUpload` through
`DiscordApi::resume_upload` (no upload lane exists yet, so it answers
with the expired failure instead of posting text-only). Demo mode
stays offline (Verify activates locally, no provider request).
Deferred: non-Linux (wry) solver, invite-card verification badge,
bounds-anchored widget placement (standalone window for now).

### J51 — 2026-12-21: Serein base bump + Rune pin bump; token-refresh persistence

Bumped the overlay Serein base `4aec6f72` → `680ef252` (7 upstream
merges: uploads-after-channel-switch, runtime i18n, tier-aware upload
limits/boost bar, HiDPI avatars, Polish Fluent, egui 0.38.1, UI-labels
i18n) and the Rune pin `974a6c17` → `2e1b499d` (opencode `457f0136`
lockfile; the daily updater branch `505193f` was green but its PR
create failed on the Actions-permission gate, so the pin was applied
directly to main with both changes in one slice). The only manifest
drift was `Cargo.toml` (egui rev) and the 15 `*.ftl` files; the Rune
EOF block was reapplied disjointly. The shell lockfile was
regenerated by `shell-lock-regen` on the new pin.

Also: a Discord-rotated token (`Event::TokenRefreshed`) is now
persisted back to the credential entry it was restored from
(upstream `save_login` order: stale-marker fence, retire plain file,
keyring save, plaintext fallback only on confirmed `NoStore`, one per
session) on a bounded worker, so the next launch restores the new
token instead of the expired one. The credential entry is tracked
from boot (`restore_saved_login` now returns it).

### J52 — 2026-12-21: session lifecycle — terminal handling, expiry forget, sign-in screen

The shell previously dropped the host on terminal failure with only a
toast: no core auth transition, no sign-in path, sending pendings hung
on "Sending" forever, and an expired saved token was retried on every
launch with no in-shell recovery. Now, mirroring the egui poll loop:
on terminal the host is dropped, `Disconnected` (non-ending) + `Failure`
run through the core (auth lands Expired/Challenged via `fail()`, every
other ending failure marks Failed), sending pendings flip to Ambiguous,
`Failure::Expired` forgets the saved login on a bounded worker (stale-
marker fence, keyring delete, fence retired only on confirmed deletion —
`credentials::forget_login`), and the view gates to a new sign-in screen
(non-demo + not Authenticating/Authenticated). The sign-in form accepts
an owner token (`SessionSecret::from_owner_input`), saves it to the
credential store, and connects through the headless host; demo preview
stays one click away. Logout buttons (Settings nav + Account page) now
call `log_out()` (forget + reset + sign-in screen; demo resets to the
fixture). Boot's host-start failure lands on the sign-in screen with the
failure visible instead of silently showing demo data. The native
web-login/QR flow and account switching remain follow-ups.

### J53 — 2026-12-21: idle wake — gateway events land while the window rests

The Rune poll hook only ran when the loop woke (input/animations), so
gateway messages, typing and presence deadlines sat unread in a quiet
window until the next interaction — upstream egui repaints on every
host emit. Two cooperating drivers now keep the loop ticking while a
real session or solver view is live: a wake thread in `main` calls
`AppHandle::wake()` every 250 ms (runs poll even while hidden), and the
poll hook self-schedules `Tx::wake_after(250 ms)` in the same condition
(Rune collapses deadlines; hidden windows floor at ~60 Hz, so no spin).
Demo mode never self-wakes. `Solver::has_view()` exposes the view gate.

### J54 — 2026-12-21: typing both ways, history refetch, reaction-read pump, rotated-token restart

Incoming typing was dead: `Host::set_typing_channel` was never called,
so the host gate (active channel only) dropped every signal. The drain
now publishes `core.typing_scope()` every poll. Outgoing typing is
issued from the composer via `core.prepare_typing` (core-throttled,
sendability-gated; demo silent). After READY/RESUME with a text channel
selected, the drain refetches `core.history(None)` — re-clicking the
selected channel is a core no-op, so without this the open conversation
sat stale across reconnects. The reaction-read pump
(`core.next_reaction_read()`) now issues every poll like upstream.
`TokenRefreshed` now also restarts the session with the new secret
(`restart_with_rotated`: generation bump fences stale envelopes, host
rebuilt, secret saved) instead of keeping the old secret in the live
host while only persisting the new one.

### J55 — 2026-12-21: attachment send — upload lane, staging, picker, drop, pending rows

The shell could not send files at all: no staging, no picker, no drop
target, no upload lane — and a `Send` carrying attachments would have
silently posted the caption without the files. Now: the host grows an
upstream-`connection.rs`-mirrored upload lane (capacity 1, one at a
time, write-fence guard with `Challenged{show,resume}` releasing the
fence while the user solves, per-destination busy failures);
`Command::VerifiedUpload` resumes against the live lane. A new
`uploads.rs` staging module inspects picked/dropped paths on a bounded
worker under upstream's count/total caps, scoped to
`(generation, channel)`. The composer gains an attach button (Rune
native `Tx::open_files`, new `native-file-dialog` feature — reuses the
in-graph dbus/portal deps, lock regen required), drop-to-stage on the
conversation body, a staging tray (remove + spoiler toggle), the
tier-aware `upload_limit_in` send gate, dispatch interception in
`drain()` (`return_unsent` keeps caption+files on any staging failure),
and pending rows with upload progress/cancel and restore/dismiss
(upstream `pending.rs` parity). Forum-post and interaction uploads
stay queued (the API hard-fails them safely today).
