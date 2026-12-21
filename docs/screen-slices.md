# Serein — every screen slice in the current code

Status: descriptive inventory of the **current egui UI** (`crates/ui`, `apps/desktop`),
based on source reading only. Nothing here is a claim that a slice is reachable by a
particular account, guild, permission set, platform, or build flag; each item's
conditions are the ones the code actually checks.

## How to read this list

- A **slice** is one distinct on-screen state: what the user sees, including empty,
  loading, error, disabled, and preview variants. A screen with a tab is several
  slices, not one.
- **Guild == server** in this codebase and in Discord's data model. "Opening a guild"
  and "opening a server" are the same action (select it in the server rail); the
  difference in this document is only *where you are* after opening it (channel list
  with no channel, a channel, settings, etc.).
- "Screen" includes full-window surfaces and full-screen-ish modals. Transient
  popovers/menus are listed separately because they overlay the base screen rather
  than replace it.
- Combinations are mostly a product of independent axes. The axes are listed in
  §11; the explicit combinations in §12 are the ones worth testing as separate
  cases. Where the code replaces one surface with another (settings over chat,
  fullscreen over everything, plugin interface over panes), that is called out.
- Source references are to the current tree; line numbers move, file/symbol names
  are more stable.

Main files: `crates/ui/src/lib.rs` (frame composition, shell, conversation dispatch),
`friends.rs`, `forum.rs`, `voice.rs`, `settings.rs`, `server_settings.rs`,
`switcher.rs`, `search.rs`, `new_message.rs`, `join_server.rs`, `onboarding.rs`,
`verification.rs`, `setup.rs`, `screen.rs`, `archives.rs`, `thread_create.rs`,
`forwarding.rs`, `polls.rs`, `attachments.rs`, `profiles.rs`, `messaging_permissions.rs`,
`server_privacy.rs`, `server_notifications.rs`, `channel_menu.rs`, `server_menu.rs`,
`profile_edit.rs`, `theme_editor.rs`, `keybinds.rs`, `fonts.rs`, `registered_games.rs`,
`server_admin.rs`, `server_roles.rs`, `server_invites.rs`, `server_integrations.rs`,
`server_audit_log.rs`, `server_stickers.rs`, `notification_settings.rs`, `account_menu.rs`,
`user_menu.rs`, `extensions_ui.rs`, `interface_ui.rs`, `start_screen.rs`, `rtl.rs`,
`proxy_auth.rs`, `recovery_demo.rs`; boot/session in `apps/desktop/src/main.rs`,
`apps/desktop/src/sign_in.rs`, and `apps/desktop/src/native_login.rs`.

Your examples, mapped:

1. Friends screen (Online) → §3, **Online tab** (default), including its empty/search/presence-warning states.
2. Friends screen (All) → §3, **All tab**.
3. Friend screen (Pending) → §3, **Pending tab**, which is the separate friend-requests page with incoming/outgoing segments, accept/decline/cancel, and its own empty states.
4. Add Friend screen → §3, **Add Friend tab**, the manual-username page (not a suggestions list).
5. Opening a DM → §4, **Direct message (1:1)**, with entry points from Friends, profiles, the switcher, the new-message picker, chat links, and menus; call/search/profile variants are nested there.
6. Opening a group DM → §4, **Group DM**, including the add-recipients picker and group voice.
7. Opening a guild → §5, **Select a guild in the server rail**: channel list with restored/last channel or the no-channel placeholder; then the relevant §4 channel slice (text/thread/forum/voice/stage). Server settings are §8.
8. Opening a server → same object as a guild (§5), plus the create-server/join-server flows in §5 and server administration in §8.
9. Ctrl+K launcher → §6, **conversation switcher**: empty query/recent-first, query results, no matches, narrow/wide, IME composing, current tag, and the channel-vs-friend target behavior; it is not available over fullscreen voice/video.

---


## Porting order (parity-audit priorities)

The inventory is grouped by source area; the porting order is the audit's gap
list. Work these milestones in order, one commit plus one CI loop each.

| Milestone | Slice(s) | Why it is next | Status |
| --- | --- | --- | --- |
| M1 | Channel settings / Edit Channel modal — §9 **Channel dialog**, §4 channel header/permissions | Was the largest audit gap and channel-scoped (distinct from the already ported server settings); the shell's channel menu is only copy-link/archive/mute/close | done in the Rune shell (M1 overlay); the egui app still lacks it |
| M2 | Profile edit modal — §7 **Profile**, §9 profile viewer/popover | Settings > Profile editor is ported (global name/bio/pronouns + save); the full viewer/popover with Board/Activity/Friends/Servers and profile actions is not | partial: editor + viewer shell (tabs, loading/empty) ported; popover, mutual rows, actions queued |
| M3 | Search filters modal — §6 conversation search, §9 filters | Search pane is text-query only; needs From/In/Mentions, Has, date, author type, pinned | queued |
| M4 | Runtime verification/captcha — §1 invite/verification, §9 | Onboarding is ported; invite/friend/DM/message challenges, verify/cancel, retry are not | partial: modal + Linux solver + resume/cancel ported (J50); non-Linux solver queued |
| M9 | Session lifecycle / sign-in — §1 boot/sign-in | Shell dropped the host on terminal failure with no auth transition, no expiry forget, no re-login path; expired token retried every launch | partial: terminal handling + expiry forget + token sign-in screen + logout wired (J52); native web-login/QR and account switching queued |
| M6 | Attachment/media viewer and players — §4 messages, §9 attachment viewer/fullscreen video | Labels/cards only; no fullscreen viewer, zoom/pan, or media playback | queued; sending landed (J55) |
| M5 | New Message / group DM picker — §4 DM/group, §9 picker | Prototype ported in patch `0005` (`new_message.rs`): issues the command and closes immediately, no await of `group_action_completed`/`select_created_group`, commands drained/logged not executed, group add requires exactly one recipient, entry is the header button (not the egui DirectMessages heading action), full egui search/roster/captcha/invite nuances incomplete | prototype ported; completion backlog |
| M7 | Moderation confirmations + contact editor — §8 member moderation, §9 contact editor/member moderation | Members page is list-only; no timeout/kick/ban and no note/nickname editing | queued |
| M8 | Remaining breadth — §4 threads/forum/archive, §2 shell/panes, §5 guild, §6 switcher, §7 other settings, §1 boot, §10 extensions | Continue after the dialog gaps; each slice is still a separate CI loop | later |

Physical reading order: §9, §4, §3, §8, §7, §2, §5, §6, §1, §10, then the
reference axes §11–§12. Section numbers are stable anchors, so cross-references
such as "Server settings are §8" stay valid when the body is reordered.

## Rune shell port status (overlay M1 + follow-ups)

The rest of this document inventories the **egui** UI. This section records the
Rune shell port on `main` (canonical overlay `rune-overlay`, the
`0001`–`0007` patch series is archived, and M1 is a follow-up) so the audit
gaps are not misread as "not started". The shell is a preview/prototype
port against the shipped `client_core` seam: commands are drained and logged,
not executed by this binary, and several pages are deliberate stubs.

Ported and wired:

- **Shell chrome**: narrow/wide layouts, rail/sidebar/channel list, user panel,
  member pane, DM/profile panes, search/pins panes, forum posts, thread view,
  voice detail, Friends page, home/DMs, polls, components, stickers, onboarding,
  switcher, channel browser, archives, join-server input, server menu with
  notifications/privacy/leave dialogs, channel menu (copy link/archive/mute/close),
  post menu (reply/forward/thread/edit/delete), inline edit + delete confirm,
  app title bar (Custom/Native/Hidden, 36px, caption buttons, Close app),
  Settings opened from the gear/avatar and closed by X/Esc/Back, and instant
  navigation swaps (`instant_changes` on the persistent containers, so channel/
  server/Friends/chat switches do not replay the default enter/exit opacity fade).
- **User settings (16 pages)**: all pages mount. Depth varies — Profile is a real
  editor (name/bio/pronouns + save via `save_own_profile`); Language & Time,
  Appearance, Chat, Notifications, Voice, Storage, Messaging Permissions and
  General have real controls (General also has the title-bar radios, tray switch,
  and Close app); Account has an Edit Profile jump but its logout row is inert;
  Keybinds is a read-only chord list (no recording); Activity, Updates, Themes,
  Network (stubbed as "Direct — no bypass (preview)") and the Extensions catalog
  are minimal/preview.
- **Server settings (10 pages)**: all pages mount. Profile/Engagement are real
  forms with a Save Changes bar (pages 0–2); Members/Roles/Invites/Integrations/
  Audit Log are list-only stubs. No member moderation.
- **Thread create**: real modal (starter context, suggested/editable name, error
  status). It closes when the channel action is *accepted*, not when
  `channel_action_succeeded` arrives, and does not select the created thread —
  the egui success/find/select flow is not implemented.
- **Forward message**: dialog with destination search (16), up to 5 pinned
  targets, source preview (spoiler hidden, 240-char truncation,
  attachment/embedded-only/missing copies), optional note, per-target statuses
  read from `core.pending` (sending/rejected/ambiguous/confirmed), and a
  Done/Cancel footer once anything is sent. Not implemented: targets/note
  locking after submit, send disabled when no targets, and the cannot-forward
  gate (it relies on `prepare_forward` returning no commands).
- **Poll creator**: question (300), answer rows (add, remove down to two),
  duration select (1/4/8/24/72/168 h), multiselect switch, validity gating via
  `Create::valid()` + `can_create_poll`, and an invalid hint. Not implemented:
  per-answer emoji, a posting lock/"Posting" state, an in-dialog error notice
  (it notifies instead), and awaiting `polls.created` (Post closes immediately
  after issuing the command).
- **New Message picker**: prototype as described in M5 above — issues the command
  and closes immediately; no await of `group_action_completed`/`select_created_group`;
  commands drained/logged not executed; group add requires exactly one recipient;
  entry is the header button, not the egui DirectMessages heading action; full
  egui search/roster/captcha/invite nuances incomplete.
- **Server invite dialog**: picker (channel select, no-eligible-channel warning,
  friend search with send statuses, link row create/copy, edit-link opens
  settings, permission warning) and settings (expiry 30 m–30 d/never, max uses
  none/1/5/10/25/50/100, temporary membership, generating/pending, back to
  picker) — close to the egui slice.
- **Profile panes**: a docked 340 px card (banner/name/username/pronouns/bio/
  roles + Message) for any user and a DM variant; this is the docked profile,
  not the full viewer.
- **Full profile viewer (M2)**: centered modal (720 px) opened from the
  docked card's "View Full Profile"; header reuses card fields; Board/
  Activity/Friends/Servers tabs render loading/empty states only (seam has
  no board/activity/mutual data yet); webhook users never open it; Esc/close
  dismisses. The anchored popover (§9) and profile actions beyond the
  docked card are follow-ups.
- **Channel dialog (M1)**: create/edit/duplicate/delete channel or category;
  Overview/Permissions/Integrations pages; permission editor with
  @everyone/role/member targets and tri-state Allow/Inherit/Deny; delete
  confirmation; integrations load/copy/delete/create-webhook and scoped admin
  handback; reset/discard flows; generation resets close. Commands are
  drained/logged, not executed. Remaining gaps: forum tag add/rename/remove
  uses id-0 for new tags; integrations are webhooks-only (no app editor or
  follows); no full egui parity.

- **Flatpak Vulkan/resize fix**: the Flatpak pins the confirmed Intel Vulkan
  ICD by default to work around the radv/amd probe stall; the tarball/native
  build is unchanged. See [Flatpak Vulkan/resize](flatpak-vulkan-resize.md)
  for the root cause, limitation, and per-user override/reset.
- **Renderer setting**: Settings > General > Graphics exposes Automatic
  (default), Hardware GPU, and CPU/Software, persisted and applied at next
  launch via Rune's `CpuFirst`. See [Renderer setting](renderer-setting.md)
  for semantics, persistence, and Flatpak interaction.

Prototype or absent (do not treat the egui checklist as ported):

- Contact editor, member moderation (timeout/kick/ban), server admin
  confirmations (rename/delete emoji, nickname, kick, prune) — absent. The
  channel menu is only copy-link/archive/mute/close in the egui app.
- Attachment viewer/fullscreen video/zoom-pan/players — absent; message
  attachments are labels/cards only (M6).
- Full profile popover (anchored card, guild-tag popout, image viewer) —
  absent; the centered viewer shell above covers tabs/loading/empty only,
  and profile actions beyond Message are still docked-card only.
- Join-server flow beyond the invite input + preview/invite request — no
  Choose/Audience/Customize, preview review states, or create-server flow.
- Verification captcha solving on non-Linux targets (Linux solver ported, J50), search filters (text query
  only), GIF picker beyond the panel stub, keybind recording, and the stubbed
  settings pages listed above.

## 9. Dialogs, pickers, and media viewers that overlay a screen

- [ ] **New message / group recipient picker**
  - [ ] Friend list (16 visible), search by name/handle, selected recipients, max group recipients, add to an existing group; full-group hint with add/remove disabled and ready false; pending with cancel disabled while submitted; submitted success auto-closes; submitted failure shows error and allows retry; no matching friends; selected cap with already-selected rows still toggleable; ready requires non-empty selection, not full group, not pending, and (demo or gateway connected); create opens a DM for one, creates a group DM for many, or adds a recipient to an existing group; if a single-DM target is already open, it closes without a command; generation/group/channel changes reset the dialog
- [ ] **Forward message** — destination search with up to 16 results and up to 5 selected, chosen targets pinned above results, no-match message, source preview (spoiler hidden, truncated at 240 chars, attachment/embedded-only or missing-message copy), optional note disabled after submit, send disabled when no targets or the message cannot be forwarded, add/remove disabled after submit or at the 5-target cap when not selected; per-target outcomes unknown/ambiguous/rejected/sending/sent; footer becomes Done/Cancel with targets/note locked; error when prepare-forward returns no commands; close after submit is Done, cancel before is Cancel
- [ ] **Poll creator** — defaults to two answers, 24-minute duration, non-multiselect; posting locks body/button/close/multiselect and shows "Posting"; poll error notice above footer; valid/invalid gated by poll validity and can-create-poll (Post disabled otherwise); question up to 300 chars; answer rows with optional emoji, remove when more than two, add up to max; emoji picker sub-state (picking index, choosing/clearing updates the answer); duration select and multiselect checkbox; close while not posting discards the draft and dismisses the emoji picker; success via polls.created closes; poll result cards are not creation dialogs
- [ ] **Thread create** — channel, optional parent/starter message, suggested/editable name, subtitle differs when started from a message vs the channel header; generation mismatch resets/closes; channel that cannot create threads (and not submitted) closes; pending channel action disables Create ("please wait"/busy); channel action error shows an error notice and keeps Create disabled while pending; invalid/empty name disables Create via valid_name; demo/disconnected disables Create; cancel/close clears the request; success finds the created thread, selects it, and closes; from a message action or the archive popup (which is replaced by the creator)
- [ ] **Contact editor** — friend note or server nickname; save/cancel, pending/error, empty/invalid
- [ ] **Member moderation** — Timeout/Kick/Ban, duration/history options, reason/confirm, pending/error/uncertain/retry; from member menu or server settings
- [ ] **Server admin confirmations** — rename/delete emoji, nickname, kick, prune; upload/prepare errors; confirm dialogs; pending/error
- [ ] **Channel dialog** — create/edit/duplicate/delete channel or category; pages Overview, Permissions, Integrations; draft/valid/pending/dirty; forum settings; permission editor; integrations; delete confirmation; feedback/warning dialog with action status/errors; capacity/limit errors; save/discard; pending; edit loaded-vs-not-loaded and draft/before/submit states, create/create-category fields, delete confirmation/reset on success; Integrations page loading/pending/saving/has-changes and hands admin state back on close; discard confirm when integrations have changes or a save is in flight; feedback dialog for failed channel actions; dismissed/cancel confirm; generation/permission resets and close behavior (Rune shell M1 implements this; the egui app still lacks it.)
- [ ] **Server invite dialog** — picker mode: channel select with no-eligible-channel warning, changing channel clears/regenerates; friend search states (no friends available, no friends to invite, no matches); per-friend statuses Sending/Sent/Failed Ambiguous/Failed other/None, with retry/send disabled for active/sent/ambiguous; link row create/creating/created/copied, copy/create actions, edit-link opens settings, action-status warning when no created invite, no-channel permission warning; settings mode: expiry 30 min through 30 days/never, max uses none/1/5/10/25/50/100, temporary membership toggle, pending disables actions and shows "generating", back closes settings to picker; open resets with generate=true; generation mismatch resets
- [ ] **Delete message confirm** — danger, disabled when deletion is not allowed, warning note when unavailable
- [ ] **Clear embeds confirm** — danger with info note; enabled only when allowed
- [ ] **Friend removal / leave group / leave channel-type confirmations** as implemented in their menus
- [ ] **Delete channel/category confirm** and **delete server confirm** (name typing, pending/error/success)
- [ ] **External link / chat-link confirmations** — confirm before opening external links; chat-link navigation; truncated-translation noting
- [ ] **Application modal (interactive components)** — component fields, file uploads, search, submit, busy, error; generated ID includes generation/modal id
- [ ] **Application confirmation** — server-admin action confirmation
- [ ] **Post action error / feedback** — error dialog; channel-action feedback warning with pending/current status
- [ ] **Attachment viewer (full-window media)** — image/video/audio where applicable; zoom/pan/reset, quality selector, close, attachments/next-prev as implemented; pending viewer (uploading, full-size unavailable/loading); texture viewer for extension images; layer above cards/profile but below later dialogs
- [ ] **Fullscreen video** — black full-window surface (separate from the attachment viewer)
- [ ] **Profile viewer/full profile** — centered full profile (32px margin, split at ≥700 wide) with tabs Board, Activity, Friends, Servers; webhook users never show the full profile; Board loading skeletons/unavailable/empty (games expand beyond 2 with show more/less), Activity list plus voice card (empty when neither), Friends/Servers mutuals empty message or rows, non-activity tabs skeleton while loading/no data; card session state includes message draft/pending/IME/autofocus/rejected-message retention, calls_blocked, viewer_open suppressing Escape/click-away, and badge/guild-tag overlays; guild tag popout, profile image viewer, and profile actions (message/call/note/nickname/remove/mention/etc.)
- [ ] **Profile popover** — anchored card (small), voice card, guild tag, image viewer; dismiss/closes before full profile
- [ ] **Docked DM profile** — right-hand profile panel for a 1:1 DM; not dismissed by outside clicks
- [ ] **Screen-share settings dialog** — source/quality/fps/cursor/system-audio picker, preview, busy/restarting, live apply/reconfigure, error/status, cancel; separate from the stage
- [ ] **Send throttled notice**, **steady-refresh prompt**, and other small confirmations — dismissible/answer-once states as implemented
- [ ] **Invite cards in messages** (not modals, one per invite code): loading skeleton, expired/invalid, demo preview, verification-required, pending joining, accepted, join error, member "go to server" or open channel/guild when known, voice-channel "join voice" plus voice card, and plain invite with server card (banner/icon/name/counts/age/description); click actions map to JoinVoice/OpenGuild/OpenChannel/Join
- [ ] **Server invite directory page** (full page, not a modal): create-invite button when a channel/permission exist; pause/resume/reload disabled while not writable/pending; narrow layout moves actions below the title; paused heading/copy and disabled actions; writable requires no pending/saving/needs-refresh/server action; first-load skeleton, post-first-load "loading/updating invites" spinner, error + reload, empty with create-link hint when a channel exists, no-snapshot load-invites button; rows show inviter/channel/code (click to copy with temporary "copied")/uses/expiry/roles/revoke when permitted, with a 1s repaint ticker for active rows; overlays are the create InviteDialog and a danger revoke confirm (optional error note, enabled unless pending/needs-refresh), and sync clears pending/stale revoke on completion/errors
- [ ] **Join server / create server dialog** — invite lookup loading skeleton, preview with title/counts/already-member vs review/choose-join copy, lookup error with Check Invite retry, join error for the current code, accepted success closing when the target matches, demo disabled, custom status notice; footer Check Invite before ready / Join Server when ready / Please wait while loading-pending / disabled for member-accepted-demo-busy; back from Join to Choose in picker mode; Choose (create own → Audience, join with invite → Join, demo notice when offline), Audience (community/friends/skip → Customize, back), Customize (icon upload pending/error/success, name 2–100 chars, submitted create result success/error/demo/status, create busy/disabled, back); success closes when the created guild exists; Page::Join is unreachable in the picker body match but is reached through show routing when selected from Choose

- [ ] **Context menus and their full-screen dialogs**
  - [ ] **Channel menu** (anchored, not full-screen by itself): Intent Read/Dialog(Kind)/Write(Action)/List(bool); Kind Edit/Duplicate/Create/CreateCategory/Delete; Page Overview/Permissions/Integrations; the full dialog carries channel/guild, kind, create kind, draft/before, loaded/submitted, page, integrations/integrations_opened, discard, permissions, forum; edit loaded-vs-not-loaded and submit states, create/create-category fields, delete confirmation and reset on success; Integrations page loading/pending/saving/has-changes and hands admin state back on close; discard confirm when integrations have changes or a save is in flight; feedback dialog for failed actions; dismissed/cancel confirm; generation/permission resets and close behavior
  - [ ] **Server menu** (anchored): Dialog variants Invite { guild, channel }, Leave(guild), Notifications(guild), Privacy(guild); leave confirmation with pending/reason/error/demo, disabled while pending or when a reason exists, showing "leaving"/cancel/close; invite overlay reuses the InviteDialog; notifications/privacy editors overlay; generation/menu reset clears dialog and editors
  - [ ] **Group menu** (anchored): full dialog Edit/Leave; Edit icon picker opens choosing with accept/reject icon request, stale/error/size-limit handling, remove icon, name editing, save requires changed/valid/not busy/not choosing; Leave is danger-subtitled with group name and pending/submitted/error/success states; generation/revision guards stale icon picks
  - [ ] **Post menu** (anchored): Intent Read/Write(Action)/Edit/Delete; editor dialog Edit vs Delete (delete is danger and explains permanent deletion, edit has title/name input), permission warning when no longer allowed, pending/error/succeeded states, cancel/close, submit disables/locks; failure feedback dialog shows channel-action error and dismiss clears/success clears; retag/in-flight reloads details when tag changes clear them
  - [ ] **Text menu** (anchored popup only, no full-screen modal): selection/correction menu and popup open/close state
  - [ ] **User menu** (anchored popup/context only, no full-screen modal in that file): popup/context variants and submenus for roles/moderation; closes on choice/outside click
  - [ ] **Confirmation dialog** behavior (shared): enabled/disabled with cancel remaining clickable, neutral/danger, optional note at any level, close/backdrop returns Cancelled, Enter confirms only after one shown frame and only when enabled, None while open is not a choice

- [ ] **Menus (transient overlays, not full screens)**
  - [ ] **Account menu** — banner/avatar opens the full profile; identity/status/custom-status rows; presence menu (Online/Idle/Do Not Disturb with a timed submenu/Invisible); custom-status dialog with Apply/Clear, a 128-character limit and validation state; "Edit Profile" opens Settings > Profile (global); account switcher add/switch/forget
  - [ ] **User menu** — contents: profile, full profile, mention, message, start call, add/accept/remove friend, block/ignore, mute, message request, context commands, shortcuts, remove-from-group, close DM, copy IDs; moderation menu (timeout/kick/ban); roles menu/checkboxes that stay open while toggling; confirmations are handled by their action paths
  - [ ] **Channel/server/group/post/text context menus** — action sets as implemented: channel create/edit/duplicate/delete/permissions/integrations/forum; server settings/invite/notifications/privacy/leave; group rename/leave/remove recipients; post edit/delete/reply/forward/poll/thread; text paste/formatting, with confirmations routed to their action paths
  - [ ] **Fixture/preview-only entry points** (`preview_*`, demo fixtures) are not normal user paths; they exercise the same slices listed here
  - [ ] **No separate settings screen**: `audio.rs` is an inline soundboard player, `notifications.rs` is the sidebar notification rail (opens Friends/home), `interface_tweaks.rs` and `rich_presence.rs` are not settings pages, and `fonts.rs` is embedded in Appearance

---

## 4. Conversations (central channel screen)

Common frame: channel header, call bar, optional search/members/profile panes, timeline + composer, then overlays.

- [ ] **Channel-kind model and routing** (ground truth for the slices below)
  - [ ] No `ChannelKind` enum: `model::Channel` carries `kind: u8`; predicates are `is_stage()` (13), `is_guild_voice()` (2 | 13), and `supports_text()` (0..=3 | 5 | 10..=13)
  - [ ] Kind groups: 0 guild text, 1 DM, 2 guild voice, 3 group DM, 4 category, 5 announcement, 10..=12 thread-like, 13 stage voice, 15 | 16 forum/media containers; 14 is "directory not implemented"
  - [ ] `navigable()` accepts text/voice/stage plus guild 15 | 16; categories, 14, and other kinds are not navigable; `select` rejects unsupported kinds ("This channel kind is unsupported") and inaccessible channels ("Channel permissions are unavailable or access was revoked")
  - [ ] Opening a non-text channel cancels history loading and immediately presents `Freshness::Fresh`; text channels load history or restore a cached/search window
  - [ ] Permission gates: `can_view`, `can_read_history`, `can_compose` (also fails on guild verification/timeout blocks, with a specific `ComposeBlock` reason), `can_attach`, and `channel_access` hidden/muted/limited; forum gates `can_load_posts`/`can_create_post`/`can_attach_post`; thread creation only for guild text/announcement with CREATE_PUBLIC_THREADS, not forum containers; archive gates `can_archive`; channel-list opt-in gates
- [ ] **Direct message (1:1)**
  - [ ] Opened from a Friends row/message action, a profile's Message action, the switcher (Direct), the new-message picker, a chat link, or a menu action
  - [ ] Header shows the recipient/name and message/call affordances
  - [ ] Docked profile card on wide windows (replaces member pane); no member rows pane
  - [ ] Timeline: loaded messages; empty/no messages; history loading; history error/retry; read-only/permission-disabled states
  - [ ] Messages: text/markdown, embeds, attachments (viewer), audio/video (player/fullscreen), stickers, polls, components/app modal, reactions, thread links, system rows, deleted/kept messages, translations/truncation, mentions
  - [ ] Composer: normal; replying (quote); editing (inline); draft preserved across switches; attachments staged; upload pending/failed/retry; send throttled notice
  - [ ] Call in progress: call stage replaces the header (shown while hovered) and/or call bar; voice stage; voice+chat split; fullscreen stage; screen-share viewing; video
  - [ ] Search open over the DM (replaces the docked profile; search pane/results/pins/attachment viewer/channel reference)
  - [ ] Profile popover/full profile from header/recipient; guild tag not applicable
  - [ ] Direct verification challenge before opening/messaging when required
- [ ] **Group DM (guildless, multiple recipients)**
  - [ ] Opened from the new-message picker (including adding recipients to an existing group), switcher (Group), chat link, or group menu
  - [ ] Header shows group name/icon or generated recipient names
  - [ ] Member pane possible when members are loaded (not the 1:1 docked-profile path)
  - [ ] Add-recipients picker in group mode: selected recipients, max group recipients, remove, pending/error, success closes; eligibility filtered
  - [ ] Group menu actions (leave/remove recipients/etc.) as implemented
  - [ ] Timeline/composer states same as 1:1
  - [ ] Group voice call stage (voice+chat/fullscreen) when in a call
  - [ ] Direct verification before opening/messaging when required
- [ ] **Opening a DM / group DM / handoff (details)**
  - [ ] 1:1: a Friends row/message action calls `open_friend_dm`, which selects an existing one-to-one DM or requests an OpenDm command; `select_opened_dm` only auto-selects a guildless kind-1 channel with exactly one recipient, not a webhook, and only when the original selection/request are unchanged; if the selection moved while the DM was opening, it returns no command and does not force the old DM
  - [ ] Group: creation accepts 2–9 unique friends, reuses an existing group with the same member set, otherwise sends CreateGroup and records group origin; `select_created_group` validates that the group is still selected, guildless kind-3, and the origin/request are unchanged; invalid size/eligibility sets "Choose between two and nine friends for a group message"; group mode in the new-message picker is rejected if the target is no longer selected or is not a group DM
  - [ ] New-message picker: supports both 1:1 and group-add modes; search matches display name/handle, caps at 16 results, and shows "no people found" when empty; group mode is full when slots are None/0, showing a full hint and disabling selection/create; create/confirm is disabled with no selection, full group, pending action, or non-demo offline; cancel is disabled while a group action is submitted; success closes, failure clears submission and shows the group action status error; in group mode selecting a new friend clears previous selection, one recipient adds that recipient, and 2+ creates a group; if the target conversation already exists or is already selected, single-DM creation closes the picker without a duplicate
  - [ ] Header group-add button appears only for guildless kind-3 channels; it is enabled only when slots remain, connected/demo, and no group action is pending; zero slots is disabled with a full-group hint
  - [ ] Profile-card handoff allows only one pending user at a time; a second request sets "Wait for the current direct message action to finish"; calls are unavailable in demo or when voice is unavailable, with the card staying and status explaining; DM action is unavailable when `can_open_user_dm` is false, the user is oversized, the send is empty/oversized, or navigating away is disallowed, with the message kept and status explaining; on success it hands the unsent profile-footer draft to the destination composer when that draft is empty and capacity allows, otherwise the card stays and status says to clear draft space; if selection moved to a newer profile, the newer profile remains open and the older draft is not moved; canceled/revoked handoff never sends or calls, clears pending, and closes the profile; sending from an existing DM preserves the active reply and rejects content over the max size before dispatching
  - [ ] Notification/rail "open messages" uses the last DM if still valid, otherwise Friends Home; if the current DM/channel disappears from navigation, the UI falls back to Home/Friends rather than leaving a dead selection

- [ ] **Guild text channel** (announcement-style channels, kind 5, follow the same text-content path; only archive classification differs)
  - [ ] Opened from the channel list (click or restored last channel), switcher (Text), chat link, notification, or message reference
  - [ ] Header: channel name, topic/status affordances, search, members, thread indicators as implemented
  - [ ] Timeline: loaded; empty/no messages; history loading; history error/retry; read-only/permission-denied
  - [ ] Message types: text/markdown, embeds, attachments (viewer), audio/video (player/fullscreen), stickers, polls (vote/results/create where applicable), components/app modal, reactions, thread cards, system rows (start thread, join/leave, rename, etc.), deleted/kept messages, mentions, translated/truncated content
  - [ ] Composer: normal; reply quote; edit inline; draft; staged attachments/uploads; send pending/failed/retry; throttled notice; slowmode/spoiler affordances as implemented
  - [ ] Search open over the channel (pane/results/pins popout/attachment viewer/channel reference)
  - [ ] Profile popover/full, pins popout, guild tag popout from messages/members
  - [ ] Thread (kind 10–12) opened from a thread card/thread list:
    - [ ] Thread timeline with parent/context, composer, thread controls
    - [ ] Thread starter preview/thread-not-found or error states
    - [ ] Threads/archive popup: active threads + older threads, kind filter (Public / Joined private / Private) for private text parents, search filter, pagination, retry, empty states, loading; clicking opens the thread
    - [ ] Create-thread dialog from a message or from the archive popup (archive is replaced by the creator); with starter message, suggested name, pending/error/success
  - [ ] Channel reference (chat link to an unloaded/unsupported channel): pending load → select when supported; otherwise clear/status; unsupported text/thread/media filtering as implemented
- [ ] **Text welcome / empty / intro / unread states** (guild text, announcement, thread, DM, group DM)
  - [ ] Channel welcome for an empty guild text/thread with complete history: full-height, channel-name heading, generic "beginning of the conversation" text, icon by kind (5 megaphone, 10..=12 thread, otherwise hash); suppressed unless history is available, Fresh, not pending, not history-targeted, older history exhausted, and no earlier/later cursors
  - [ ] Intro variants: 1:1 shows the other person; group DM shows group intro; server channel/thread with messages shows "Welcome to #name" or the thread title, with Forum vs Thread icon based on whether the parent is 15 | 16; empty DM/group uses the intro instead of the channel welcome
  - [ ] Empty + history loading: skeleton message rows and, when a missed/unread banner applies, the unread bar with "Jump to unread"/"Mark as read"; returns early and binds the scroll session
  - [ ] Empty non-loading freshness labels: loading, unavailable ("you cannot view this conversation"), stale ("history is not available yet, use reload"), fresh ("no messages yet, start the conversation below")
  - [ ] If history is not readable at all: a weak permission-information line before rows and no welcome
  - [ ] Unread banner: auto-read when opening at the live edge vs held read when the unread section starts above the loaded page; dismissed state; summary "N new messages since HH:MM" or "50+"; jump/mark-read actions; Escape dismissal; jump-to-present when scrolled away with unread/new below; older-page two placeholders; pending outgoing rows with estimated heights removed from selection when sent/dropped
  - [ ] Non-empty timeline: measured rows, pending outgoing, unread divider/banner, jump-to-present, older-page placeholders, typing overlay, thread starter, folds, hidden/blocked filters, search target, edit/delete overlays
- [ ] **Thread view and threads/archive**
  - [ ] Thread is navigable and supports text, so it loads history like a text channel; intro shows the thread title (not "Welcome to #…") with Thread or Forum icon by parent; the starter joins rows only after full history is loaded; empty thread gets the full-height welcome with a Thread icon; "Jump to first message" calls jump_to_start
  - [ ] Sidebar threads include only joined threads (thread member) plus the selected unjoined thread inserted first; ordering prefers joined then id; rows are indented under their parent and follow unread/mention/pinned/recent and muted/hidden rules; a muted parent keeps only unread/mentioned threads unless focused
  - [ ] Opening an archived thread from the forum/archive admits it, retires the previous transient archived thread, then selects it; permission rejection uses the normal channel rejection
  - [ ] Archive dialog: opens for a 0 | 5 | 15 | 16 parent via the header Threads control or a thread reference; active section is gateway-synced and filtered by search; active no-match hint; older paged with four skeleton cards while loading; older no-match vs no results; error plus Retry/Reload/Older disabled while loading/not allowed; `can_archive` false warning and disabled actions; text parent kind selector Public / Joined private / Private enabled per can_archive and requests a new page; footer create-thread disabled with "cannot start a thread in this channel" when not allowed/pending; opening active clears archive and selects, archived admits/selects, closing clears archive/filter
  - [ ] Create-thread dialog: subtitle differs for message-started vs channel-started; closes when cannot create and not submitted; submit waits for `channel_action_succeeded`; Create disabled while pending, without demo/gateway connectivity, or for an invalid name (non-empty, <=100 chars, <=400 bytes, no controls); error shown while submitted; success finds the created thread by parent + source message id or name, clears the request, and selects it; close/generation clears the request

- [ ] **Voice channel (non-stage)** — guild voice or a 1:1/group-DM voice call
  - [ ] No active call: Join Voice / Stage join / Answer call / Join call / Start voice call, disabled with a `call_unavailable` reason and hint
  - [ ] Active non-Stage call: participant tile grid or enlarged focus view plus call bar
  - [ ] Empty roster: "No one is here yet", or last-known participants with a reconnect note when not connected
  - [ ] Notices/failure: stage notices, call failure, camera status, server mute/deafen, speak-permission or push-to-talk notices
  - [ ] Full/focus variant: enlarged video fills the stage, participant chrome shades, call bar remains
  - [ ] Detailed regular voice: not connected shows a dark stage with notices/call-unavailable reason and an empty list of "no one's here yet" or "participant list unavailable while disconnected" plus Join; connected empty/last-known shows the empty/last-known message plus a reconnect hint, then the grid; connected grid orders own local screen, watched streams, other streams, then participants, with focus/strip and Escape restore; no-video tiles are framed, and in a DM with no video and not a group DM they are frameless; screen share shows a local live/paused preview, remote connecting/spinner/status tiles, and Watch Stream invite tiles for unwatched shares; failure shows error with a copy-reason action, can be dismissed, and generates reconnect detail from reason/attempt; demo/offline uses synthetic participants, mic/speakers off, leave disabled, camera/share limits, and "calls unavailable in offline preview" notices; fullscreen is local screen/watched stream only
- [ ] **Stage channel full page** — stage channel, not a plain voice channel
  - [ ] No active call: Join Stage button plus stage banner/speaker/audience layout
  - [ ] Connected/listening: top banner with LIVE pill, topic, "no active instance", moderator Start/End/Edit Topic, Move To Audience; speaker/request/audience sections; speaker/request rows; audience pills; "more" overflow
  - [ ] Listen-only audience: accept/decline invite, raise/lower hand, speak on stage, leave; camera/share/mic controls are listen-only
  - [ ] Failed call: failure notice/stage error, leave quietly or dismiss; audience controls for listen-only
  - [ ] No view permission: "profiles-in-voice-unavailable" plus call/audience controls if a call exists
  - [ ] Moderator actions: end with confirm, edit topic, dismiss request, invite to speak, move speaker to audience
  - [ ] Audience bar: accept/decline invite, raise/lower hand, speak on stage, deafen, more/overflow, leave
  - [ ] Detailed stage: no view permission shows a stage error plus "profiles-in-voice-unavailable" and audience/call controls; no active instance shows the channel name plus "no active instance" and moderators get Start while non-moderators see no start/end controls; active instance shows LIVE/megaphone/topic, moderators get End with confirm and Edit topic, and anyone in a live non-listening call gets Move to Audience; topic editing has Start/Edit mode, draft, validation (non-empty, <=120 chars, no controls), Save only when valid and actions enabled, Cancel, and stale editor state is cleared when the instance changes; a stage error banner appears above the banner; speaker/request/audience sections have empty states ("no speakers"/"no audience"), audience is capped at 64 with +N overflow, and moderators dismiss/invite requests; compact speaker tiles omit badges and show named speaker rows, and no-video speakers may show named rows alone; audience controls accept/decline stage invite, raise/lower hand, speak on stage, deafen, and leave, with the bar adapting Full → Compact icons → Overflow menu → Leave only by width and controls disabling while stage-pending/offline; the stage call bar shows audience controls when listen-only else normal call controls, or a Join button; normal call controls include mute/deafen/camera, device chevrons, screen share/more, hang-up (Stop watching while watching a share), narrow-width shedding, demo-disabled leave, and failed-phase dismissal; stage notices cover ring error, camera status, server deafened/muted, speaking unavailable, push-to-talk required, demo synthetic participants, and call-unavailable reasons (offline preview, voice unavailable, reconnect, waiting for previous call)
- [ ] **DM call bar / incoming banner** (DM call stage above the conversation)
  - [ ] Active DM call: resizable top panel, 74% height for video/group DM or 36% for voice-only; optional conversation header; participant tiles, notices/failure, call bar; DM tiles frameless when no video
  - [ ] Incoming banner: Answer/Decline for `state.voice.incoming`, otherwise Join call; unavailable reason plus incoming/in-progress/reconnect text
  - [ ] Existing DM call without an active call: Join call banner when a DM call exists for the channel
  - [ ] No active DM call: conversation-only view
- [ ] **Call details in the account card** (`voice_card_section`, not a page)
  - [ ] Connected/Waiting "Voice Connected" with elapsed, camera, suppressed/audience state; reconnecting title with attempt/reason; failed title/error; inactive/disconnected state
- [ ] **Call phases, switch, notices, and reconnect**
  - [ ] Phase labels: Connecting call, Connecting to voice server, Checking voice network, Opening audio devices, Ringing, Securing audio, Connected·waiting for others, Voice connected, Call failed; camera controls gated to Connected/Waiting; elapsed only for Waiting/Connected
  - [ ] Call-switch confirmation "Switch calls?" leaves the old call and starts the new one; cancel stays; 12-second timeout cancels; the previous call must disconnect
  - [ ] Unavailable/pending reasons: ring error, camera status, server mute/deafen, no speak permission, push-to-talk, unavailable voice/auth/gateway, pending switch, call full
  - [ ] Reconnect: `Call.reconnecting`, max 3 rejoin attempts, reconnect detail, failure notice; account card shows attempt/reason
- [ ] **Video / screen-share viewing states**
  - [ ] Tile ordering: own local screen, watched streams, other streaming participants, remaining participants; focused tile plus optional participant strip; grid when no focus; Escape/loss restores grid; focused view keeps the optional strip; fullscreen only for local screen/watched stream
  - [ ] No separate "video call" vs "voice-only" screen and no PiP/mini player; fullscreen is a modal and the DM call panel is resizable
  - [ ] Stream tile: decoded texture or "Connecting to the stream…" with spinner; stream audio controls and Stop watching; fullscreen overlay controls; unwatched live share shows a LIVE pill/name/Watch Stream tile disabled by join-channel or watch-limit reasons; own stream cannot be watched; watch-limit reached state
  - [ ] Participant tile: video on (local camera preview mirrored for self, remote texture for others, avatar hidden) or video off (avatar/plate, optional banner art, mute/deafen badges, speaking ring, inactive/ringing status, LIVE pill if streaming); streaming without a watched share still shows LIVE but is not a video tile unless watched
  - [ ] Screen-share picker/controller (`screen.rs`) is not a page: open/busy/restarting/sharing/started/preview/preview-paused/status/capture-status/supported and Start/Reconfigure/Stop; source/quality/capture controls and live settings; invoked from voice controls and feeds the local-screen tile/live strip
  - [ ] Own live screen-share strip above call details (only while actively sharing): title/quality, Stop streaming, live settings on Windows, stop/edit actions
  - [ ] Voice-latency hover popup (pending vs 24-sample graph, average/last ping) is not a screen; the inline audio card (Idle/Loading/Playing/Paused/Ended/Failed, play/pause/seek/volume/stop, voice remaining-time vs non-voice filename/elapsed/duration) is also not a screen

- [ ] **Forum/media channel** (kind 15 | 16; both share the forum UI)
  - [ ] **Forum list pane:** opening initializes sort/layout from defaults or interface tweaks and clears query/tags/draft when switching forums, then requests the first post page; first-page skeleton only when there are no active posts and no archived page; archive loading adds two placeholder rows while the active list shows; loaded posts render as list cards or gallery tiles with tags folded to three + N, unread pill, latest-author/excerpt, reply count, new count, age, and archived marker; a post with no loaded summary says "latest message unavailable"; gallery tile without starter preview is a dark block with a Forum icon, and list preview is omitted below 180 px width
  - [ ] **Forum empty/footer states:** empty active+archive distinguishes filtered vs unfiltered ("no posts match" + create-prompt hint when a query exists, "no loaded post carries selected tags" when only tags are selected, or "nothing is posted here yet; archived posts load on request" otherwise); footer shows loading, error + retry (retry gated by `can_load_posts`), or "load more" when more posts exist; archive footer shows no-view/load-archived or permission message, loading, error + retry, older-posts button when a next page exists, or "no older archived posts reported" on the last page
  - [ ] **Forum interactions/permissions:** clicking an active post selects the thread; clicking an archived row opens it through `open_archived_thread` and selection; "New post" is disabled with a hover explanation when `can_create_post` is false and the channel is a forum; archive load is disabled with a history-access message; loading/reload controls respect `can_load_posts`
  - [ ] **Tag/sort behavior:** selected tags are filtered to currently offered tags; matching is any-selected or all-selected per `match_all`; removed tags match nothing; Created puts pinned posts first then reverse id, Activity keeps service order; list/gallery layouts are switchable and persisted in the draft
  - [ ] **Forum composer / new post:** opens from "New post" or search Enter when allowed; title, body, tag picker, media tray, char counters, cancel/discard, and Post; submit is enabled only when `can_create_post`, title is non-empty, content is valid, the required-tag rule is satisfied, not already submitted, and not posting/attaching; posting shows "posting" and disables submit, with error beside the submit row; attachment is unavailable with an "attaching files is unavailable in this forum" hint when `can_attach_post` is false, with max 10 files / 1 GB advertised; media tray has add/first-file count/hover all-files/remove/clear/busy states; discarding clears draft and staged files; tag editor allows picked tags removable, add menu capped at 5, moderated tags require permission, full cap disables adding, and shows a required-tag notice when none selected
  - [ ] **Forum settings panel** (forum section of channel Overview, not a separate full screen): topic editor with 4096-char counter; require-tag switch; default reaction picker/removal; post/message slowmode; layout (list/gallery); sort (activity/created); tag matching (some/all); NSFW default/age-restricted; hide-after-inactivity (1 h/24 h/3 d/1 w); tag list with edit/delete, moderated tags showing a lock and "moderators only", create disabled at 20 with a max-20 hint; tag editor with draft/name limit/emoji picker/remove/moderated-only switch/live preview/Save or Add enabled only for valid names/Cancel; emoji chooser with available server emojis plus Unicode catalog, query filtering, server/Unicode grouping, no-match empty state, and picking closes the popup
  - [ ] **Thread creation from forum/message:** opens with channel and optional source message, prefilled/truncated name, and a message-started vs channel-started subtitle; closes when `can_create_thread` is false and not submitted; submit waits for `channel_action_succeeded`; Create disabled while an action is pending, without demo/gateway connectivity, or for an invalid name; error shown while submitted; success finds the thread by parent + source id or name, clears the request, and selects it; close/generation clears the request (thread creation is only for guild text/announcement with CREATE_PUBLIC_THREADS, not forum containers)
  - [ ] **Opening a post / thread view / archive:** opening a post shows the thread view with starter, replies, composer, and thread controls; an archived forum post opens through the archive popup (archived-open variant); the thread view and archive dialog details are in the "Thread view and threads/archive" bullet above; paste into forum title/body and the upload tray are shared with the message composer

- [ ] **No conversation / stale selection**
  - [ ] No channel and no guild → Friends page (not a placeholder)
  - [ ] Guild selected but no channel → "No conversation selected / Select a conversation"
  - [ ] Selected channel disappears or account/generation changes → fallback to Friends/placeholder as the frame's conditions dictate

- [ ] **Video media pane** (not a channel kind)
  - [ ] `VideoState` is Idle/Loading/Playing/Paused/Ended/Failed(&'static str); `VideoOrigin` is Attachment or Embed
  - [ ] Idle: cached poster if present, otherwise queue one poster decode; for embeds the size is learned from the first range response; no poster means a black stage with a play control
  - [ ] Spoiler video: blurred poster or black stage with a reveal overlay; no playback controls and no decode until revealed; blur-up failure is remembered without retry until eviction
  - [ ] Loading: spinner center, cancel/stop action, controls visible, filename pill, download/open controls still available
  - [ ] Playing: picture, auto-hiding controls, seek bar and timestamp, mute/volume, fullscreen; controls reappear on hover/focus
  - [ ] Paused: controls shown, play/resume, seek enabled; Ended: replay icon and controls, timestamp at/near end
  - [ ] Failed: error text plus retry/reload, controls shown, seeking disabled; desktop sets Failed from player errors
  - [ ] Fullscreen: modal fills the viewport with a black stage, exit-fullscreen control, Esc/close, and a media context menu for attachments; opening an original link defers fullscreen exit so the link confirmation stays visible
  - [ ] Download/open controls: download disabled while a download is busy or in demo with specific hover text; "Open original…" appears when the attachment has an external media URL
  - [ ] Frame acceptance rejects zero/oversized dimensions, too many pixels, or mismatched RGBA length; posters are byte/count bounded with oldest-first eviction and retry suppression
- [ ] **Channel browser**
  - [ ] Dialog opens for a guild and clears on close; resets when generation changes, the active channel is no longer that guild, or the guild disappears
  - [ ] "Show all channels" is initialized from opt-in state (true unless opt-in is explicitly true); toggling sends `Change::ShowAll`
  - [ ] Rows/categories are enabled only when `can_change_channel_list`; otherwise checkboxes are inert
  - [ ] Status line precedence: explicit `channel_list_status`; otherwise "saving" while a list change is pending, else "unavailable" when not enabled
  - [ ] Search filters channels/categories by lowercased name; categories appear when they match or have matching children; uncategorized channels come first, then categories by position/id, with voice/stage ranked first
  - [ ] Checkbox state is the explicit followed/opted-in state including inherited category opt-in; clicking toggles and queues a list change
  - [ ] No explicit empty/no-results message: if the query removes every group, the scroll area is simply blank
- [ ] **Client-core channel handling summary**
  - [ ] `select`/navigation remembers the previous channel, swaps parked replies, clears member search/reactions/polls/interactions, resets the thread starter, and chooses history behavior; text requests history, restores a reading/search window, uses a trusted cached window, or requests a fresh page; non-text skips history and presents fresh; leaving/arriving Home clears selection/history/search/target and records Home
  - [ ] Channel-list membership uses opt-in flags, category inheritance, focused-channel exceptions, and active-call exceptions
  - [ ] Forum posts load on demand with bounded pages/pins/previews/summaries; the first empty page is not refetched every frame
  - [ ] Thread membership/sidebar listing distinguishes joined vs unjoined, pinned/recent/unread/mentioned, muted, and archived/transient threads
  - [ ] Archive pages are bounded (25 threads/page, 64 KiB), validated by parent/guild/kind/cursor, and admitted threads replace the transient archived thread
  - [ ] Kind 14/categories are not navigable; categories group/permissions only; unknown/extra kinds fall back to generic icon/hash rendering and are rejected by `select` rather than guessing a screen

## 3. Friends home (central page)

- [ ] **Online tab** (default)
  - [ ] Friends whose presence is online/idle/dnd, sorted by name; section label "Online — N"
  - [ ] Presence warning banner when presence data failed and gateway is connected (dismissable, once per generation)
  - [ ] Friends search field; query matches display name, username, or handle; query clears when switching tabs
  - [ ] Empty: relationships/friends unknown ("unavailable"); no online friends; no search results — each with its own title/detail pair and add-friend help
  - [ ] Rows: avatar, presence badge, custom status/activities (Spotify/game icons), voice badge, subtitle, message action, more menu
  - [ ] List details: heading Online — N / All — N / Blocked/Ignored — N; sorted by display name then id; no pagination; no dedicated loading indicator (silent rebuild on generation/relationships/online/presence epoch/tab/query); handle shown only while hovered; `can_message` true when a DM exists or no pending action and (demo or connected+auth), false for restricted; row click/message button open the DM only when can_message, otherwise no pointing-hand/action; the more menu remains available; the presence warning appears only for Online/All when `startup_warnings.presence` and was not dismissed for the current generation, and resets when the warning disappears
  - [ ] Restricted users are listed separately from Online/All (which render from the friends list)
- [ ] **All tab**
  - [ ] All friends regardless of presence, same rows/actions; section "All — N"
  - [ ] Empty: no friends yet ("none yet"); no search results
  - [ ] Same presence warning (Online or All)
- [ ] **Pending tab** (friend requests page, not the list)
  - [ ] Incoming/Outgoing segmented control with counts
  - [ ] Requests search field; rows sorted by name; incoming rows have Accept + Decline, outgoing rows have Cancel
  - [ ] Empty: requests unavailable (unknown), no request search, no outgoing, no incoming — with titles/details
  - [ ] Pending action disables row actions; demo/reconnect hints
  - [ ] Row click opens the profile; user menu available
  - [ ] Pending details: incoming/outgoing segmented control with counts; search matches request user name and display name; rows filtered by direction/query then sorted by name/id; empty decision requests-unavailable → no-request-search → no-outgoing → no-incoming, with "new requests" vs "try a different" detail; incoming rows have Accept + cancel/decline, outgoing only Cancel; row actions are disabled while a user action is pending or the session is offline/demo-ineligible; row click opens the profile, not a DM; the pending page does not open DMs because requests have no conversation
- [ ] **Restricted / Blocked & Ignored tab**
  - [ ] List of restricted users with subtitle "Blocked" or "Ignored"; no message action
  - [ ] Empty: blocked data unavailable (not known), no blocked/ignored users, no search results
  - [ ] Warning icon and blocked-specific help/empty copy
- [ ] **Add Friend tab** (separate page)
  - [ ] Username field + Send Request; button label "Sending…" while a user action is pending; disabled when empty, not connected, or not authenticated (enabled in demo)
  - [ ] Enter submits; layout drops the button below the field when narrow
  - [ ] Demo offline hint; not-connected "Reconnect" hint; unsupported-notes hint
  - [ ] "Other places" section with a link to Discord's server discovery
  - [ ] No suggestion/autocomplete list in this page (manual username)
  - [ ] Add details: username field limited to 33 chars; send disabled while a user action is pending, the field is blank, or not demo and not (connected+authenticated); the label changes to "Sending" while pending; Enter submits when the field loses focus and Enter is pressed; layout puts the button beside the field when it fits, otherwise below; demo shows a simulated-actions hint, non-demo offline shows a reconnect hint, and both then show the unsupported-notes hint; Other places/discover description/Explore servers hyperlink; there is no list empty/loading state, only field-disabled/pending/demo/offline/unsupported states
- [ ] **Shared row/menu behavior**
  - [ ] Clicking a friend row or its message action opens that friend's DM when messaging is allowed (DM exists, or no pending action and (demo or connected+authenticated)); restricted rows have no message action
  - [ ] More menu (user menu) actions as implemented: message, call, note, nickname, remove friend, mention, shortcut, moderation where permitted, etc.
  - [ ] Request rows open the profile instead of a DM; friend rows open a DM
  - [ ] Voice badge, activity/Spotify icon, custom status, presence-unavailable subtitle variants

## 8. Server settings modal

Opened from server menu/settings; requires the guild to be known and at least one relevant permission; otherwise it closes/resets. Permission-gated pages are hidden or the shell falls back to the most allowed page (Profile → Roles → Emoji → Stickers → Members → Integrations → AuditLog). It is a modal shell with navigation, a save bar when dirty/saving, compact navigation when narrow, and background disabled.

- [ ] **Pages (10):** Profile, Engagement, Safety, Emoji, Stickers, Members, Roles, Invites, Integrations, Audit Log
- [ ] **Profile** — server profile/name/icon/banner, banner swatches, emoji picker, traits/description/server ID, preview card, loading skeleton, save/reset/validation/offline/refresh warnings; pending/error
- [ ] **Engagement** — four system-message toggles, system-message channel picker, activity-feed default, default notification levels, inactive-channel and AFK-timeout pickers; pending/loading/saving/error states
- [ ] **Safety** — five verification levels, three content filters, and community-mode notice/restrictions; pending/loading/saving/error states
- [ ] **Emoji** — emoji list, upload/prepare (drag/drop, queue up to 10, preparing images, review-uploads row with remove, uploading/saving, table, error/reload), rename/delete confirmations, pending uploads, errors, empty state; prune-style dialogs and server-admin confirmations (Rename/Delete/Nickname/Kick/Prune)
- [ ] **Members** — member directory: Recent Members heading, search by username/ID, sort newest/oldest member/account, "joined in last 7 days" filter, card layout below 820 px vs table above, role chips and extra count, join method/invite code, signals, more menu, empty state, "showing x of y", first/next page, pending skeleton; member menu (profile, DM, change nickname, block/unblock, role checkboxes, kick, copy user ID) with per-action permissions; moderation (timeout/kick/ban) with confirmations and a prune preview over history windows (none/1 hour/1 day/7 days in the code); pending/error/empty; member/emoji user menus
- [ ] **Roles** — list mode: default @everyone permissions card (opens the guild default role editor, starting on Permissions), search, create role, role catalog, pending skeleton, selected-role context; editor mode: compact back/role selector on narrow widths, delete-role action, tabs Display/Permissions/Members, default/guild role skips Display and Members, read-only managed/above-highest-role notice; Display (name, Solid/Gradient/Holographic style, color picker/palette, optional gradient secondary, icon upload/emoji/remove, hoist, mentionable, live preview across backgrounds); Permissions (search, general/membership/text/voice/advanced groups, switches with grant limits, Administrator detail); Manage Members (search, add/back-to-role-members, role-filtered list, add/remove role, pagination, pending/error); save bar (save/reset, submitted saving, reset restores baseline and clears icon patch, dispatch Edit); confirmations discard unsaved changes when switching roles and delete-role with permission/loading/error state
- [ ] **Invites** — invite directory page: paused vs active label, Create invite link when a channel is available, Pause/Resume invites, Reload, loading skeleton, empty state, table columns Inviter/Code/Uses/Expires/Roles/revoke, copy feedback, revoke overlay, pending/error/load button; overlays are the create InviteDialog and a revoke confirmation; creation via the invite dialog
- [ ] **Integrations** — Overview (help link, webhook count card, followed-channel count card, integrations/apps list when guild scope, empty state, first-50 notice, pending skeleton), Webhooks/Follows (create webhook, channel banner, row list, copy URL, edit webhook, delete/unfollow, empty state, webhook identity/channel/service chips), App detail (name/avatar, description, service, enabled/disabled, added-by, linked webhook count, remove integration), Editor (create/edit webhook, name validation, channel picker filtered by writable guild/channel, save/reset/cancel, pending/saving, permission reset to Overview on channel loss); deletion overlay confirms remove integration/delete webhook with error note and pending/saving, integration deletion also removes bot/webhooks, followed-channel deletion stops posts; copy feedback, `has_changes`, `scrolls_itself`, `overlay_open`; pending/loading/error/reload; errors/empty
- [ ] **Audit Log** — read-only page: reload, filter by user and by action (filters disabled while pending/saving), error notice, loading skeleton, first-load sketch, entries, empty state, load more when `has_more`, local entry/memory-limit warning; virtualized entries with expanded detail height and pinned paging, pending entries, details rendering changes/options/reason with formatting, action-ID labels, expanded entry selected by ID, filter change resets expanded, preview expansion picks action 40 with changes; no dialogs
- [ ] **Delete server** — danger dialog requiring the server name, pending/error/success, permission-gated (`can_delete_server`)
- [ ] **Unsaved changes / save behavior** — save bar; dirty/saving states; role save bar; admin saving blocks; navigate-away guard when leaving settings; closing behavior as implemented
- [ ] **Nested dialogs** — server admin confirmations (emoji rename/delete, nickname, kick, prune), invite creation, integrations deletion, member moderation; each with pending/error/uncertain/retry states
  - [ ] **Server privacy dialog** (opened from the server menu, separate from server settings) — per-server allow DMs / filter requests / share activity / joining activity; filter requests disabled when DMs are off; loading/saving spinner and text, error with retry, Done/close, offline-preview note; refresh on open; one change sent at a time
- [ ] **Server notification settings dialog** (opened from the server menu) — notification level (account default/all/mentions/nothing), mute/everyone/roles switches, save/close; pending/offline/unknown/error/demo states; only touched controls are saved and edits reset after completion; current vs draft
- [ ] **Invite-people dialog** (separate) — create/copy invite, pending/success/error, permission-gated
- [ ] **Member moderation modal** — Timeout/Kick/Ban; timeout options 60s/5m/10m/1h/1d/1w/remove timeout; ban history none/1h/1d/1w; kick has no duration; ready/unready due to pending, needs refresh, settings saving, auth/gateway, or permissions/action allowed; submitted request, error display, uncertain result requires a new confirmation, refusal can retry, success closes; `settings_open` leaves the shared admin state

## 7. User settings modal

Opened from the settings button/shortcut, account menu, sign-in header, or update entry; it is a modal (backdrop, max ~1100×820) with a left nav when wide (≥620) and a compact layout when narrow; background is disabled while it is open.

- [ ] **Pages (16):** Account, Profile, General, Network, Appearance, Chat, Messaging Permissions, Notifications, Activity (Registered Games), Voice, Keybinds, Language & Time, Storage, Updates, Extensions, Themes
  - [ ] Signed-out build offers only Appearance, Language & Time, General, Network, Updates; other pages are hidden
  - [ ] Page search/filter with a "no settings found / suggestion" empty state
  - [ ] Demo/offline preview hint where applicable
- [ ] **Account** — account banner/avatar, display-name/email rows, an Edit Profile entry that jumps to the Profile page (global scope), session logout/exit-preview, and demo-fixture vs signed-in account states
- [ ] **Profile** — profile editor with Global/Server scope (server selector; switching servers can prompt to discard): avatar change/remove/undo, display name/nickname, pronouns, About Me, profile colour, Nitro hint where applicable; avatar picker (emoji picker "choose" target); upload/remove/preview; live preview side-by-side at >=620 wide and stacked below; loading skeletons; error/reload; save bar with saving/saved/unsaved/cancel/save-disabled; invalid-field notice; reconnect hint; native avatar picker pending; unsaved changes
- [ ] **General** — signed-in vs signed-out content: startup switches, window/title-bar/tray switches, GPU preference, graphics API, steady-refresh rate, and a "run setup again" action that closes Settings and opens the setup preview
- [ ] **Network** — bypass mode Direct/System/Auto/DPI Split/Cloudflare Warp/Custom Proxy; Auto probe checking/recheck/status; DPI split/chunk/DOH/URL controls; Warp and custom-proxy URL plus proxy credentials form (username/password, save, busy/saved, plain-HTTP warning); apply/revert, error, isolation note; errors/drafts as implemented
- [ ] **Appearance** — dark/light/system theme cards, built-in/community colour presets, custom font family picker (loading, no-match vs none-installed, reset), text sizes, primary-colour reset, conditional transparency/blur, cosmetics master plus per-cosmetic switches, and layout settings
- [ ] **Chat** — reading/media settings, composer switches, hidden-channel/preload switches, emoji suggestions, text-replace rules, username display, and the device indicator
- [ ] **Messaging Permissions** — tabs Spam, Direct Messages, Friend Requests, Connected Games; narrow tab selector; loading skeleton; saving spinner; error + retry; per-guild selector (all servers / some servers differ / this server); server privacy modal; changes apply to all or this server only
- [ ] **Notifications** — tabs Overview, Sounds, Badges; Overview desktop-notification switch, auto-idle switch plus idle-timeout preset, status hints; Sounds volume, disable-all sounds, and per-sound rows with preview/status; Badges unread switch (platform-gated); a Voice row opens the Voice page; save/preview/error states as implemented
- [ ] **Activity (Registered Games)** — current-game card (running/own/none), sharing toggle, enable-on-Discord/check-again, Add-It process picker (loading/query/candidates/max 200/add/cancel), Added Games sorted by last-played with hidden/playing states, inline rename (click/Enter/focus loss/Escape), remove/restore, pending edit relocation, max-games and demo states
- [ ] **Voice** — input/output devices and gains, microphone preview (start/stop, live level bars, status), noise suppression/processing, push-to-talk, camera settings (device, 15/30 fps, refresh, preview/test, unavailable-platform notice), voice keybinds, and privacy-code collapse while in a call; the keybind recorder is active on this page (blocks shortcuts); in-call state flag as implemented. (`audio.rs` is an inline soundboard player, not a settings screen.)
- [ ] **Keybinds** — sections Navigation/Chat/Messages/Text Formatting/Development/Voice plus custom bindings; record capture state (recording, finish/cancel/skip), PTT release delay, global-keybind toggle/status, conflict notices (brief blink/fade and "Already bound to …"), reset-default, add/remove/custom-action-select, max custom bindings; capture blocks shortcuts and is discarded if the page closes unseen
- [ ] **Language & Time** — display language, clock style
- [ ] **Storage** — clear-cache action, image cache media/artwork/retention, privacy note, pending cleanup/progress/error, drafts where applicable; demo disables destructive actions
- [ ] **Updates** — update available/ready/nightlies/auto-update, download/install/restart with progress, save-failure warning, release channel, flatpak/package-manager hints, and the update log
- [ ] **Extensions** — extension list/enable-disable, details dialog, settings dialog, theme preview, errors/cleanup; extension-provided "AppView" pages map onto these settings pages (General, Account, Profile, Appearance, Messaging Permissions, Notifications, Activity, Extensions, Themes, Voice, Keybinds, Storage, Updates)
- [ ] **Themes** — theme list; theme editor with tabs Basics, Background, Colors, Advanced; toolbar with back (discard confirm if dirty), preview-in-app, save-and-apply, validation/tab-jump/reveal-advanced-colours/gradient, appearance switch, tab segmented control, and busy spinner; per-tab forms with cover/image cards, background fit/opacity/section map, colour overrides, advanced disclosures, validation notices, and dirty/unsaved state; discard-confirmation; theme preview navigation; extension theme editing
- [ ] **Settings over sign-in** — only signed-out pages; still a modal; returns to sign-in on close
- [ ] **Dirty/saving behavior** — save bars where the page has unsaved changes or a save in flight; closing/navigating away guards as implemented (settings shell vs server settings shell differ)

## 2. Main shell and top-level layout slices

- [ ] **Phase dispatch inside the shell**
  - [ ] Normal main shell: title bar, sidebar, channel header, right panes, central panel, composer/notices, overlays
  - [ ] Demo/offline badge: in demo mode without an update, the title bar shows an offline-preview badge ("synthetic data, no network or local storage")
  - [ ] Overlay draw order: verification → onboarding → first-run setup if pending, otherwise the steady-refresh prompt; toasts offset by whether the custom title bar is shown
- [ ] **Title bar / window chrome**
  - [ ] Custom drawn title bar (Linux only, `custom_title_bar`): 36 px panel with back/forward, update/build/offline badges, window controls, centered guild or "Direct Messages", sign-in-again button when unauthenticated, truncation on narrow widths
  - [ ] Native OS title bar: no custom panel; OS decorations/controls own the chrome
  - [ ] Visibility logic: `uses_native_title_bar()` = hide_title_bar || native_title_bar_required; `shows_title_bar()` = custom on Linux and !native elsewhere; custom is Linux-only plus `custom_title_bar`
  - [ ] Platform decorations: Linux undecorated when hide_window_decorations || custom_title_bar; Windows follow native; macOS native and clears hide/status on failure
  - [ ] Traffic lights/controls: macOS 72 px inset, Windows 138 px caption controls; custom/non-native positioning; title 36 px, login header 56, sign-in header 44 Windows/60 elsewhere, sign-in footer 48
  - [ ] Narrow title: centered rect when both sides leave ≥80 px each, otherwise fills between and truncates; badges omitted when no room
- [ ] **Standard signed-in shell**
  - [ ] Left server rail + channel list + account card; central conversation; right member pane when width >= 720, the member pane is enabled by preference, and it is not a voice/search/DM-profile situation
  - [ ] Narrow width (< 720): member list becomes a dialog (360 wide, content height clamped 120–620) with a close state
  - [ ] Account card at the bottom of the navigation column
  - [ ] Navigation column resizable, default `RAIL_WIDTH + sidebar_width` clamped to `RAIL_WIDTH + 190 ..= RAIL_WIDTH + max`; contains rail, channel list, account footer, and notification rail; the server banner may occupy the top rows
- [ ] **Friends-home shell** (no guild and no selected conversation)
  - [ ] Sidebar header row shows **Find conversation** + **Friends** square (Friends selected) instead of a guild header
  - [ ] Central Friends page (§3)
  - [ ] Account card and rail still rendered per layout/visibility settings
  - [ ] Opening Friends from the sidebar square clears guild and closes search
- [ ] **Guild selected, no channel selected**
  - [ ] Guild header with banner (loaded / loading / fallback) and channel list
  - [ ] Central placeholder: "No conversation selected" / "Select a conversation"
  - [ ] Call bar and download status still drawn
  - [ ] No member pane (it requires a selected conversation)
- [ ] **Server rail hidden**
  - [ ] Rail hidden: channel list starts at the window edge, account card spans the column, and Previous/Next Server still follow folder order; an open folder editor keeps the rail visible until it closes
  - [ ] Channel list takes the rail width; account card spans it
- [ ] **Friends/home scope and navigation**
  - [ ] Friends pane is shown only when `state.selected` is None and `self.guild` is None; otherwise the selected channel or guild surface wins. Home means guild None + selected None, and the DM sidebar remains visible in the same layout
  - [ ] Opening a 1:1 DM sets `state.selected` to the DM and replaces the Friends pane; opening a group DM sets it to the guildless kind-3 channel, which `select_opened_dm` does not treat as a 1:1 DM
  - [ ] `open_messages` returns the last viewed DM if it is guildless kind 1 | 3 and viewable, otherwise opens Home; `last_viewed_dm` is set only for guildless DM/group-DM channels, not guild channels
  - [ ] Home rail tile sets `self.guild = None` then opens the last DM or Friends; notification/rail DM click sets `self.guild = None` and selects that channel; clicking a DM row in the Home sidebar selects it (no guild scope there)
  - [ ] Back/forward use the `Trail` of `Place::Home` / `Place::Channel(Id)`; navigating to Home clears selection, history navigation, search target, restore scroll, parked reply, application commands, and records Home. Edge: `navigate` to Home sets selected None but does not also set `self.guild = None`; the Friends-pane condition separately requires guild None
  - [ ] If the selected channel becomes unavailable/unsupported/unauthorized, `arrived_home` clears selection and records Home, leading to the Friends pane, and drops the current channel from the trail when it was current
  - [ ] Rejected back/forward navigation steps are dropped and the last status is kept
- [ ] **DM list sidebar (Home scope)**
  - [ ] Built with `Scope::Home`: one Pinned roster shelf plus a DirectMessages remainder heading
  - [ ] Row order: message-request shelf (if any), pinned shelf (if any), DirectMessages heading, then unpinned guildless channels/threads in activity order
  - [ ] Message requests are guildless channels with `state.message_request`; the shelf is collapsible and shows a count, is omitted when there are none, and its count can be hidden by the HiddenRequestCounts tweak
  - [ ] Pinned shelf is Home-only, omitted when empty, and lifts pinned channels out of the normal tree; guild scopes use a Favorites shelf instead and have no Requests or DirectMessages headings
  - [ ] DirectMessages heading is always present on Home, even with no unpinned DMs, because it carries the New Message action
  - [ ] Unpinned DMs are sorted by channel activity descending, then id; Home excludes spam-flagged DMs and message requests from the ordinary remainder/roster (requests move to the Requests shelf, spam DMs are omitted)
  - [ ] Empty DM remainder adds a "no conversations" line under the DirectMessages heading even when pinned/requests shelves exist above; if there are no rows at all, the same line appears
  - [ ] No dedicated loading indicator; the sidebar cache rebuilds and swaps rows synchronously
- [ ] **Guild channel list sidebar (Guild scope)**
  - [ ] Built with `Scope::Guild`: one Favorites shelf, then category/top-level channels; no Requests shelf and no DirectMessages heading; Favorites is omitted when empty and lifts favorite channels out of the tree
  - [ ] Categories are kind-4 channels sorted by position/id; threads appear only under their parent and are counted in parent/category counts; a category with no listed children is dropped unless hidden-channel opt-in is on and the category itself is listed
  - [ ] Category header click toggles collapse/expand, drag reorders categories, and the context menu offers channel actions; collapsing reveals only unread visible text/voice/forum/directory channels (0/5/15/16) that are viewable, not muted for the guild rail, and have row activity, with threads not separately revealed; expanding reveals all children plus their threads subject to permissions/hidden/mute rules; scope/screen identity does not change
  - [ ] Threads are nested under their parent with a spine, inherit parent visibility/mute rules, and leave with the parent when muted/hidden; forum containers (15/16) open their post list and are browsable rows with new-post counts shown separately
  - [ ] Unsupported/non-text non-forum channels get an external Discord URL and an unavailable suffix when visible; hidden-channel opt-in controls whether hidden channels show at all while `can_view` still gates them; muted-channel hiding removes muted rows and empty headings except the selected/focus channel and its thread parent
  - [ ] Voice and stage channels form a separate lane below normal channels, with participants listed under their voice/stage channel; stage rows show only stage speakers, the local user, or people with a request-to-speak status
  - [ ] Voice row click opens chat rather than joining; double-click joins; unavailable call reasons produce a toast; drag supports voice moderation/move; a server banner occupies whole rows at the head and scrolls with channels, and unavailable/erroneous banner art drops its row reservation
  - [ ] "Browse Channels" appears as a leading search row only when the guild's channel-list opt-in is enabled; clicking opens the channel browser; an empty guild sidebar draws "no conversations" at the top, including when muted/hidden filtering removes all rows; no dedicated loading indicator, and the cache rebuilds/synchronous
- [ ] **Channel header** (48 px)
  - [ ] Channel/group/DM icon, name, members/search toggles, voice show/hide-chat toggle, group add, and channel actions; spans or sits outside the search/profile pane as appropriate
- [ ] **Plugin interface replaces the main panes**
  - [ ] Plugin tree layout in place of navigation/conversation/member panes
  - [ ] Plugin interface with host **Friends** page in place of both side panes
  - [ ] Plugin interface with host **Messages** page (DM list: message requests, pinned DMs, then DMs)
  - [ ] Plugin chat visit (conversation beside/inside the plugin interface)
  - [ ] Plugin-owned window/result takes the whole window; plugin settings dialog sits over Settings; no sidebar is drawn, the window uses the plugin's requested size, and the frame returns after overlays/archive handling
  - [ ] Code closes search/forum/channel menu and clears related state when the plugin interface is active
- [ ] **Fullscreen voice** (whole client is the stage)
  - [ ] Focus = local screen, a stream (screen share), or a participant (participant path is unreachable by construction in the fullscreen helper)
  - [ ] Transparent backdrop, stage fill, close button, Escape/overlay-close exit, channel lookup failure exits, stop-watching applied immediately
  - [ ] Takes precedence over settings, video, and overlays (checked before them)
- [ ] **Fullscreen video** (whole client is black video surface)
  - [ ] Video shown fullscreen, timeline paused/owned; returns before overlays/settings
- [ ] **Search pane open in the shell**
  - [ ] Right pane replaces the member pane; width is min(search pane width, 45% of available) wide, or 60% (min 240) narrow; resizable false; it moves the header outside the central panel
  - [ ] Central conversation remains; member pane is not drawn
  - [ ] The search pane is not shown when the selected channel is voice
- [ ] **Docked DM profile** (1:1 DM, wide)
  - [ ] Right profile card replaces the member pane; header stays; members request closed; narrow DMs use the narrow members dialog when members are shown
- [ ] **Member pane/dialog**
  - [ ] Wide member rows pane (240) with member list/search; member requests are issued when the list is absent/stale and closed when no selection/members remain
  - [ ] Narrow members dialog (360, content height clamped 120–620) with close state that clears the narrow-open flag
  - [ ] Member-list preference: wide windows use the guild/DM preference (`show_members` or `show_members_dms`), narrow windows use the per-window narrow-open flag; voice/search/no-selection suppress the pane
- [ ] **Voice stage + chat split**
  - [ ] Stage only when `voice_chat_open` is false: full voice view, returns, no composer
  - [ ] Chat open and width >= 720: left voice-stage panel width = available − chat width; chat width 40% clamped to 320–440; conversation/composer drawn beside it
  - [ ] Chat open below 720: stage panel skipped and conversation/composer takes the body; the header still toggles chat
  - [ ] DM call stage/bar above the conversation; the header may move onto the stage while hovered; guild voice uses the stage separately
  - [ ] Chat takes the body on narrow windows; "Hide chat" returns to the full stage
- [ ] **Forum pane**
  - [ ] Central forum list/post composer; no member pane; search overlay still possible; forum view state (sort/layout/tags) is internal to the pane
- [ ] **Window size classes / responsive thresholds**
  - [ ] Sign-in wide threshold ≥780 available width when the native form is credentials-without-captcha, otherwise stacked
  - [ ] First-run setup 600×640 nominal clamped to available−32, minimums 320×360; content measure 448, footer 72, pill 36
  - [ ] Verification dialog 520 and captcha box `(content−260).clamp(160,480)`; onboarding 540 with body scroll max 190
  - [ ] Member pane/dialog widths 240/360; search pane min(PANE_WIDTH,45%) or max(240,60%)
  - [ ] Voice chat 720 threshold; chat width 320–440; navigation column range `RAIL_WIDTH + 190 ..= RAIL_WIDTH + sidebar_max`
  - [ ] Native form widths: 400 form column, 220 QR tile, 64 gap; wide row uses all three plus divider
- [ ] **RTL / bidi**
  - [ ] Custom bounded bidi layout only for text with strong RTL characters; otherwise native shaping; handles logical line breaks, visual placement, cursor affinity, and bounded cache limits
  - [ ] RTL layout cache scoped/cleared each frame with generation/owner/selected channel; changes clear cache/selection
  - [ ] Composer caret/arrows follow RTL paragraphs: Left/Right swapped when the caret is in an active RTL paragraph; source/copy remain logical
  - [ ] No separate RTL on/off screen state; RTL is per-text/paragraph and per-layout-cache scope
- [ ] **Layout modifiers** (not screens, but they change which slices exist)
  - [ ] 720 px member-pane breakpoint, 420 px switcher narrow layout, 620 px settings wide-layout breakpoint, fullscreen/media precedence
  - [ ] RTL layout scope when the interface is right-to-left

## 5. Opening a guild / server (and joining or creating one)

Note: in code, guild == server. The slices below cover selecting a guild, opening its
channel list, and the join/create flows that lead to a guild.

- [ ] **Select a guild in the server rail**
  - [ ] Channel list loads for that guild; last selected channel restored → opens that channel directly
  - [ ] No channel restored/selected → channel list + "No conversation selected" placeholder (§2)
  - [ ] Guild header with banner loaded/loading/fallback; categories/channel grouping
  - [ ] "Members" shortcut appears when permitted and the server-member shortcut is enabled → opens server Members settings page
  - [ ] Server menu popup from the guild header/name (navigation, channels, notifications, settings, invite, leave, etc.) — popup, not a full screen
  - [ ] Previous/Next Server when the rail is hidden
  - [ ] Selecting a guild while search/switcher/settings is open follows the code's gates (settings and some popups block navigation; switcher can return a channel/friend target)
- [ ] **Create-server wizard** (Add Server / plus)
  - [ ] Choose: create your own vs join with an invite (demo notice that create/join are disabled offline)
  - [ ] Audience: community vs friends-and-me vs Skip/For now
  - [ ] Customize: name (prefilled from your name), icon upload/pending, continue/back; create pending; success closes the dialog and the new guild appears/is opened as the client delivers it; failure/error state
  - [ ] Join-server dialog: invite paste; Check Invite (busy/disabled when already a member/accepted); Join Server (enabled when parsed/ready); success lands in the joined server/channel and closes; back to Choose; cancel
  - [ ] Invite verification challenge after joining when required
  - [ ] Channel browser (Browse Channels) overlay: show-all toggle, search, visible channels grouped by category (voice first), status/saving/unavailable, permission-disabled toggles, close; changes the guild's channel-list membership
- [ ] **Server settings / server administration** (full modal; see §8)
  - [ ] Opened from server menu/settings; permission-gated; delete-server confirm; invite-people dialog; server privacy modal; server notification settings modal; member moderation dialogs
- [ ] **Guild folders / rail organization**
  - [ ] Rail rows are ungrouped servers first, then each folder's servers in folder order; freshly joined servers not yet in folder settings appear at the top as ungrouped; folders with no known guild are skipped; a folder with no id (standalone/unorganized) renders its servers directly without a folder header
  - [ ] Folder rows are collapsible/expandable; collapsed shows a folder mosaic, unread count, and server count, while expanded shows its server rows; the closing animation keeps servers listed until it finishes (retained in `closing`); with SingleOpenFolder, opening one folder closes the others with animation
  - [ ] A collapsed folder with unread members shows an unread indicator and may jump to the relevant member on mention; an expanded folder tracks a 0-unread badge; a guild inside a folder shows a voice badge when that guild has an active voice call
  - [ ] Folder context menu offers refresh folders from Discord, folder name/color, ungroup servers, move server outside folders, and group with another server; the folder editor edits name (max 100) and color, with save disabled while folders are pending/disconnected and cancel/close clearing it
  - [ ] Changes save through `save_guild_folders`; newly joined guilds are prepended as standalone folders so they are not deleted; drag-and-drop can move folders, move servers inside a folder, move a server before/after a server (creating a standalone folder), or dissolve a folder into standalone servers
  - [ ] There is no explicit "create folder" button in this rail code; creation is via drop before/after a server or into an ungrouped/standalone target. While folder settings are pending a "syncing server folders with Discord" label is shown; on load failure a retry button appears with the error as hover text and re-requests the load; absent settings still draw ungrouped servers, with folder rows appearing once loaded
  - [ ] Rows are capped by MAX_NAV + MAX_FOLDERS, and folders with no known guilds are skipped, so the rail can be shorter than the full settings list; expansion/collapse does not change Home/Guild screen identity, while selecting a server inside a folder does

## 6. Switcher and conversation search overlays

- [ ] **Ctrl+K / conversation switcher**
  - [ ] Lifecycle: closed returns no target and restores previous focus (waiting one frame when the switcher is closing over a modal); opening clears query/selection/composing/choices/search state and remembers prior focus; Escape, backdrop click, or Close cancels; selecting a result closes and returns a channel or friend target; a focused Close never opens a result
  - [ ] Result kinds: Text (`#`, guild scope), Voice (speaker icon, scope suffixed `Voice`), Direct (avatar/initials; friend rows appear only when no one-to-one DM suppresses them), Group (people icon, group scope)
  - [ ] Empty query: conversations first, then friends, capped at 20; eyebrow "Conversations and friends"; current conversation tagged and highlighted; scopes show guild name or friend handle; demo only changes avatar rendering (no demo-only switcher)
  - [ ] Query: words matched across channel/server names, recipient names, and handles; eyebrow "Results"; query bounded to 128 chars/512 bytes; 20-result cap; friend lookup capped by retained friend IDs; no-results empty state ("No conversations or friends match" + try-a-name hint); empty query with no conversations/friends also reaches that branch
  - [ ] Keyboard: up/down wrap, Enter opens the selected target, Esc closes, mouse click selects/opens; IME composing consumes Enter/arrows and warns to finish composing, while idle empty preedit/commit does not block navigation
  - [ ] Layout: max width 560; below 420 px uses 12 px margins and hides footer key hints; scroll area bounded by viewport
  - [ ] Refresh behavior: list refreshes on state changes, keeps the highlighted target when the query is unchanged, clamps selection, and can be stale between searches
  - [ ] Opens over the base screen when the switch shortcut fires and settings/switcher/IME/popup gates allow; not over fullscreen voice/video (frame returns early); returning a channel selects it, a friend opens a DM
- [ ] **Conversation search** (search button/Ctrl+F-style shortcut when allowed)
  - [ ] Lifecycle: closed sync clears search state and issues clear-search; close clears filter draft/view; toggle opens normal search or pins and enables filters for normal mode; preview/preview-pins are fixture-only under test/demo, not runtime states
  - [ ] Normal results pane: empty prompt ("Search this conversation" / type a query and press Enter); loading skeleton titled "Searching"; loaded result cards with channel headings and pagination; partial-indexing notice ("indexing is incomplete, results may be missing"); empty-hits state; error notice plus pager retry; no-permission/offline warning with disabled pager
  - [ ] Pager: previous/next, numbered pages with gaps, jump field, narrow layouts with 7/5/0 slots, retry slot, disabled while loading
  - [ ] Result attachment viewer: opens from a result attachment, revalidated against the current preview, clears when the message leaves the page; uses the bounded viewer with fit floor and download state
  - [ ] Result context menu: copy text/link/ID and plugin message actions; preview-limit notices hide text actions because text is not loaded
  - [ ] Pins popover (only when open and pins): anchored under the pin button, max 70% of viewport height clamped to 240–560; empty pins for all-unpinned or no-view-but-search-allowed with DM vs channel copy; loading placeholder cards; error with retry when an older cursor exists and an older-pins button; partial page with no usable pins note; disconnected/no-access warning and disabled controls; clicking a pinned result opens the message and closes the popover
  - [ ] Filter draft modal: From user picker, In channel picker only when guild channels exist, Has content-type multi-select, Mentions user picker, Date rows, Author type, Pinned toggle; apply builds and validates the query (date-range/search-term errors set an error notice); cancel/close returns cancel; clear resets query/dates/error; apply/cancel disabled when search is unavailable
  - [ ] Date rows: Before/After/During with kind select, date button, and remove button; zero rows offer Add date, one row offers the opposite kind to add the complementary bound, two rows hide the kind selector; calendar range starts 2015-01-02 and clamps to today, with month/day cells disabled outside; During produces inclusive midnight bounds; invalid dates/offsets/ranges return specific errors
  - [ ] Filter suggestion popup: active `has:` shows content-type suggestions (empty: "no matching content types"); active `from:`/`mentions:` shows users capped at 100 (empty: no matching users); active `in:` shows channels capped at 100, hidden in DMs, empty: no matching channels; with no active token the popup offers a search row, filter rows for from/in/has/mentions/more filters, and recent history (in omitted when the current conversation has no guild); history has clear/re-run-with-IDs and closes on outside click; Enter applies the highlighted row only when not IME-composing, and an invalid wire query disables the search row
  - [ ] Member search in composer: inline per slot, 350 ms debounce, resets on key/channel/generation/text, sends nothing for empty text/non-guild/no gateway, resets the sent flag on disconnect or cleared request; results/loading/empty/error as implemented; it is an inline field, not a modal
  - [ ] Widths/gates: narrow pane 60% (min 240), wide 45% capped; the pane is not shown for voice, and the focus shortcut is blocked by a top modal/popup
- [ ] **Emoji/sticker/GIF picker popout**
  - [ ] Tabs: Stickers, Emoji, Gifs; in reaction/choice mode only the Emoji tab is shown, while normal insert mode shows all three
  - [ ] Open/close: composer toggle (clicking the active tab closes), Escape closes and clears GIF state (reaction targets do not close), sync closes on channel/generation change unless a pending open is set; reaction targets use React, form-field targets use Choose (clearable); close-GIF resets section/query/debounce, reset keeps frequent usage, and used items update frecency
  - [ ] Search limits: emoji 64 chars over bundled/custom catalog; stickers 64 chars delegated to the sticker browser; GIFs 64 chars with 300 ms debounce and local favorites filtering
  - [ ] Emoji tab: frequent/used row when no query and no server; standard catalog plus current/other guild rails and server custom emoji; no-match, server-list-not-loaded, and server-has-no-custom-emoji states; search capped at 1000 with a "refine your search" note; Nitro-locked/unavailable custom emoji as disabled cells with Nitro or "cannot add this reaction right now" tooltips; footer hover preview
  - [ ] Sticker tab: Recent/current guild/other guilds/packs sections with collapsed/expanded headers and target-section forced-open/scroll; per-section and global no-results, 500-result cap note, loading skeleton, empty-server message, pending pack skeleton, and disabled stickers (Nitro/connection/permission reasons)
  - [ ] GIF tab: Home (Favorites/Trending tiles plus category tiles, trending loading placeholders and error with retry), Favorites (empty favorites, local no-match, masonry grid), Waiting ("searching Klipy" placeholder), Remote query (loading, error with retry, empty results with no-GIFs/no-trending/no-results copy, or grid); no connected session shows a "GIF search needs a connected session" status; grid favorite star disabled while sync is pending, placeholder tiles while artwork is not painted, send on click/favorite on star; favorites sync error with refresh control
  - [ ] Sticker details card (anchored popup, not full-screen): provenance Named/Loading/OtherServer/Unavailable, 64px artwork, name, provenance line, optional description in a 120px scroll, up to 3 sibling stickers from the source section, "View more stickers" opening the browse context; hover card shows artwork/name/click hint
  - [ ] Emoji details popup: hover card with artwork/name/click hint; anchored popup closes on disabled response; known custom source shows custom label + guild name, unavailable source shows source-unavailable copy, default emoji shows the default explanation, missing artwork falls back to `?`, and the context menu offers copy emoji
  - [ ] Demo affects avatars/media placeholders only; there is no demo-only picker mode
- [ ] **Timestamp picker popout** (composer timestamp target; message/editing context)
  - [ ] Date, clock, and offset text inputs with limits; style combobox with default/`t`/`T`/`d`/`D`/`f`/`F`/`s`/`S`/`R`; valid input shows a preview timestamp and token (R refreshes periodically); invalid input shows danger "invalid" and disables Insert; stale/full draft shows danger "rejected"; cancel/close clears the request; Insert returns the timestamp pick when valid; accept inserts immediately when there is no time range and retains/closes with the target composer

## 1. Boot, sign-in, first run, and pre-main states

- [ ] **Phase dispatch (top level)**
  - [ ] Temporary login webview takes precedence: header plus centered "Loading discord.com", never draws the main shell; Cancel clears login and sets Unauthenticated/Disconnected; window is resized from the login state
  - [ ] Authenticated main shell when `state.user` is Some and no login webview is open; overlays such as verification/onboarding/setup are drawn inside it
  - [ ] Restoring/saved-login boot when there is no user, no login webview, and `restoring()` returns a stage
  - [ ] Sign-in/no account when there is no user, no login webview, and no restore stage
  - [ ] Signed-in shell with lost/blocked session: if `state.user` remains Some but auth is not Authenticated (and not demo), the shell stays up and the title bar offers "Sign in again"; that sets `reconnect_requested`, opening the login view or reporting failure
  - [ ] Fixture/demo entry variants: `--demo` synthetic authenticated shell; `--demo-login`, `--demo-restoring`, `--demo-setup=N`, `--demo-onboarding`, `--demo-loading`; fixture-only, not shipped-client phases
- [ ] **Restoring screen** (returning account, saved login still loading)
  - [ ] Condition/stages: not fixture/demo/login/forgetting and auth not Failed/Expired/Challenged, plus credential-store work or a connection; "Checking your saved login…" while loading, otherwise "Connecting to Discord…"; fixture `--demo-restoring` forces the preview
  - [ ] Layout: header mark + window controls, centered plugin start screen if granted (otherwise app mark + "Welcome back" + stage + ellipsis), indeterminate progress bar, "Use a different account"; the start screen can request a window size; the bar/way out stay above plugin content
  - [ ] No sign-in controls/account actions; the only exit is "Use a different account" (cancels load, returns unauthenticated/disconnected)
  - [ ] Plugin start screen vs fallback: a valid granted screen replaces mark/copy; invalid/missing falls back to client mark/title/stage
  - [ ] Fixture-only restoring preview
- [ ] **Plugin start screen** (restoring / sign-in header / connecting; not a shipped app screen)
  - [ ] Validated/decoded once (images, palettes, frames); invalid/oversized returns None and falls back to the client header
  - [ ] No plugin/default header: client logo/title/subtitle, no window request or playback
  - [ ] With images: flush top-to-bottom stack, per-frame FPS, 4-entry palette (0/out-of-range transparent), accent recolor, texture reuse, one static frame
  - [ ] With title/subtitle: optional and independently truncated (not wrapped); with no images, a text-only header with no image gap
  - [ ] Scaling/no room: fit width and room above copy/bar/button capped at 1.0; zero scale skips images; bottom padding 32, estimates 80/80/124
  - [ ] Taller custom header/lift: raises the column from the previous frame; end records the height below the header
  - [ ] Window size request only while shown (otherwise interface/default); retire resets/releases textures when not drawn and is called every frame
  - [ ] Shown on restoring, not sign-in (sign-in draws its own mark/form)
  - [ ] Plugin ownership/persistence: lowest-id granted plugin, bounded file, cleared on disable/remove/fail/lost grant/session end

- [ ] **Native temporary login window** (separate webview, e.g. re-auth or no usable session)
  - [ ] Header: "Sign in to Discord" + warning that passwords and 2FA never leave; body: "Loading discord.com"
  - [ ] Window controls and **Cancel** (cancels login, sets unauthenticated/disconnected)
  - [ ] This window takes precedence over the main client, restoring, and sign-in screens while open
  - [ ] Temporary/hosted web login: closes the native form, opens the platform login webview, sets Authenticating/"Waiting for Discord login"; failure sets Failed/error label
  - [ ] Reconnect from unauthenticated: cancels the store load, opens the login view, or stores the error label if opening fails
- [ ] **Sign-in screen** (no session)
  - [ ] Frame/layout: header with mark, settings/update badge, window controls when custom; 48 px independence footer; vertically scrolling form centered slightly above middle; width cached between frames
  - [ ] Wide vs stacked: wide when the native form is shown, native stage is credentials-without-captcha, and width ≥ `SIGN_IN_WIDE + 32` (780); otherwise 400 + padding or 400, with QR/form stacked and a divider
  - [ ] Which layout: form shown when there are no saved accounts or the native form is open; otherwise saved-accounts layout with a "welcome back" header and "Use another account"
  - [ ] Saved-accounts layout: up to four account rows with remove controls (scrollable if more); click switches account, remove opens forget confirmation; "Use another account" opens the native form; "back to saved accounts" closes it
  - [ ] Native credentials: email/phone + password, login/"Logging in", forgot-password/register links, empty-field focus, disabled while busy/cooling/rate-limited, Enter submits when both fields are non-empty
  - [ ] Native MFA: TOTP 6 digits, SMS 6, backup 8 characters; method links, SMS resend, back-to-login, busy/cooldown disabling, submit at the required length
  - [ ] Native captcha: hCaptcha webview box height `(content height - 320).clamp(200, 520)`, spinner, cancel; solves either the password or QR step; expiry/failure shows an error and restarts QR when applicable
  - [ ] Native QR states: Off/Loading/Code/Scanned{code,account,approved}/Expired/Failed; scanned disables the form and shows a faded code/account; expired/failed offer a new code; renewals occur after four unused codes; fixture builds use a synthetic code
  - [ ] One attempt/busy/cooldown/rate limit: submitting stops the QR and starts one attempt; busy disables fields; cooldown repaints and blocks submission; rate limits clear the password and show an error; a failed password attempt is not kept waiting in the form
  - [ ] Errors/notices: red attention banner for Failed/Expired/Challenged with headline, redacted failure details, copyable report, and cache status; busy spinner with credential/cache status; 8-second saved-login notices; success/notice info banner
  - [ ] Forget-account confirmation (signed-in vs saved-only copy; pending removal makes sign-in busy and closing may be deferred)
  - [ ] Disclosure panels: About (risk/storage, "Forget saved login" outside fixtures), Session token (paste and connect, disabled when empty), Web (open Discord's hosted login in a temporary webview); one panel at a time, same link toggles
  - [ ] Offline preview fixture button seeds demo state and enters the offline main shell (fixture builds only)
  - [ ] Fixture `--demo-login` variants: default returning-owner roster, `=new`, `=panels`, `=failed`, `=forget`, `=mfa`, `=scanned`, `=expired`, `=error`, `=settings`/`=settings-updates`
  - [ ] Demo/preview variants (sign-in preview card, offline/demo state)
- [ ] **First-run setup wizard** (`setup_pending`, 7 steps over the app)
  - [ ] Gate/entry: `setup_pending` from persisted `loaded && !setup_done`; demo normally disables it unless `--demo-setup=N`; Settings > Appearance "Run setup again" opens step 0 and closes Settings; preview step clamps 0–6
  - [ ] Modal chrome: 7-step dots, 600×640 nominal clamped to available−32 with minimums 320×360, 72 px footer, 448 px measure, vertical scroll; backdrop clicks do not close; step 0 shows "Later in settings" instead of Back; non-last Back/Continue/Skip, last Done; Skip finishes immediately
  - [ ] Step 0 Appearance: theme preference cards, colour presets, primary-colour row
  - [ ] Step 1 Window: transparency/blur controls, restart notice when transparency enabled
  - [ ] Step 2 Desktop: startup-at-login switches and window/title-bar/tray switches
  - [ ] Step 3 Profiles: cosmetic switches
  - [ ] Step 4 Chat: zoom, compact message spacing, animated GIFs, auto/12/24-hour time format; reading preferences applied immediately, time format applied
  - [ ] Step 5 Notifications: desktop notifications, sounds, auto-idle
  - [ ] Step 6 Voice: noise suppression and push-to-talk through effective voice settings
  - [ ] Finish/reset: Done/Skip on the last step clears pending and resets step 0; Back decrements; Continue advances; no backdrop close
  - [ ] Opened from Settings (starts at a step) vs first-run; background app visible behind the modal
  - [ ] Per-step controls and their validation/reset behavior as implemented
  - [ ] Steady-refresh prompt: only when G-SYNC detected and the one-time offer unanswered (or setting on); confirm turn on/keep off, records the choice, survives session end/account switches; manual turning on marks it answered; setup takes precedence while pending
- [ ] **Server onboarding flow** (guild asks new members questions/verification)
  - [ ] No flow/generation resets the view; new (guild, generation) requests the form load and seeds chosen options/answers
  - [ ] Loading/unknown skeleton; footer Finish disabled "Please wait" (or Close if the form is already empty); "Not now" available when not finished
  - [ ] Error/retry: error notice suppresses the form; Retry footer (enabled unless busy) calls retry; close/Not now closes
  - [ ] Form prompts: title, required marker, pick-one/any hint, selectable option cards; single-select replaces, multi-select accumulates, check on selected, disabled while submitting
  - [ ] Verification/rules fields: description, review notice when needed, fields; Terms numbered rules + agreement checkbox; text/paragraph editors with placeholders/max; multiple choice radio rows; unknown required fields show an unsupported warning and block completion
  - [ ] Empty form/all set: success notice + Close
  - [ ] Submitted/Rejected outcomes: success/error notice; either Close unless a newer error wins
  - [ ] Submitting/busy/ready: fields/actions disabled ("Please wait"); Finish enabled only when complete and not busy; submitting sends a Submission and waits for the result
  - [ ] Close/Not now/Retry/Finish actions; dialog close closes; server name fallback guild → invite preview title → "This server"
  - [ ] Combined onboarding + verification in one flow; demo fixture (rules/terms, required multi-select, optional single-select, approved submission; `=closed` leaves closed)
- [ ] **Invite/verification challenge modal** (one pending challenge at a time)
  - [ ] No pending resets the view; a new challenge/generation replaces it and resets transient state
  - [ ] Four kinds with distinct copy; invite title from the preview embed when available; official fallback is the invite URL or `discord.com/channels/@me`
  - [ ] Idle/unstarted: warning card/lock/"One quick check"/body, "safer in the official Discord app" notice, Open Discord outline (opens URL and cancels the pending write), footer Verify/Cancel
  - [ ] Active/loading: captcha widget overlaid in a box `(content height - 260).clamp(160, 480)`; loading text/body; bounds recorded; Verify hidden, Cancel remains; `start_requested` true unless demo
  - [ ] Error: error notice below content; after a failed provider/load the view returns to idle with Verify available (Verify clears the error and reactivates); expiry/failure text comes from the desktop captcha layer
  - [ ] Cancel/close/Escape cancels the pending write and resets the view; success/failure clears via state transitions
  - [ ] Demo/offline: offline-preview key (no verification service contacted); Verify marks active but no provider request/`start_requested` false; captcha webview not opened
  - [ ] Desktop captcha sync: opens/moves/polls the temporary webview at bounds, handles expiry/failure, resumes on success, sets errors, refuses webviews for routes that cannot carry credentials
  - [ ] Fixture-only verification preview (synthetic invite/challenge, demo only); invite action dismiss for the same code sets active false instead of rejoining
- [ ] **Session-end flows** (account menu / sign-in actions)
  - [ ] Leave-this-account confirmation for switch/add: title "Leave this account?", body says drafts survive the switch, selected files must be reselected, and the account stays in the switcher; danger dialog; confirm finishes the pending switch/logout/add, cancel cancels; disabled while forgetting
  - [ ] Leave-this-session confirmation for logout: title "Leave this session?", body says drafts survive exit, selected files must be reselected, and logging out removes local account data
  - [ ] Warning notes: unsent messages, open edit, server-settings changes, dirty theme editor, pending uploads, extension/cache cleanup, settings/reading/game/tray errors
  - [ ] Forget account confirmation: names the account and whether it is signed in; confirm removes saved login/cached history/drafts (or queues removal), cancel keeps; signing out is requested instead when the forgotten account is current
  - [ ] Switching accounts: reads the saved login, shows "Reading the saved login…", connects with save; failure says to sign in again; success starts the new session
  - [ ] Adding an account: same dirty-work guard then the sign-in/addition flow
  - [ ] Close cleanup waits: closing while forgetting/cache clearing/extension cleanup/downloads are pending cancels the close and may reopen after cleanup; window stays open until cleanup finishes
  - [ ] Forgetting state: close/leave dialog disabled, "wait for removal" note, close blocked while cleanup pending
  - [ ] Add account / switch account requests routed through session end
- [ ] **Signed-in client readiness states**
  - [ ] Startup warning toasts (read state, notification settings, session status, emojis, stickers, channels/contacts) with "Couldn't load X. Reconnect to retry."; each category toasts once per generation
  - [ ] Gateway connected/disconnected/reconnecting status affecting enablement (Friends lists, Add Friend, requests, search, commands)
  - [ ] Demo mode: synthetic data, offline preview banners, create/join disabled, simulated actions, offline screen-share preview, no verification service contacted
  - [ ] Synthetic recovery harness (`recovery_demo.rs`) is not a shipped screen: debug/demo-only offline assertions (send without attach while disconnected, reload once/no replacement, disconnect preserves REST reload, nonce/ambiguous send, stale resume, blocked sends); no transport/storage/window/audio
- [ ] **Proxy credentials form** (Settings > Network, not a top-level screen)
  - [ ] No applied endpoint: fields/buttons disabled, "apply first"; a typed draft for another endpoint must be applied before saving
  - [ ] Plain-HTTP warning when the endpoint starts `http://`
  - [ ] Loading/busy: form disabled, status may show busy; host returns Pending and waits
  - [ ] Saved/ready: store has credentials for the applied endpoint, saved true and no newer status → "ready"; loading success clears status
  - [ ] Store failure/unavailable: status/error shown; form remains usable for Save/Remove; failed deletion stays paused until a new Save/Remove succeeds
  - [ ] Invalid credentials/apply-first/demo: invalid (including SOCKS length limits) shows "invalid"; a queued request for a non-applied endpoint shows "apply first"; demo shows "demo"; busy shows "busy"
  - [ ] Save/remove/draft lifecycle: Save queues with the applied endpoint; Remove clears the draft and queues removal with no credentials; the host clears the draft only on acceptance (rejected save keeps typed values); changing the endpoint clears draft/status and discards late results; removal pauses immediately and stays paused on failure
  - [ ] Security/bounds: username ≤256, password ≤1024, masked input, undo history cleared per frame, Zeroizing, OS credential store with a documented no-store fallback, never in UI/request logs

## 10. Extension-specific surfaces

- [ ] **Plugin interface** (§2): tree, host Friends page, host Messages page, plugin chat visit; control row can append Settings and page controls, and Settings opens the normal settings modal
- [ ] **Plugin start screen** (restoring/sign-in header/connecting; see §1)
- [ ] **Plugin result** takes the window; **plugin settings dialog** sits over Settings
- [ ] **Extensions settings page**
  - [ ] Plugin catalog vs theme catalog toggle; active theme first; search/filter/clear; refresh/import/create theme/more menu; busy/catalog-refreshing spinner; responsive 1/2/3-column grid; skeleton while refreshing; empty/no-results/no-themes/no-extensions states
  - [ ] Plugin cards without previews; theme cards with preview images/cover or native preview; enabled/disabled/update/cleanup/active states; enable/disable/update actions
  - [ ] Preview modal: enlarged catalog image or live theme preview viewer
  - [ ] Details modal: description/tags/capabilities/information/version/author/license/size/checksum/source/update/review state; disable/enable/review-enable/settings/close; cleanup retry
  - [ ] Consent modal: explicit permission grants; reviewed/unreviewed warning; enable requires every capability; cancel; disable-removes-local-data note
  - [ ] Plugin settings dialog: manifest panel pages/tabs, loading/failed/retry, no panel actions, Serein placement option, close
  - [ ] Result window: proposed composer replacement, proposed app action/effect, dynamic panel, rich-presence editor, Apply/Apply to draft/Close, stale context discard, error dialog; when inside settings it reuses settings pages
  - [ ] Dynamic rendering: text/headings/rows/buttons/inputs/checkboxes/selects/sliders; settings pages/tabs
  - [ ] Theme editor: edit theme, preview bar, gallery preview/active theme, reset theme
  - [ ] Runtime management: import/consent entry, error display, reset all extension UI, remove plugin runtime
- [ ] **Extension effects/app actions** (`extension_app.rs` describes/applies confirmed effects, no screens of its own)
  - [ ] Navigation effects: Navigate, JumpToMessage, Home, OpenView, OpenProfile, Search, Notice, CopyText; AppView targets include Friends/Home, conversation search, pins, members, threads, and the settings pages listed in §7
  - [ ] Voice effects: SetVoice, LeaveVoice, and app actions for join/decline/camera/stream/watch/stop/participant audio/stream audio; current-call and watched-stream identity is rechecked
  - [ ] Local settings and notification settings patches; external link is deferred to the native browser confirmation via the timeline browser-opening state
  - [ ] `extension_navigate` / `extension_voice_current` enforce readable channels and unchanged call identity
  - [ ] Action descriptions cover friend/profile/audio/voice/stream/camera/screen/attachment/device actions, messaging search/pins/archives/member search/profile/GIFs, server admin/folders/invite/join/group/external link, and message edit/delete/pin/reaction/forward/etc.
- [ ] **Extension message/account/server/admin actions** surfaced in menus and modals as implemented

## 11. Condition axes (the product behind most combinations)

- [ ] **Identity/session:** signed in / signed out / restoring / challenge / forgetting / demo
- [ ] **App phase:** login-webview precedence / authenticated main / restoring / sign-in / lost-session shell with "Sign in again" / fixture-demo variants (`--demo`, `--demo-login=*`, `--demo-restoring`, `--demo-setup=N`, `--demo-onboarding`, `--demo-loading`)
- [ ] **Sign-in/native flow:** saved-accounts vs native form; credentials / MFA (TOTP/SMS/backup) / captcha / QR (Off/Loading/Code/Scanned/Expired/Failed); busy, cooldown, rate limit, one attempt; errors/notices, disclosure panels, forget/switch/add, close cleanup waits; wide 780 vs stacked
- [ ] **Onboarding/verification:** loading skeleton / error+retry / empty-all-set / submitted-rejected / busy-ready; idle-unstarted / active / error / demo offline; generation reset; invite preview title and official fallback
- [ ] **Setup:** pending gate, step 0–6, Back/Continue/Skip/Done, backdrop no-close, finish reset, steady-refresh prompt, setup-override precedence
- [ ] **Proxy form:** no endpoint / plain HTTP / busy / saved-ready / store failure / invalid / apply-first / demo / draft lifecycle and rejected-save retention
- [ ] **Connection:** gateway connected, reconnecting, disconnected, presence loaded/failed
- [ ] **Guild/server context:** no guild / guild with no channel / guild + text / guild + voice / guild + forum / guild + thread / guild + stage / DM / group DM / plugin interface / fullscreen
- [ ] **Friends tab:** Online, All, Pending (incoming/outgoing), Restricted, Add
- [ ] **Home scope/navigation:** Friends pane only when selected None and guild None; Home = guild None + selected None; last DM vs `open_messages`/Home; `last_viewed_dm` only guildless 1 | 3; Home rail/notification clicks; Trail Home/Channel; navigate Home clearing selection/history/search/scroll/parked reply/app commands but not necessarily guild; `arrived_home` fallback when the selected channel dies; rejected history steps
- [ ] **DM list sidebar / rows:** Home Scope::Home with Requests shelf, Pinned shelf, DirectMessages heading, activity-sorted unpinned; request/spam exclusions, count fold/hidden tweak, pinned Home-only vs guild Favorites, heading always present with New Message; empty line under the heading even with shelves; synchronous rebuild; 1:1 vs group rows (32px avatar, presence/typing badges, custom-status subtitle vs recipient count + 1 "members", " · unavailable", unread dot, selected highlight, pin/unpin/drag, avatar click selects without opening profile)
- [ ] **Guild channel list:** Scope::Guild with Favorites shelf (no Requests/DirectMessages); categories kind 4 sorted, empty-category drop, collapse/expand reveal only unread visible 0/5/15/16 vs expand all children/threads, nested threads/spine/mute inheritance, forum containers/new-post counts, external URL/unavailable suffix, hidden opt-in vs can_view, muted hiding except selected/focus/thread parent, voice/stage lane and stage rows, banner rows/Browse Channels opt-in, empty "no conversations", synchronous rebuild
- [ ] **Guild folders:** ungrouped-then-folder order, freshly joined ungrouped, skip no-guild folders, no-id standalone, collapsed mosaic/unread/server count vs expanded rows, closing animation retained, SingleOpenFolder, mention jump/voice badge, context menu/editor/name max 100/color/save pending/disconnected, save_guild_folders/prepend standalone, drag moves/dissolve/no explicit create button, pending sync label, load-failure retry, absent settings ungrouped, MAX_NAV + MAX_FOLDERS cap, selection inside folder changes identity
- [ ] **Channel kind:** text 0, DM 1, guild voice 2, group DM 3, category 4, announcement 5, thread 10–12, stage 13, forum/media 15–16; 14 is directory-not-implemented; no enum, only predicates (`is_stage`, `is_guild_voice`, `supports_text`); navigable vs `select` rejection; non-text fresh vs text history; permission gates; thread/forum/archive gates
- [ ] **Channel state:** loaded, empty, history loading, history error, read-only/permission-denied, pending channel reference, deleted/missing; welcome vs intro vs empty freshness (loading/unavailable/stale/fresh); unread auto/held/dismissed/summary/jump; pending outgoing; older placeholders; typing/folds/filters/search/edit-delete overlays; Friends pane scope/selected/guild; arrived_home fallback; last DM/open_messages; DM sidebar order/exclusions/empty line; guild list collapse/reveal/mute/hidden/voice lane/favorites; folder collapse/closing/SingleOpenFolder/pending/retry/cap
- [ ] **Forum/thread/archive state:** initialized vs first-page skeleton vs loaded cards/tags/sort/layout; empty filtered vs tag-selected vs none; footer loading/error/load more; composer posting/attachment/tag cap/required tags; settings panel max 20/hide-after-inactivity; thread create pending/error/invalid/success; archive active/older/kind/filter/pagination/four skeletons/older no-match; thread view starter/sidebar joined vs unjoined
- [ ] **Conversation state:** normal, replying, editing, draft, staged attachments, uploading, send pending/failed, throttled, call in progress, screen share, video
- [ ] **Thread/forum state:** list, post open, archived post, create-thread pending/error/success, archive popup open/filtered/paginated/loading/error; regular voice not connected/empty roster/last-known/grid/focus/no-video/screen-share invite/error/demo/fullscreen; stage no instance/active/topic editing/error banner/audience cap/controls/notices; video media pane Idle/Loading/Playing/Paused/Ended/Failed/spoiler/fullscreen/download-open/frame bounds; channel browser opt-in/show-all/enabled status/search ordering/blank no-results/resets; client-core select/history/Home/forum pages/thread membership/archive bounds/kind 14/unknown kinds
- [ ] **Voice state:** no active call/join choices (Join Voice/Stage/Answer/Start) vs active non-stage grid/focus vs stage page (banner, speaker/request/audience, moderator actions, listen-only) vs DM call panel/incoming banner vs no active DM call; empty roster/last-known; failed/no permission/pending switch/call full; phases (Connecting…/Ringing/Securing/Connected·waiting/Voice connected/Call failed), call-switch 12s confirmation, reconnect attempts/detail; chat open/hidden, stage focus local/stream/participant, fullscreen, screen share viewing, stream invite/watch-limit, screen-share picker states, latency popup and inline audio card
- [ ] **Search state:** closed/open query/filters draft/date rows/suggestions/history; loading skeleton, partial indexing, result cards, empty hits, error + retry, pager slots/retry; pins popover empty/loading/error/disconnected; result attachment viewer; filter suggestion popup (has/from/mentions/in or generic rows); member search per slot; channel reference pending
- [ ] **Switcher state:** empty query/query/no matches/IME composing/narrow/wide/current tag; 20-result cap and 128-char/512-byte query bound; focus restore/close behavior; demo only affects avatars
- [ ] **Picker/dialog state:** emoji tab vs reaction-vs-choose target, GIF mode (Home/Favorites/Waiting/Remote), sticker provenance (Named/Loading/OtherServer/Unavailable), timestamp style/invalid/rejected, poll draft/posting/error, join lookup/preview/errors, invite directory writable/paused/loading/error, forward targets/locked/submitted, thread create pending/error/invalid, confirmation enabled/danger/note/Enter; members-directory search/sort/filter/card-vs-table/paging/menu, emoji upload queue/review-uploads, role list/editor/tabs/save/switch-discard/delete-confirm, audit filters/load-more/expanded, integrations pages/editor/deletion, moderation ready/unready/uncertain/retry, privacy switches; extension catalog/search/refresh/grid/skeleton/empty, preview/details/consent/settings/result windows, dynamic elements/theme editor/runtime reset, effects/app actions/identity recheck; demo only affects avatars/media placeholders
- [ ] **Settings:** page (16 user / 10 server), signed-out vs signed-in, allowed vs disallowed page, dirty, saving, pending, error, retry, theme editor dirty, keybind capture, extension settings/theme preview
- [ ] **Permissions:** can view/connect/manage/moderate per guild/channel; pages hidden/fallback; dialogs enabled/disabled; delete server/role/emoji etc. allowed or not
- [ ] **Loading/error taxonomy:** loading skeleton/spinner, empty state, error + retry, unavailable/unknown data, pending action, success/closed, stale/expired
- [ ] **Width/layout:** <420 switcher narrow, <720 members dialog/no voice chat side, ≥720 member pane/voice split, ≥620 settings wide nav, ≥700 full profile split, fullscreen media/voice
- [ ] **Title/chrome:** custom vs native title bar, hidden rail, sidebar width bounds, member preference, voice chat open/hidden, DM call stage/bar, RTL per-text/cache/caret, demo/offline badge, overlay draw order
- [ ] **Stacking/precedence:** fullscreen voice/video replace the whole frame; settings/server settings render as modals with the background disabled; other dialogs/popovers are drawn in a fixed overlay order (and can stack, e.g. attachment viewer below later dialogs); settings and several popups block shortcut/navigation gates; plugin interface replaces panes; onboarding/verification/setup are modals over the client

## 12. Worth-testing explicit combinations

- [ ] Friends Online + presence warning + search with no matches
- [ ] Friends All + query matching only offline users (All still shows them; Online would not)
- [ ] Friends Pending incoming + Accept; outgoing + Cancel; pending action disables both; empty unknown
- [ ] Friends Add + busy "Sending…"; Add + disconnected/reconnect hint; Add + demo simulated action
- [ ] 1:1 DM + docked profile + search open (search replaces profile)
- [ ] 1:1 DM + call in progress (stage/header swap) + voice+chat split vs full stage
- [ ] Group DM + add-recipients picker + pending/error + success closes
- [ ] Guild text + thread open + thread create dialog (creator over thread)
- [ ] Guild text + search open + pins popout + attachment viewer on a result (overlay stack)
- [ ] Forum list + tag filter + post composer + thread open + archive popup (archive skipped when it is the forum parent; otherwise overlays)
- [ ] Voice stage + chat split + fullscreen stage + screen-share settings dialog (precedence: fullscreen replaces; settings dialog is an overlay in normal stage)
- [ ] Voice stage + screen-share viewing + fullscreen stream focus
- [ ] User Settings + Profile editor dirty + save/discard; Settings + theme editor dirty + discard confirm; Settings + keybind capture (shortcuts blocked)
- [ ] User Settings over sign-in (signed-out pages only)
- [ ] Server Settings + Roles dirty save bar + role editor confirmation; Server Settings + Members moderation dialog; Server Settings + delete server name typing/pending
- [ ] Server Settings + page not allowed → permission fallback; no allowed permission → modal closes
- [ ] Switcher empty query over Friends vs over guild+channel; switcher no matches; IME composing blocks Enter
- [ ] Search over forum vs over guild text; the search pane is not shown for voice; pins popout in DM vs guild
- [ ] Boot: restoring → sign-in → main; native login window replacing main; sign-in settings modal over sign-in; setup wizard over app; onboarding/verification/setup precedence; steady-refresh prompt after setup
- [ ] Session end: logout vs switch vs forget confirmations; forgetting blocks close/leave; draft/upload/theme/cleanup notes in leave dialog
- [ ] Switcher: empty query vs query/no matches; IME composing warning and blocked Enter; <420 footer/hints hidden; over Friends vs guild+channel; focused Close never opens
- [ ] Search: empty prompt vs loading skeleton/partial indexing; empty hits vs error+retry vs pager states; pins popover empty/loading/error/disconnected; filter draft with date rows/invalid range; suggestion popup has:/from:/mentions:/in:/generic rows; member search debounce and no-request conditions (empty/non-guild/no gateway)
- [ ] Picker/dialog: emoji reaction mode (only Emoji tab) vs insert mode (all tabs); GIF Home/Favorites/Waiting/Remote; sticker provenance Named/Loading/OtherServer/Unavailable; timestamp invalid/rejected; poll posting/invalid; forward 5-target cap/locked/submit; thread create invalid name/demo-disabled; join lookup error/accepted/demo; invite directory paused/loading/error/empty; confirmation disabled vs Enter-confirmed
- [ ] Menus: channel dialog integrations page/discard confirm/feedback; group edit vs leave; post editor edit vs delete/failure feedback; text menu popup-only; user menu popup-only; account presence/custom-status dialogs
- [ ] Boot phase: login webview replacing main/restoring/sign-in; lost-session shell + "Sign in again"; restoring plugin start vs fallback; sign-in wide 780 vs stacked; saved accounts vs native form; MFA/captcha/QR/scanned/expired/rate-limit; forget/switch/add and close cleanup; setup gate/step/backdrop/steady prompt; verification idle/active/error/demo; onboarding loading/error/empty/submitted; proxy form no endpoint/plain HTTP/busy/saved/failure/draft retention
- [ ] Shell: custom vs native title bar, hidden rail, sidebar bounds, member preference, voice stage-only vs stage+chat vs chat-only, DM call stage/bar, RTL caret/cache, demo badge, overlay order

- [ ] Admin: members directory card-vs-table/paging/menu, emoji queue/review-uploads, role editor tabs/save/switch-discard/delete-confirm, audit filters/load-more/expanded, integrations editor/deletion, moderation uncertain/retry, invite directory paused/writable
- [ ] Extensions: catalog vs theme, search/refresh/grid/skeleton/empty, preview/details/consent/settings/result windows, dynamic elements/theme editor/runtime reset, effects navigation/voice/settings/identity recheck
- [ ] Fixture/demo: `--demo-login` variants, `--demo-setup=N`, `--demo-onboarding`, `--demo-loading`, synthetic recovery harness (not a shipped screen)
- [ ] Channel routing: unknown/kind 14/category not navigable; non-text fresh vs text history; permission/read/compose/attach/forum/thread/archive gates
- [ ] Text: channel welcome vs 1:1/group intro vs "Welcome to #" vs thread title; empty loading skeleton/unread bar vs freshness labels; unread auto/held/dismissed/summary/jump; pending outgoing/older placeholders; thread starter only after history; sidebar joined vs unjoined/muted parent; archive kind filter/no match/error/create disabled
- [ ] Forum: first-page skeleton vs loaded cards/tags/sort vs empty filtered/tag-selected/none; footer loading/error/load more; composer posting/attachment unavailable/tag cap/required tag; settings max 20/hide-after-inactivity; thread create invalid/pending/success; archive four skeletons/older no-match/last page; paste/upload tray
- [ ] Voice: no-active join choices vs active stage/focus vs stage page vs DM call panel/incoming banner vs no active DM; listen-only vs moderator/audience actions; failed/no permission/pending switch/call full; phases/call-switch 12s/reconnect attempts; screen-share picker/live strip/watch-limit/stream invite; not connected/dark stage vs empty roster/last-known vs grid/focus/no-video vs error/demo/fullscreen; stage no instance vs active/topic editing/error banner; video media pane states/spoiler/fullscreen/download-open; latency/audio inline
- [ ] Friends/home scope: Friends pane vs selected channel/guild; navigate Home leaving guild set vs arrived_home fallback; last DM vs Home; DM sidebar requests/pinned/remainder order, spam/requests exclusion, empty line with shelves; guild list favorites vs none, collapsed unread-only reveal vs expanded all, muted/hidden filtering, voice/stage lane, banner/Browse Channels, empty; folders collapsed/expanded/closing/SingleOpenFolder, no-id standalone, pending/retry/cap
- [ ] DM/group opening: existing 1:1 vs OpenDm vs selection moved; group 2–9 reuse/create vs invalid size; full group picker; header group-add zero slots; profile handoff draft/newer profile/cancel; notification open-messages fallback; disappeared channel fallback
- [ ] Demo mode: offline preview banners, disabled create/join, simulated friend request, offline screen-share preview, no verification service
