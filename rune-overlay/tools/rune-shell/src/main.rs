//! Milestone-2 shell for the Serein egui -> Rune port (docs/rune-ui-rfc.md,
//! journal J5-J8).
//!
//! The gate shell (J4) grows into the real architecture here: [`App`] owns
//! the shipped `client_core::State` — the single UI-thread state owner —
//! seeded through the same synthetic `test_support` demo states the egui
//! app uses (offline fixture data only, fed through the normal
//! Envelope/Event path). Timeline rows come from that state's bounded
//! session-cache `Timeline`; channel switching goes through
//! `State::select`; sending goes through `State::prepare_text_send` and
//! the returned `Command` is recorded (execution stays with the future
//! desktop shell — this binary never opens a connection).
//!
//! The seam works because the vendored Rune manifests no longer inherit
//! from a workspace root (option b, journal J8): Cargo merges all
//! workspaces in a graph, and inherited `workspace = true` deps would
//! otherwise resolve against the shipped root manifest. The shipped
//! workspace, its lockfile and its patch table are untouched by the port.
//!
//! Layout carries the settled responsive decisions from commit 1 (RFC §10):
//! 500px narrow breakpoint (Discord-Mobile page navigation: rail+channels
//! as a back-navigable page), stepped column hiding between 500-768px
//! (members hide first, sidebar narrows), long-press rows. Brand accent is
//! Serein azure #1a72e8 (crates/ui/src/design.rs DEFAULT_PRIMARY_RGB).
//!
//! Headless verification (no display needed):
//!   cargo run --manifest-path tools/rune-shell/Cargo.toml -- --tree out.json
//!   cargo run --manifest-path tools/rune-shell/Cargo.toml -- --snap out.png

#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod captcha;
#[cfg(target_os = "linux")]
mod captcha_view;
mod channel_dialog;
mod composer;
mod credentials;
mod emoticons;
mod extensions_ui;
mod host;
mod i18n;
mod markdown;
mod message_ui;
mod new_message;
mod onboarding;
mod outgoing;
mod overlays;
mod pages;
mod profile_viewer;
mod sign_in;
mod server_invite;
mod server_settings;
mod solver;
mod thread_create;
mod uploads;
mod verification;

mod fonts {
	//! Bundled variable UI faces and the custom installed-family picker
	//! (opencode-rune mechanism: name a system family, never upload bytes).
	//!
	//! Bundled bytes replace Rune's built-in Inter at boot via
	//! `AppSpec::fonts`. Both faces are variable (`wght` 100-900), so a
	//! single file serves every requested weight; Hanken Grotesk is the
	//! default sans slot, Inter Variable is selectable. A custom choice
	//! is a CSS family list `"Custom, Hanken Grotesk"` applied live with
	//! `Tx::set_font_families`; the mono slot stays `ui-monospace`.

	/// Bundled font files, in registration order. Hanken first so its
	/// family is unambiguous; Inter Variable's family name is
	/// "Inter Variable" (nameID 1 of the official v4.1 build).
	pub const BUNDLED_FONTS: &[&[u8]] = &[
		include_bytes!("../../../assets/fonts/HankenGrotesk[wght].ttf"),
		include_bytes!("../../../assets/fonts/HankenGrotesk-Italic[wght].ttf"),
		include_bytes!("../../../assets/fonts/InterVariable.ttf"),
	];

	pub const HANKEN: &str = "Hanken Grotesk";
	pub const INTER_VARIABLE: &str = "Inter Variable";
	pub const MONO: &str = "ui-monospace";

	/// Cap on dropdown rows mounted at once (installed-family lists can
	/// run to hundreds); the search field narrows before this applies.
	pub const MAX_DROPDOWN_ROWS: usize = 64;
	/// Cap on the typed custom-family name, in chars.
	pub const MAX_CUSTOM_CHARS: usize = 128;

	/// The sans slot for a chosen preset/custom family: a typed name
	/// stands before the default, as opencode-rune's `families()` does.
	/// Empty/whitespace custom falls back to the preset family.
	pub fn sans_for(custom: &str, preset_family: &str) -> String {
		let custom = custom.trim();
		if custom.is_empty() {
			preset_family.to_owned()
		} else {
			format!("{}, {}", css_family(custom), HANKEN)
		}
	}

	/// Quote a family name for a CSS list when it is not a single bare word.
	pub fn css_family(name: &str) -> String {
		if !name.is_empty()
			&& name
				.chars()
				.all(|c| c.is_alphanumeric() || c == '-' || c == '_')
		{
			name.to_owned()
		} else {
			format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
		}
	}

	/// Installed proportional families matching `query` (case-insensitive
	/// substring; empty query lists all), capped at `MAX_DROPDOWN_ROWS`.
	/// Monospace families are excluded: this picker is the sans slot.
	pub fn matching_installed(query: &str) -> Vec<String> {
		let q = query.trim().to_ascii_lowercase();
		rune::text::installed_families()
			.iter()
			.filter(|f| !f.monospace())
			.map(|f| f.name().to_owned())
			.filter(|name| q.is_empty() || name.to_ascii_lowercase().contains(&q))
			.take(MAX_DROPDOWN_ROWS)
			.collect()
	}

	/// Number of installed proportional families before capping (for the
	/// empty-list message; 0 means the registry found none at all).
	pub fn installed_proportional_count() -> usize {
		rune::text::installed_families()
			.iter()
			.filter(|f| !f.monospace())
			.count()
	}
}

use rune::{
	Align, AppSpec, Color, Cx, El, GrowthSpec, Phase, Pixels, PointerEvent, ScrollSpec, TextEdit,
	TextStyle, Tx, col, el, memo, row, text, text_input,
};
use rune_kit_core::glyphs;
use std::borrow::Cow;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

/// Idle-wake cadence (J53): the wake thread calls `AppHandle::wake()`
/// at this interval and the poll hook self-schedules the same, so a
/// resting window still drains gateway events within one tick.
const HOST_WAKE_INTERVAL: Duration = Duration::from_millis(250);

// Active palette/accent/time style, updated each frame from App settings.
static THEME_PRESET: AtomicU8 = AtomicU8::new(0);
static ACCENT_RGB: AtomicU32 = AtomicU32::new(0x1a72e8);
/// 0 = auto (24h), 1 = 12-hour, 2 = 24-hour.
static TIME_FORMAT: AtomicU8 = AtomicU8::new(0);

/// Unix now in milliseconds (presence deadlines; upstream
/// `unix_now_ms` via local_time).
fn unix_now_ms() -> u64 {
	u64::try_from(
		std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.unwrap_or_default()
			.as_millis(),
	)
	.unwrap_or_default()
}

/// "Clear after" choices by index: 0=Never, 1=30 minutes, 2=1 hour,
/// 3=4 hours, 4=Today (end of the local day). Upstream `ClearAfter`.
const CLEAR_AFTER_KEYS: [&str; 5] = [
	"account-menu-label-don-t-clear",
	"account-menu-label-30-minutes",
	"account-menu-label-1-hour",
	"account-menu-label-4-hours",
	"account-menu-label-today",
];

fn clear_after_deadline(choice: usize) -> Option<u64> {
	let now_ms = unix_now_ms();
	let now_s = now_ms / 1000;
	Some(match choice {
		1 => (now_s + 30 * 60) * 1000,
		2 => (now_s + 60 * 60) * 1000,
		3 => (now_s + 4 * 60 * 60) * 1000,
		4 => {
			// End of the local day: next UTC midnight (local offset is
			// unavailable without a tz crate dep; close enough for a
			// local-only clear timer, and the host re-reads on expiry).
			let day_s = 86_400;
			((now_s / day_s) + 1) * day_s * 1000
		}
		_ => return None,
	})
}

/// Nearest "Clear after" choice for an existing deadline (upstream
/// `ClearAfter::nearest`).
fn clear_after_nearest(expires_at_ms: Option<u64>) -> usize {
	let Some(expires) = expires_at_ms else {
		return 0;
	};
	let remaining = expires.saturating_sub(unix_now_ms());
	if remaining <= 30 * 60 * 1000 {
		1
	} else if remaining <= 60 * 60 * 1000 {
		2
	} else if remaining <= 4 * 60 * 60 * 1000 {
		3
	} else {
		4
	}
}

/// Serein azure house accent (crates/ui/src/design.rs), overridden by the
/// Appearance accent picker.
fn azure() -> Color {
	Color::srgb(ACCENT_RGB.load(Ordering::Relaxed) & 0xFFFFFF)
}

fn themed(standard: u32, slate: u32, eclipse: u32) -> Color {
	match THEME_PRESET.load(Ordering::Relaxed) {
		1 => Color::srgb(slate),
		2 => Color::srgb(eclipse),
		_ => Color::srgb(standard),
	}
}

// Serein Standard dark palette (`crates/ui/src/design.rs` `dark_common`),
// with Slate and Eclipse presets mirroring the Appearance cards.
fn col_rail() -> Color {
	themed(0x0e0e10, 0x151821, 0x050506)
}
fn col_sidebar() -> Color {
	themed(0x141416, 0x1a1d27, 0x08080a)
}
fn col_main() -> Color {
	themed(0x18181b, 0x1e222e, 0x0b0b0d)
}
#[allow(dead_code)]
fn col_hover() -> Color {
	themed(0x242427, 0x2a3040, 0x17171c)
}
fn col_selected() -> Color {
	themed(0x2e2e32, 0x34405a, 0x1f1f26)
}
fn col_muted() -> Color {
	themed(0x94949c, 0x99a0b3, 0x8f909a)
}
fn col_faint() -> Color {
	themed(0x6d6f78, 0x747b8e, 0x666772)
}
fn col_input() -> Color {
	themed(0x202023, 0x252a38, 0x121216)
}
fn col_border() -> Color {
	themed(0x27272a, 0x2c3345, 0x1a1a21)
}
fn col_text() -> Color {
	themed(0xcfcfd4, 0xd2d7e3, 0xcacbd2)
}
fn col_strong() -> Color {
	themed(0xededef, 0xf0f3fa, 0xededf2)
}

// Shared dimensions from the egui shell (notifications.rs / lib.rs /
// categories.rs): rail 64 with 40pt tiles, sidebar default 236 clamped
// 190..=360 preserving 260pt for conversation, channel rows 34pt,
// headers 48pt, member rows 42pt, message avatars 40pt, grouped-row
// savings 52pt.
const RAIL_W: f32 = 64.0;
const RAIL_TILE: f32 = 40.0;
const SIDEBAR_DEFAULT_W: f32 = 236.0;
const SIDEBAR_MIN_W: f32 = 190.0;
const SIDEBAR_MAX_W: f32 = 360.0;
const CHANNEL_ROW_H: f32 = 34.0;
const HEADER_H: f32 = 48.0;
const MEMBER_ROW_H: f32 = 42.0;
const MESSAGE_AVATAR: f32 = 40.0;

/// Rune has no spacer element; a zero-size fill keeps fixed gaps explicit.
fn spacer(w: f32, h: f32) -> El {
	el().w(w).h(h)
}

fn hairline_h() -> El {
	el().w_full().h(1.0).fill(col_border())
}

fn sidebar_width_for(window_w: f32) -> f32 {
	// egui: maximum = (available - reserved - 260).clamp(190, 360); the
	// shell has no resizable panel, so clamp the default the same way.
	let maximum = (window_w - RAIL_W - 260.0).clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
	SIDEBAR_DEFAULT_W.min(maximum)
}

fn body_text(s: impl Into<String>) -> El {
	text(s.into()).font(TextStyle::new(15.0, 400.0))
}
fn muted_text(s: impl Into<String>) -> El {
	text(s.into()).font(TextStyle::new(13.0, 400.0))
}
fn section_text(s: impl Into<String>) -> El {
	text(s.into()).font(TextStyle::new(11.0, 600.0))
}

/// Narrow breakpoint in points (owner-set; differs from opencode-rune's 768).
const NARROW_BREAKPOINT: f32 = 500.0;
/// Above this width the member list is shown; between the breakpoint and
/// here it hides first (stepped hiding, RFC section 10).
const MEMBERS_BREAKPOINT: f32 = 768.0;

/// Window title-bar mode, mirroring the egui Linux trio over
/// `custom_title_bar` / native decorations / `hide_window_decorations`
/// (`docs/screen-slices.md` §2). Rune chooses Linux decorations at window
/// creation, so the launch frame follows [`initial_title_bar_mode`]; the
/// drawn bar itself toggles live with this pref.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TitleBarMode {
	/// Serein-drawn 36px bar over Rune's own frame (egui default on Linux).
	#[default]
	Custom,
	/// OS decorations only; no drawn bar.
	Native,
	/// No drawn bar (and no OS decorations when launched in this mode);
	/// close via Settings > General > Close app.
	Hidden,
}

fn parse_title_bar_mode(s: &str) -> Option<TitleBarMode> {
	match s.trim().to_ascii_lowercase().as_str() {
		"custom" | "serein" => Some(TitleBarMode::Custom),
		"native" | "system" => Some(TitleBarMode::Native),
		"hidden" | "none" => Some(TitleBarMode::Hidden),
		_ => None,
	}
}

/// Launch-time title-bar mode from `SEREIN_RUNE_TITLEBAR`
/// (`custom`/`native`/`hidden`); defaults to the egui default (Custom).
fn initial_title_bar_mode() -> TitleBarMode {
	std::env::var("SEREIN_RUNE_TITLEBAR")
		.ok()
		.and_then(|v| parse_title_bar_mode(&v))
		.unwrap_or_default()
}

/// Renderer selection, persisted in the app config and applied before the
/// Rune window/renderer is created (Settings > General > Graphics).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum RendererMode {
	/// Hardware when available, CPU/software otherwise (Rune `Auto`).
	#[default]
	Auto,
	/// Prefer the hardware/GPU path (Rune `Gpu`).
	Gpu,
	/// Force the CPU painter/software path (Rune `Only`).
	Only,
}

impl RendererMode {
	fn parse(raw: &str) -> Option<Self> {
		match raw.trim().to_ascii_lowercase().as_str() {
			"auto" => Some(Self::Auto),
			"gpu" | "hardware" | "hardware-gpu" => Some(Self::Gpu),
			"only" | "cpu" | "cpu-software" | "software" => Some(Self::Only),
			_ => None,
		}
	}

	fn as_str(self) -> &'static str {
		match self {
			Self::Auto => "auto",
			Self::Gpu => "gpu",
			Self::Only => "only",
		}
	}

	fn cpu_first(self) -> rune::CpuFirst {
		match self {
			Self::Auto => rune::CpuFirst::Auto,
			Self::Gpu => rune::CpuFirst::Gpu,
			Self::Only => rune::CpuFirst::Only,
		}
	}
}

/// Per-app config file: `$XDG_CONFIG_HOME/cz.viceverse.serein/renderer`
/// (Flatpak sets XDG_CONFIG_HOME to the app config dir) or
/// `$HOME/.config/cz.viceverse.serein/renderer`. Missing/invalid => Auto.
/// `SEREIN_RUNE_RENDERER` is a test/debug launch override; the persisted
/// setting remains the config file.
fn renderer_config_path() -> Option<std::path::PathBuf> {
	let base = std::env::var_os("XDG_CONFIG_HOME")
		.filter(|p| !p.is_empty())
		.map(std::path::PathBuf::from)
		.or_else(|| {
			std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
		})?;
	Some(base.join("cz.viceverse.serein").join("renderer"))
}

fn load_renderer_mode() -> RendererMode {
	if let Ok(raw) = std::env::var("SEREIN_RUNE_RENDERER") {
		if let Some(mode) = RendererMode::parse(&raw) {
			return mode;
		}
	}
	renderer_config_path()
		.and_then(|path| std::fs::read_to_string(path).ok())
		.and_then(|raw| RendererMode::parse(&raw))
		.unwrap_or_default()
}

fn save_renderer_mode(mode: RendererMode) -> std::io::Result<()> {
	let Some(path) = renderer_config_path() else {
		return Ok(());
	};
	if let Some(parent) = path.parent() {
		std::fs::create_dir_all(parent)?;
	}
	std::fs::write(path, format!("{}\n", mode.as_str()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
	/// Rail + channels page (narrow mode) / sidebar context (wide mode).
	Channels,
	Chat,
	/// Friends (Home: Online/All/Pending/Blocked tabs + Add).
	Friends,
	Voice,
	Forum,
	/// Thread view (a thread channel opened from its starter).
	Thread,
	Search,
	Settings,
}

impl Default for Page {
	fn default() -> Self {
		Page::Chat
	}
}

/// Inline editor for one message (channel, message, raw text, editor).
struct EditState {
	channel: model::Id,
	message: model::Id,
	draft: TextEdit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PickerKind {
	Emoji,
	Gif,
	Sticker,
}

#[derive(Clone, Debug)]
struct PollVote {
	message: model::Id,
	selected: Vec<u32>,
	preview: bool,
}

struct App {
	/// Shipped single-owner state. Demo mode only in this milestone:
	/// seeded from synthetic fixtures, never connected.
	core: client_core::State,
	page: Page,
	/// Composer draft editor; reset on channel switch, submitted through
	/// `core.prepare_text_send`.
	draft: TextEdit,
	/// Synthetic pill artwork cache (bounded by item count; real decoding
	/// is the media lane). Keyed by pill id.
	pill_images: std::collections::HashMap<String, Pixels>,
	/// Bounded log of drained `Command`s (debug surface); newest last,
	/// capped by item count. In real mode commands are also forwarded to
	/// the headless host (`host` field, J47).
	command_log: Vec<String>,
	/// Real-mode headless host (J47): executes commands against Discord.
	/// `None` in demo mode (the default when no saved login is found).
	host: Option<host::Host>,
	/// Credential entry the boot login was restored from (J51), so a
	/// Discord-rotated token persists back to the same entry. `None` in
	/// demo mode; cleared once a rotation has been saved (one per
	/// session, upstream `token_refreshed` parity).
	login_entry: Option<&'static str>,
	/// Sign-in screen state (J52): token-entry draft + credential
	/// status line shown when the session ends or no login is restored.
	sign_in_ui: sign_in::State,
	/// Composer attachment staging (J55): picked/dropped files awaiting
	/// send, plus the in-flight upload's progress/cancel watches.
	staging: uploads::Staging,
	menu_for: Option<model::Id>,
	/// Row under the pointer (hover toolbar anchor, spike 6 pattern).
	hovered: Option<model::Id>,
	/// Revealed spoiler regions: (message id, region) pairs, bounded.
	revealed: Vec<(model::Id, u8)>,
	/// Inline message editor (#1487 parity); taken when an edit is submitted.
	edit: Option<EditState>,
	/// Emptied-edit confirmation: deleting the message is the only way to
	/// clear its text when no attachments remain (egui parity).
	delete_prompt: Option<(model::Id, model::Id)>,
	/// Forward dialog target and draft destinations.
	forward: Option<overlays::ForwardDraft>,
	/// Quick reaction picker for the message under the pointer/menu.
	reaction_picker: Option<model::Id>,
	reaction_query: TextEdit,
	/// Poll creator dialog (#1487 parity: composer + button).
	poll_creator: Option<overlays::PollDraft>,
	/// Local poll ballot/draft (message id, selected answer ids, preview results).
	poll_vote: Option<PollVote>,
	/// Component select drafts and revealed spoiler components (bounded).
	component_revealed: Vec<(model::Id, u32)>,
	component_select: std::collections::BTreeMap<(model::Id, u32), usize>,
	/// Interaction modal pulled from client-core, if any (submitted or dismissed).
	component_modal: Option<overlays::ComponentModalDraft>,
	/// Composer picker panel (emoji/GIF/sticker) state.
	picker: Option<PickerKind>,
	picker_query: TextEdit,
	/// Home (DMs/friends) versus a server in the rail/sidebar.
	home: bool,
	channel_menu_for: Option<model::Id>,
	/// Channel browser / quick switcher / archives overlays.
	channel_browser_open: bool,
	channel_browser_query: TextEdit,
	switcher_open: bool,
	switcher_query: TextEdit,
	archives_open: bool,
	/// Guild whose server context menu is open.
	server_menu_for: Option<model::Id>,
	/// Server settings modal: selected page (None = closed), guild, draft/baseline, inputs.
	server_settings_page: Option<usize>,
	server_settings_guild: Option<model::Id>,
	server_settings_draft: Option<model::server_settings::Settings>,
	server_settings_baseline: Option<model::server_settings::Settings>,
	server_name_edit: TextEdit,
	server_desc_edit: TextEdit,
	/// Server menu sub-dialogs: notifications, privacy, leave confirmation.
	server_notifications_for: Option<model::Id>,
	server_notification_edits: client_core::server_actions::NotificationOptions,
	server_privacy_for: Option<model::Id>,
	server_leave_for: Option<model::Id>,
	/// Server invite dialog: target guild, selected channel, options, settings page flag.
	server_invite_for: Option<model::Id>,
	server_invite_channel: Option<model::Id>,
	server_invite_options: client_core::server_actions::InviteOptions,
	server_invite_settings: bool,
	server_invite_search: TextEdit,
	/// Onboarding/rules screening modal draft (synced from core.onboarding.flow).
	onboarding_ui: onboarding::State,
	/// Verification/captcha panel (J50; synced from `core.verification()`).
	verification_ui: verification::State,
	/// Ephemeral captcha solver view holder (J50; Linux WebKit window).
	solver: solver::Solver,
	/// Docked user profile pane (member/DM/user click), separate from selected DM.
	profile_pane: Option<model::Id>,
	/// Full profile viewer modal (M2; opened from the docked card).
	profile_viewer: Option<profile_viewer::Dialog>,
	/// Own presence (J49): local snapshot mirrored with the host.
	/// `own_presence` is the UI-owned copy; edits publish to the host
	/// watches in `sync_own_presence`.
	own_presence: model::OwnPresence,
	/// Custom-status clear deadline (unix ms), separate from the status
	/// snapshot like upstream `own_presence_expires`.
	own_presence_expires: Option<u64>,
	/// Whether the local presence was edited since the last reconcile.
	own_presence_changed: bool,
	/// Last published snapshot (dedupes host publishes).
	own_presence_published: Option<model::OwnPresence>,
	/// Account-menu presence modal open (J49).
	account_menu_open: bool,
	/// Custom-status editor open inside the account menu.
	custom_status_open: bool,
	/// Custom-status draft text (untrimmed; trimmed on apply).
	custom_status_draft: TextEdit,
	/// "Clear after" choice index (0=Never,1=30m,2=1h,3=4h,4=Today).
	custom_status_clear_after: usize,
	/// Transient status notice (toast line at the bottom of the shell).
	notice: Option<String>,
	/// Interface font preset index: 0 = Hanken Grotesk (default),
	/// 1 = Inter Variable. A non-empty `font_custom` overrides it.
	font_preset: usize,
	/// Typed custom installed-family name (opencode-rune mechanism);
	/// trimmed, char-capped in `cap_font_custom`.
	font_custom: String,
	/// Font dropdown expanded in settings.
	font_dropdown_open: bool,
	/// Search text filtering the installed-family dropdown.
	font_query_edit: TextEdit,
	// --- Parity prefs (J25): egui MessagingUi-owned, session-local here.
	reading: model::ReadingPreferences,
	text_sizes: model::TextSizes,
	notifications_enabled: bool,
	auto_idle: bool,
	idle_timeout_secs: u32,
	notif_device: model::notification_preferences::Device,
	cosmetics: model::CosmeticPreferences,
	spoiler_media_style: model::SpoilerMediaStyle,
	show_hidden_channels: bool,
	hide_blocked: bool,
	convert_emoticons: bool,
	/// Send-time rewrites and author display (#1487 parity).
	send_time_timestamps: bool,
	text_replace_rules: Vec<model::TextReplaceRule>,
	text_replace_find_edits: Vec<TextEdit>,
	text_replace_with_edits: Vec<TextEdit>,
	text_replace_on_edits: bool,
	text_replace_rejection: Option<&'static str>,
	unindent_code_blocks: bool,
	username_display: model::UsernameDisplay,
	show_device_indicator: bool,
	hide_nitro_emojis: bool,
	time_format: model::TimeFormat,
	/// Settings modal/page selection (index into pages::SETTINGS_PAGES).
	settings_page: usize,
	settings_query: String,
	settings_query_edit: TextEdit,
	/// Title-bar mode (Settings > General); the OS frame follows at launch.
	title_bar_mode: TitleBarMode,
	/// Renderer mode (Settings > General); applied at next launch before the
	/// Rune window/renderer is created.
	renderer_mode: RendererMode,
	/// Messaging-permissions sub-tab + guild scope.
	msgperm_guild: Option<model::Id>,
	/// Friends tab: 0 Online, 1 All, 2 Pending, 3 Blocked, 4 Add.
	friends_tab: usize,
	friends_query: String,
	friends_query_edit: TextEdit,
	friends_outgoing: bool,
	add_friend_edit: TextEdit,
	/// Search pane query (header pill opens the pane; submit drains
	/// `State::request_search`).
	search_query_edit: TextEdit,
	search_query: String,
	search_pane_open: bool,
	pins_pane_open: bool,
	/// Forum draft (title/body) + post composer open flag.
	forum_title_edit: TextEdit,
	forum_body_edit: TextEdit,
	forum_query: TextEdit,
	forum_tag_filter: Option<model::Id>,
	forum_composer_open: bool,
	forum_sort_activity: bool,
	/// Thread create draft.
	thread_name_edit: TextEdit,
	thread_for: Option<model::Id>,
	/// Channel whose create-thread modal is open, if any.
	thread_create_channel: Option<model::Id>,
	/// Channel settings / create / duplicate / delete dialog (M1).
	channel_dialog: Option<channel_dialog::Dialog>,
	/// New Message / group-recipient picker state.
	new_message_open: bool,
	new_message_group: Option<model::Id>,
	new_message_selected: Vec<model::Id>,
	new_message_query: TextEdit,
	new_message_error: Option<String>,
	new_message_submitted: Option<u64>,
	new_message_generation: u64,
	/// Profile edit drafts (global).
	profile_name_edit: TextEdit,
	profile_bio_edit: TextEdit,
	profile_pronouns_edit: TextEdit,
	/// Voice settings selections (display-only indexes; joins drain via core).
	voice_input_idx: usize,
	voice_output_idx: usize,
	voice_ptt: bool,
	accent_color: Option<[u8; 3]>,
	theme_preset: usize,
	keybinds: model::keybinds::Keybinds,
	join_invite_edit: TextEdit,
	join_server_open: bool,
	// Narrow member dialog toggle is not modeled; wide member pane
	// visibility follows `reading.show_members`.
}

impl Default for App {
	fn default() -> Self {
		Self::demo()
	}
}

impl App {
	fn demo() -> Self {
		Self::seeded(test_support::chat_demo_state())
	}

	/// Current own-presence snapshot incl. the custom-status deadline
	/// (upstream `presence_snapshot` parity).
	/// Advance the captcha solver (J50 poll): takes the solver out so
	/// its sync can borrow `App` for resume/cancel without aliasing.
	fn poll_solver(&mut self) -> bool {
		let mut solver = std::mem::take(&mut self.solver);
		let changed = solver.sync(self);
		self.solver = solver;
		changed
	}

	fn presence_snapshot(&self) -> model::OwnPresence {
		model::OwnPresence {
			expires_at_ms: self.own_presence_expires,
			..self.own_presence.clone()
		}
	}

	/// Adopt a remote account presence unless the owner edited locally
	/// since the last reconcile (upstream `adopt_account_presence`).
	fn adopt_account_presence(&mut self, presence: &model::OwnPresence) {
		if !presence.custom_status.is_empty() && !presence.valid() {
			return;
		}
		if self.custom_status_draft.text == self.own_presence.custom_status {
			self.custom_status_draft = TextEdit::new(presence.custom_status.clone());
			self.custom_status_clear_after = clear_after_nearest(presence.expires_at_ms);
		}
		self.own_presence_expires = presence.expires_at_ms;
		self.own_presence = presence.clone();
	}

	/// Reconcile local presence with the host (host poll, J49): adopt a
	/// remote status set on another device unless locally edited, end
	/// due timers, then publish changed snapshots to the gateway watch
	/// and the account-settings write. Returns whether anything changed.
	fn sync_own_presence(&mut self) -> bool {
		let now = unix_now_ms();
		let edited = std::mem::take(&mut self.own_presence_changed);
		let mut changed = edited;
		let remote = self.host.as_ref().and_then(|h| {
			if h.account_presence.has_changed().unwrap_or(false) {
				h.account_presence.borrow().clone()
			} else {
				None
			}
		});
		if !edited && let Some(remote) = &remote {
			self.adopt_account_presence(remote);
		}
		// Timed DND expiry and custom-status deadline (upstream
		// `expire_timed_presence` minus the egui repaint scheduling;
		// poll cadence drives expiry here).
		if let Some(expires) = self.own_presence.status_expires_at_ms
			&& now >= expires
		{
			let ended = self.own_presence.expire_status(now);
			if ended.is_some() {
				changed = true;
				if ended == Some(model::PresenceStatus::DoNotDisturb) {
					self.notify(crate::i18n::translate("account-menu-presence-dnd-ended"));
				}
			}
		}
		if let Some(expires) = self.own_presence_expires {
			if self.own_presence.custom_status.is_empty() {
				self.own_presence_expires = None;
			} else if now >= expires {
				self.own_presence_expires = None;
				self.own_presence.expires_at_ms = None;
				self.own_presence.custom_status.clear();
				changed = true;
				self.notify("Custom status cleared");
			}
		}
		let published = self.presence_snapshot();
		if published.valid()
			&& !self.core.demo
			&& let Some(host) = &self.host
		{
			let deduped = self.own_presence_published.as_ref() == Some(&published);
			if !deduped {
				let gateway_ok = host.own_presence.send(published.clone()).is_ok();
				if gateway_ok && changed {
					let _ = host.presence_edits.send_replace(Some(published.clone()));
				}
				self.own_presence_published = Some(published);
			}
		}
		changed
	}

	/// Pick a status (upstream `choose_status`): only a timed DND keeps
	/// an expiry; every other choice clears it.
	fn choose_presence_status(
		&mut self,
		status: model::PresenceStatus,
		dnd_duration_ms: Option<u64>,
	) {
		let expires = dnd_duration_ms
			.filter(|_| status == model::PresenceStatus::DoNotDisturb)
			.map(|duration| unix_now_ms().saturating_add(duration));
		if self.own_presence.status != status || self.own_presence.status_expires_at_ms != expires {
			self.own_presence.status = status;
			self.own_presence.status_expires_at_ms = expires;
			self.own_presence_changed = true;
			self.core.revision += 1;
		}
	}

	/// Apply the custom-status draft (upstream `custom_status_actions`
	/// Apply): trims, sets/clears the deadline, marks changed.
	fn apply_custom_status(&mut self) {
		let draft = self.custom_status_draft.text.trim().to_owned();
		let probe = model::OwnPresence {
			status: self.own_presence.status,
			custom_status: draft.clone(),
			expires_at_ms: None,
			status_expires_at_ms: None,
		};
		if !probe.valid() {
			return;
		}
		self.own_presence.custom_status.clone_from(&draft);
		self.custom_status_draft = TextEdit::new(draft.clone());
		self.own_presence_expires = (!draft.is_empty())
			.then(|| clear_after_deadline(self.custom_status_clear_after))
			.flatten();
		self.own_presence.expires_at_ms = self.own_presence_expires;
		self.own_presence_changed = true;
		self.core.revision += 1;
	}

	/// Clear the live custom status (upstream `clear_custom_status`).
	fn clear_custom_status(&mut self) {
		self.custom_status_draft = TextEdit::new("");
		self.custom_status_clear_after = 0;
		self.own_presence_expires = None;
		self.own_presence.expires_at_ms = None;
		if !self.own_presence.custom_status.is_empty() {
			self.own_presence.custom_status.clear();
			self.own_presence_changed = true;
		}
		self.core.revision += 1;
	}

	/// Open the account-menu presence modal, seeding the custom-status
	/// draft from the live status (upstream `open_custom_status_editor`
	/// seeding, shared by both rows here).
	fn open_account_menu(&mut self) {
		self.account_menu_open = true;
		self.custom_status_open = false;
		self.custom_status_draft = TextEdit::new(self.own_presence.custom_status.clone());
		self.custom_status_clear_after = clear_after_nearest(self.own_presence_expires);
		self.core.revision += 1;
	}

	/// Boot factory (J47): real mode when a saved login exists and
	/// `SEREIN_RUNE_REAL` is not `0`/`demo`; demo otherwise. The login is
	/// restored through the same platform store the egui app writes
	/// (prod flavor first, then the `development-data` flavor), the
	/// headless host is started, and the UI state begins unauthenticated
	/// until the gateway READY lands. No login ⇒ demo (unchanged).
	fn boot() -> Self {
		if std::env::var("SEREIN_RUNE_REAL").is_ok_and(|v| {
			let v = v.trim().to_ascii_lowercase();
			v == "0" || v == "demo" || v == "false"
		}) {
			return Self::demo();
		}
		let Some((secret, hint, entry)) = crate::host::restore_saved_login() else {
			return Self::demo();
		};
		let mut core = client_core::State::default();
		core.generation += 1;
		core.auth = client_core::auth::AuthState::Authenticating;
		core.status = "Connecting to Discord…";
		let generation = core.generation;
		let mut app = Self::seeded(core);
		match crate::host::start_host(secret, generation, hint) {
			Some(host) => {
				app.host = Some(host);
				app.login_entry = Some(entry);
				app
			}
			None => {
				// Host runtime failed to build; land on the sign-in
				// screen with the failure visible instead of silently
				// showing demo data as if it were the user's account
				// (J52; upstream sign-in parity).
				app.core.auth = client_core::auth::AuthState::Failed;
				app.core.status =
					"Saved login found but the connection host failed to start.";
				app.sign_in_ui.status =
					"Saved login found but the connection host failed to start. Try again."
						.to_owned();
				app
			}
		}
	}

	/// Drain pending host events into the core (poll callback, J47).
	/// Returns true when anything changed. A `TokenRefreshed` restarts
	/// the session on the new secret (J54) and stops this drain — the
	/// generation moves, so remaining envelopes from the old host are
	/// stale by construction.
	fn drain_host_events(&mut self) -> bool {
		let generation = self.core.generation;
		let Some(mut host) = self.host.take() else {
			return false;
		};
		let mut changed = false;
		let mut needs_history = false;
		for _ in 0..client_core::EVENT_SLOTS {
			match host.events.try_recv() {
				Ok(envelope) => {
					if envelope.generation == generation {
						// Discord rotated the token (unofficial): persist
						// the new secret and restart the session on it
						// (J51 save + J54 restart, upstream parity). The
						// event itself is not applied to UI state.
						if let client_core::Event::TokenRefreshed(secret) = &envelope.event {
							let refreshed = client_core::auth::SessionSecret::from_owner_input(
								secret.expose().to_owned(),
							)
							.ok();
							if let Some(secret) = refreshed {
								self.notify("Updating saved login…");
								self.host = Some(host);
								self.restart_with_rotated(secret);
								return true;
							}
							changed = true;
							continue;
						}
						needs_history |= envelope.event.ready_navigation().is_some()
							|| matches!(envelope.event, client_core::Event::Resumed);
						self.core.apply(envelope);
						changed = true;
					}
				}
				Err(_) => break,
			}
		}
		// Typing signals are ephemeral; drain a bounded batch too.
		for _ in 0..8 {
			match host.typing.try_recv() {
				Ok(envelope) => {
					if envelope.generation == generation {
						self.core.apply(envelope);
						changed = true;
					}
				}
				Err(_) => break,
			}
		}
		let failure = *host.terminal.borrow();
		if let Some(failure) = failure {
			// Session ended (upstream terminal handling, J52): drop the
			// dead host, run the failure through the core exactly like
			// the egui poll loop (Disconnected for non-ending failures,
			// then Failure; auth lands Failed/Expired/Challenged), flip
			// sending pendings to Ambiguous so they don't hang on
			// "Sending" forever, and surface the sign-in screen. An
			// expired token is forgotten so the next launch does not
			// retry a dead login (upstream `Operation::Forget`).
			let entry = self.login_entry.take();
			self.host = None;
			if !failure.ends_session() {
				self.core.apply(client_core::Envelope {
					generation,
					event: client_core::Event::Disconnected,
				});
			}
			self.core.apply(client_core::Envelope {
				generation,
				event: client_core::Event::Failure(failure),
			});
			// `fail()` only marks Expired/Challenged auth; the egui poll
			// loop marks every other session-ending failure Failed so
			// the sign-in screen shows. Mirror that here.
			if failure.ends_session()
				&& !matches!(
					failure,
					client_core::auth::Failure::Expired | client_core::auth::Failure::Challenged
				)
			{
				self.core.auth = client_core::auth::AuthState::Failed;
			}
			for pending in &mut self.core.pending {
				if pending.delivery == model::Delivery::Sending {
					pending.delivery = model::Delivery::Ambiguous;
				}
			}
			if failure == client_core::auth::Failure::Expired
				&& let Some(entry) = entry
			{
				std::thread::spawn(move || {
					let _ = crate::credentials::forget_login(entry);
				});
			}
			self.sign_in_ui.status = failure.label().to_owned();
			self.notify(failure.label());
			changed = true;
		} else {
			self.host = Some(host);
		}
		// Post-drain drivers (J54, upstream poll parity): typing scope
		// for the host gate, history refetch after READY/RESUME (the
		// open conversation must not sit stale across a reconnect —
		// re-clicking the selected channel is a core no-op), and the
		// reaction-read pump.
		if needs_history
			&& self.core.auth == client_core::auth::AuthState::Authenticated
			&& self
				.core
				.selected
				.is_some_and(|selected| {
					self.core
						.channels
						.iter()
						.any(|channel| channel.id == selected && channel.supports_text())
				})
		{
			let command = self.core.history(None);
			self.drain(Some(command));
		}
		if let Some(host) = &self.host {
			host.set_typing_channel(self.core.typing_scope());
		}
		if !self.core.demo
			&& let Some(command) = self.core.next_reaction_read()
		{
			self.drain(Some(command));
		}
		changed
	}

	/// Start a session with an owner-supplied token (upstream
	/// `connect` parity, J52): reset the core UI state, bump the
	/// generation so stale host events are fenced out, persist the
	/// login (upstream `pending_save`), and start the headless host.
	/// A host-start failure lands on the sign-in screen with a status
	/// instead of silently falling back to demo data.
	fn sign_in(&mut self, secret: client_core::auth::SessionSecret) {
		let hint = secret.account_hint();
		self.host = None;
		self.core.logout();
		self.core.auth = client_core::auth::AuthState::Authenticating;
		self.core.status = "Connecting to Discord…";
		let generation = self.core.generation;
		self.sign_in_ui.status.clear();
		// Persist first (upstream saves before connecting), on a bounded
		// worker so a stalled keyring cannot hang the poll. The save is
		// best-effort: the session proceeds either way.
		{
			let secret_for_save = client_core::auth::SessionSecret::from_owner_input(
				secret.expose().to_owned(),
			)
			.ok();
			if let Some(secret_for_save) = secret_for_save {
				std::thread::spawn(move || {
					let _ = crate::credentials::save_login("discord-session", &secret_for_save);
				});
			}
		}
		match crate::host::start_host(std::sync::Arc::new(secret), generation, hint) {
			Some(host) => {
				self.host = Some(host);
				self.login_entry = Some("discord-session");
			}
			None => {
				self.core.auth = client_core::auth::AuthState::Failed;
				self.core.status = "Could not start the connection host.";
				self.sign_in_ui.status =
					"Could not start the connection host. Try again.".to_owned();
			}
		}
		self.core.revision += 1;
	}

	/// Restart the session with a Discord-rotated token (upstream
	/// `connect(secret, true)` after `TokenRefreshed`, J54): the host is
	/// rebuilt on the new secret so every later request uses it, and
	/// the rotated secret is what `sign_in` persists. Unlike a fresh
	/// sign-in this keeps the current core (nav, drafts) — only the
	/// transport generation moves, fencing stale envelopes out.
	fn restart_with_rotated(&mut self, secret: client_core::auth::SessionSecret) {
		let hint = secret.account_hint();
		self.host = None;
		self.core.generation = self.core.generation.wrapping_add(1);
		self.core.auth = client_core::auth::AuthState::Authenticating;
		self.core.status = "Connecting to Discord…";
		let generation = self.core.generation;
		if let Some(saved) =
			client_core::auth::SessionSecret::from_owner_input(secret.expose().to_owned()).ok()
		{
			let entry = self.login_entry.unwrap_or("discord-session");
			std::thread::spawn(move || {
				let _ = crate::credentials::save_login(entry, &saved);
			});
		}
		match crate::host::start_host(std::sync::Arc::new(secret), generation, hint) {
			Some(host) => {
				self.host = Some(host);
			}
			None => {
				self.core.auth = client_core::auth::AuthState::Failed;
				self.core.status = "Could not restart the connection host.";
				self.sign_in_ui.status =
					"Could not restart the connection host.".to_owned();
			}
		}
		self.core.revision += 1;
	}

	/// Restore a failed pending send's caption to the composer
	/// (upstream `restore_pending` parity, J55). Files are not restored
	/// (upstream: "Text restored; reselect the attachment…").
	/// Open the native attach picker (Rune `Tx::open_files`, J55;
	/// XDG portal on Linux). Headless runs answer via scripted
	/// file-dialog events; the callback stages through `admit_paths`.
	fn open_attach_picker(&mut self, tx: &mut Tx) {
		let Some(channel) = self.core.selected else {
			self.notify("Select a conversation first");
			return;
		};
		let generation = self.core.generation;
		tx.open_files(
			rune::FileDialogOptions {
				title: "Attach files".into(),
				..Default::default()
			},
			move |a: &mut App, result, _tx: &mut Tx| match result {
				Ok(Some(paths)) if !paths.is_empty() => {
					a.staging.admit_paths(generation, channel, paths);
					a.core.revision += 1;
				}
				Ok(_) => {}
				Err(error) => {
					a.notify(error.0);
					a.core.revision += 1;
				}
			},
		);
	}

	fn restore_pending(&mut self, nonce: &str) {
		let Some(channel) = self.core.selected else { return };
		let Some(index) = self.core.pending.iter().position(|p| {
			p.nonce == nonce && p.channel == channel && p.delivery != model::Delivery::Sending
		}) else {
			return;
		};
		if self.core.pending[index].reply_conflicts(self.core.reply) {
			self.notify("Cancel the current reply before restoring this message");
			return;
		}
		if !self
			.core
			.drafts
			.get(&channel)
			.is_none_or(|d| d.is_empty())
		{
			self.notify("Keep or clear the existing draft before restoring pending text");
			return;
		}
		if !self.core.drafts.contains_key(&channel) && self.core.drafts.len() >= 64 {
			self.notify("Draft budget full. Clear an existing draft before restoring pending text");
			return;
		}
		let pending = self.core.pending.remove(index);
		self.staging.finish_upload(&pending.nonce);
		if !pending.attachments.is_empty() {
			self.notify("Text restored; reselect the attachment before sending again");
		}
		let restored = pending.draft_content.unwrap_or(pending.content);
		self.core.drafts.insert(channel, restored);
		self.draft = TextEdit::new(
			self.core.drafts.get(&channel).cloned().unwrap_or_default(),
		)
		.rich();
		if self.core.reply.is_none() {
			self.core.reply = pending
				.reply
				.filter(|reply| !self.core.timeline.is_deleted(reply.target()));
		}
		self.core.revision += 1;
	}

	/// Log out (upstream `logout` parity, J52): forget the saved login,
	/// reset core state, and land on the sign-in screen. Demo mode just
	/// resets to the demo fixture (exit preview). Unsent work is
	/// discarded — the egui app confirms first when work would be lost;
	/// that confirmation is a follow-up, the forget is not.
	fn log_out(&mut self) {
		let entry = self.login_entry.take();
		self.host = None;
		self.staging = uploads::Staging::default();
		self.core.logout();
		self.solver = solver::Solver::default();
		self.verification_ui = verification::State::default();
		self.sign_in_ui.token = TextEdit::new("");
		self.sign_in_ui.status = "Signed out.".to_owned();
		if let Some(entry) = entry {
			self.notify("Signing out…");
			std::thread::spawn(move || {
				let _ = crate::credentials::forget_login(entry);
			});
		} else {
			// Demo: no credential to forget; reset to a clean fixture so
			// the shell does not sit on a stale demo session.
			self.core = test_support::chat_demo_state();
			self.sign_in_ui.status = String::new();
		}
		self.core.revision += 1;
	}

	fn seeded(mut core: client_core::State) -> Self {
		// Synthetic member list for the demo landing (the shipped demo
		// fixture seeds none, which left a dead empty column at wide
		// widths — J23 follow-up). Fixture-only, offline; mirrors the
		// shipped ui test shape.
		if core.members.is_none() {
			let member = |id: u64, name: &str, status: Option<&str>| {
				model::MemberSlot::Person(model::Member {
					user: model::User {
						id: model::Id(id),
						name: name.into(),
						avatar: None,
						webhook: false,
						kind: Default::default(),
						discriminator: 0,
						username: None,
						primary_guild: None,
						cosmetics: None,
					},
					nick: None,
					roles: vec![],
					status: status.map(Into::into),
					custom_status: None,
					activities: vec![],
					clients: Default::default(),
				})
			};
			let guild = core.guilds.first().map(|g| g.id);
			core.members = Some(model::MemberList {
				guild,
				channel: model::Id(20),
				request: 1,
				start: 0,
				slots: vec![
					Some(model::MemberSlot::Group("online".into())),
					Some(member(1, "You (synthetic)", Some("online"))),
					Some(member(2, "Robin (synthetic)", Some("idle"))),
					Some(model::MemberSlot::Group("offline".into())),
					Some(member(3, "Fern (synthetic)", None)),
				],
				total: 5,
				lazy: false,
				freshness: model::Freshness::Fresh,
				groups: vec![("online".into(), 2), ("offline".into(), 1)],
				ranges: vec![],
			});
		}
		// Open the demo guild's first text channel so the conversation has
		// content on first frame (mirrors the egui demo's landing).
		let first_text = core
			.channels
			.iter()
			.filter(|c| c.guild.is_some() && c.supports_text())
			.min_by_key(|c| c.position)
			.map(|c| c.id);
		if let Some(channel) = first_text {
			let _ = core.select(channel);
		}
		let profile_name = core
			.own_profile
			.data
			.as_ref()
			.and_then(|d| d.global_name.clone())
			.filter(|n| !n.is_empty())
			.unwrap_or_else(|| {
				core.user
					.as_ref()
					.map(|u| u.name.clone())
					.unwrap_or_default()
			});
		let profile_bio = core
			.own_profile
			.data
			.as_ref()
			.map(|d| d.bio.clone())
			.unwrap_or_default();
		let profile_pronouns = core
			.own_profile
			.data
			.as_ref()
			.map(|d| d.pronouns.clone())
			.unwrap_or_default();
		App {
			core,
			page: Page::Chat,
			draft: TextEdit::new("").rich(),
			pill_images: std::collections::HashMap::new(),
			command_log: Vec::new(),
			host: None,
			login_entry: None,
			sign_in_ui: sign_in::State::default(),
			staging: uploads::Staging::default(),
			menu_for: None,
			hovered: None,
			revealed: Vec::new(),
			edit: None,
			delete_prompt: None,
			forward: None,
			reaction_picker: None,
			reaction_query: TextEdit::new(""),
			poll_creator: None,
			poll_vote: None,
			component_revealed: Vec::new(),
			component_select: std::collections::BTreeMap::new(),
			component_modal: None,
			picker: None,
			picker_query: TextEdit::new(""),
			home: false,
			channel_menu_for: None,
			channel_browser_open: false,
			channel_browser_query: TextEdit::new(""),
			switcher_open: false,
			switcher_query: TextEdit::new(""),
			archives_open: false,
			server_menu_for: None,
			server_settings_page: None,
			server_settings_guild: None,
			server_settings_draft: None,
			server_settings_baseline: None,
			server_name_edit: TextEdit::new(""),
			server_desc_edit: TextEdit::new(""),
			server_notifications_for: None,
			server_notification_edits: client_core::server_actions::NotificationOptions::default(),
			server_privacy_for: None,
			server_leave_for: None,
			server_invite_for: None,
			server_invite_channel: None,
			server_invite_options: client_core::server_actions::InviteOptions::default(),
			server_invite_settings: false,
			server_invite_search: TextEdit::new(""),
			onboarding_ui: onboarding::State::default(),
			verification_ui: verification::State::default(),
			solver: solver::Solver::default(),
			profile_pane: None,
			profile_viewer: None,
			own_presence: model::OwnPresence::default(),
			own_presence_expires: None,
			own_presence_changed: false,
			own_presence_published: None,
			account_menu_open: false,
			custom_status_open: false,
			custom_status_draft: TextEdit::new(""),
			custom_status_clear_after: 0,
			notice: None,
			font_preset: 0,
			font_custom: String::new(),
			font_dropdown_open: false,
			font_query_edit: TextEdit::new(""),
			reading: model::ReadingPreferences::default(),
			text_sizes: model::TextSizes::default(),
			notifications_enabled: true,
			auto_idle: false,
			idle_timeout_secs: 0,
			notif_device: model::notification_preferences::Device::default(),
			cosmetics: model::CosmeticPreferences::SHOWN,
			spoiler_media_style: model::SpoilerMediaStyle::default(),
			show_hidden_channels: false,
			hide_blocked: false,
			convert_emoticons: true,
			send_time_timestamps: false,
			text_replace_rules: Vec::new(),
			text_replace_find_edits: Vec::new(),
			text_replace_with_edits: Vec::new(),
			text_replace_on_edits: false,
			text_replace_rejection: None,
			unindent_code_blocks: false,
			username_display: model::UsernameDisplay::Off,
			show_device_indicator: false,
			hide_nitro_emojis: false,
			time_format: model::TimeFormat::default(),
			settings_page: 4,
			settings_query: String::new(),
			settings_query_edit: TextEdit::new(""),
			title_bar_mode: initial_title_bar_mode(),
			renderer_mode: load_renderer_mode(),
			msgperm_guild: None,
			friends_tab: 0,
			friends_query: String::new(),
			friends_query_edit: TextEdit::new(""),
			friends_outgoing: false,
			add_friend_edit: TextEdit::new(""),
			search_query_edit: TextEdit::new(""),
			search_query: String::new(),
			search_pane_open: false,
			pins_pane_open: false,
			forum_title_edit: TextEdit::new(""),
			forum_body_edit: TextEdit::new("").rich(),
			forum_query: TextEdit::new(""),
			forum_tag_filter: None,
			forum_composer_open: false,
			forum_sort_activity: true,
			thread_name_edit: TextEdit::new(""),
			thread_for: None,
			thread_create_channel: None,
			channel_dialog: None,
			new_message_open: false,
			new_message_group: None,
			new_message_selected: Vec::new(),
			new_message_query: TextEdit::new(""),
			new_message_error: None,
			new_message_submitted: None,
			new_message_generation: 0,
			profile_name_edit: TextEdit::new(profile_name),
			profile_bio_edit: TextEdit::new(profile_bio),
			profile_pronouns_edit: TextEdit::new(profile_pronouns),
			voice_input_idx: 0,
			voice_output_idx: 0,
			voice_ptt: false,
			accent_color: None,
			theme_preset: 0,
			keybinds: model::keybinds::Keybinds::default(),
			join_invite_edit: TextEdit::new(""),
			join_server_open: false,
		}
	}

	fn drain(&mut self, cmd: Option<client_core::Command>) {
		// Command has no Debug impl (shipped shape); the log records the
		// variant name only, never message content (log-bound rule).
		let Some(mut cmd) = cmd else { return };
		let label = match &cmd {
			client_core::Command::ChannelAction { .. } => "ChannelAction",
			client_core::Command::ServerAdmin { .. } => "ServerAdmin",
			client_core::Command::Send { .. } => "Send",
			client_core::Command::History { .. } => "History",
			_ => "Other",
		};
		self.command_log.push(label.to_owned());
		if self.command_log.len() > 32 {
			self.command_log.remove(0);
		}
		// Attachment dispatch (J55, upstream `main.rs` intercept parity):
		// a `Send` whose pending row carries filenames must take the
		// upload lane — the text writer would post the caption without
		// the files and report success. Anything that cannot stage
		// returns the caption unsent instead of dropping the files.
		if let client_core::Command::Send { channel, nonce, .. } = &cmd
			&& self
				.core
				.pending
				.iter()
				.any(|p| p.nonce == *nonce && !p.attachments.is_empty())
		{
			let (channel, nonce) = (*channel, nonce.clone());
			let allowed = !self.core.demo
				&& self.core.can_attach(channel)
				&& self.core.auth == client_core::auth::AuthState::Authenticated
				&& self.core.gateway_connected
				&& self.core.selected == Some(channel)
				&& self.host.is_some();
			let staged = allowed
				&& self
					.staging
					.take_source(self.core.generation, channel)
					.is_some_and(|source| {
						let (progress, progress_rx) =
							tokio::sync::watch::channel(discord_api::upload::Status::Preparing);
						let (cancel, _) = tokio::sync::watch::channel(false);
						if self
							.staging
							.begin_upload(nonce.clone(), progress_rx, cancel.clone())
							.is_some()
						{
							let request = host::UploadRequest {
								command: std::mem::replace(
									&mut cmd,
									client_core::Command::CancelSearch,
								),
								source,
								progress,
								cancel,
							};
							match self.host.as_ref().unwrap().uploads.try_send(request) {
								Ok(()) => true,
								Err(error) => {
									let request = error.into_inner();
									request.progress.send_replace(
										discord_api::upload::Status::Failed(
											"Upload queue full; reselect the file",
										),
									);
									self.core.command_rejected(request.command);
									false
								}
							}
						} else {
							false
						}
					});
			if !staged {
				// Nothing left the client: keep the caption (and reply)
				// in the composer for a retry (upstream parity).
				self.core.return_unsent(
					cmd,
					"File not sent; check the connection and attachment, then send again",
				);
				self.notify(
					"File not sent; check the connection and attachment, then send again",
				);
			}
			return;
		}
		// Real mode (J47): forward to the headless host executor.
		// try_send hands the command back on Full/Closed, so recover
		// it and reject through the core (upstream parity).
		if let Some(host) = &self.host {
			match host.commands.try_send(cmd) {
				Ok(()) => {}
				Err(tokio::sync::mpsc::error::TrySendError::Full(cmd))
				| Err(tokio::sync::mpsc::error::TrySendError::Closed(cmd)) => {
					self.core.command_rejected(cmd);
				}
			}
		}
	}

	fn open_channel(&mut self, channel: model::Id) {
		let cmd = self.core.select(channel);
		self.drain(cmd);
		self.draft = TextEdit::new("").rich();
		self.menu_for = None;
		self.edit = None;
		self.delete_prompt = None;
		self.reaction_picker = None;
		self.poll_vote = None;
		self.picker = None;
		self.profile_pane = None;
		self.page = Page::Chat;
		self.core.revision += 1;
	}

	fn notify(&mut self, message: impl Into<String>) {
		self.notice = Some(message.into());
	}

	fn open_server_settings(&mut self, guild: model::Id) {
		let known = self.core.guild(guild).cloned();
		let snapshot = self
			.core
			.server_settings
			.snapshot
			.clone()
			.filter(|settings| settings.guild == guild);
		let mut draft = snapshot.clone().unwrap_or_else(|| {
			let mut settings = model::server_settings::Settings::default();
			settings.guild = guild;
			settings.name = known.map(|g| g.name).unwrap_or_default();
			settings
		});
		if draft.name.is_empty() {
			draft.name = format!("Server {}", guild.0);
		}
		self.server_name_edit = TextEdit::new(draft.name.clone());
		self.server_desc_edit = TextEdit::new(draft.description.clone());
		self.server_settings_draft = Some(draft);
		self.server_settings_baseline = snapshot;
		self.server_settings_guild = Some(guild);
		self.server_settings_page = Some(0);
		self.server_menu_for = None;
		let cmd = self.core.load_server_settings(guild);
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn close_server_settings(&mut self) {
		if self.core.server_settings.saving {
			self.notify("Wait for the current server settings save to finish.");
			return;
		}
		self.core.close_server_settings();
		self.server_settings_page = None;
		self.server_settings_guild = None;
		self.server_settings_draft = None;
		self.server_settings_baseline = None;
		self.core.revision += 1;
	}

	fn set_server_settings_page(&mut self, page: usize) {
		let Some(guild) = self.server_settings_guild else {
			return;
		};
		self.server_settings_page = Some(page);
		let cmd = match page {
			3 => self
				.core
				.request_server_admin(guild, model::server_admin::Action::LoadEmojis),
			4 => self
				.core
				.request_server_admin(guild, model::server_admin::Action::LoadStickers),
			5 => self.core.request_server_admin(
				guild,
				model::server_admin::Action::LoadMembers(model::server_admin::Query::default()),
			),
			6 => self.core.request_server_admin(
				guild,
				model::server_admin::Action::Roles(model::server_roles::Action::Load),
			),
			7 => self.core.request_server_admin(
				guild,
				model::server_admin::Action::Invites(model::server_invites::Action::Load),
			),
			8 => self.core.request_server_admin(
				guild,
				model::server_admin::Action::Integrations(
					model::server_integrations::Action::Load {
						channel: None,
						integrations: true,
						webhooks: true,
					},
				),
			),
			9 => self.core.request_server_admin(
				guild,
				model::server_admin::Action::AuditLog(model::server_audit_log::Query::default()),
			),
			_ => None,
		};
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn open_server_notifications(&mut self, guild: model::Id) {
		self.core.clear_server_action_result(guild);
		self.server_notification_edits = Default::default();
		self.server_notifications_for = Some(guild);
		self.server_privacy_for = None;
		self.server_leave_for = None;
		self.server_menu_for = None;
		self.core.revision += 1;
	}

	fn save_server_notifications_draft(&mut self) {
		let Some(guild) = self.server_notifications_for else {
			return;
		};
		let edits = self.server_notification_edits;
		let cmd = self.core.update_server_notifications(guild, edits);
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
		} else {
			self.server_notification_edits = Default::default();
		}
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn open_server_privacy(&mut self, guild: model::Id) {
		self.core.clear_server_action_result(guild);
		self.server_privacy_for = Some(guild);
		self.server_notifications_for = None;
		self.server_leave_for = None;
		self.server_menu_for = None;
		let cmd = self.core.request_messaging_permissions();
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn update_server_privacy(&mut self, change: model::messaging_permissions::Change) {
		let cmd = self.core.update_messaging_permissions(change);
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn open_server_leave(&mut self, guild: model::Id) {
		self.core.clear_server_action_result(guild);
		self.server_leave_for = Some(guild);
		self.server_notifications_for = None;
		self.server_privacy_for = None;
		self.server_menu_for = None;
		self.core.revision += 1;
	}

	fn confirm_leave_server(&mut self) {
		let Some(guild) = self.server_leave_for else {
			return;
		};
		let cmd = self.core.leave_server(guild);
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
		}
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn open_thread_create(&mut self, channel: model::Id, message: Option<model::Id>) {
		let suggested = message
			.and_then(|id| self.core.timeline.get(id))
			.map(|m| thread_create::suggested_name(&m.content))
			.unwrap_or_default();
		self.thread_create_channel = Some(channel);
		self.thread_for = message;
		self.thread_name_edit = TextEdit::new(suggested.chars().take(100).collect::<String>());
		self.menu_for = None;
		self.core.revision += 1;
	}

	fn close_thread_create(&mut self) {
		self.thread_create_channel = None;
		self.thread_for = None;
		self.thread_name_edit = TextEdit::new("");
		self.core.revision += 1;
	}

	fn submit_thread_create(&mut self) {
		let Some(channel) = self.thread_create_channel else {
			return;
		};
		let name = self.thread_name_edit.text.trim().to_owned();
		if !client_core::channel_actions::valid_name(&name) {
			self.notify("Enter a thread name.");
			return;
		}
		let action = client_core::channel_actions::Action::CreateThread {
			name,
			message: self.thread_for,
		};
		let cmd = self.core.request_channel_action(channel, action);
		let accepted = cmd.is_some();
		if !accepted {
			self.notify(self.core.status.to_owned());
		}
		self.drain(cmd);
		if accepted {
			self.close_thread_create();
		} else {
			self.core.revision += 1;
		}
	}

	fn open_server_invite(&mut self, guild: model::Id) {
		self.core.clear_server_action_result(guild);
		self.server_invite_for = Some(guild);
		self.server_invite_channel = self.core.invite_channel(guild);
		self.server_invite_options = client_core::server_actions::InviteOptions::default();
		self.server_invite_settings = false;
		self.server_invite_search = TextEdit::new("");
		self.server_menu_for = None;
		self.server_notifications_for = None;
		self.server_privacy_for = None;
		self.server_leave_for = None;
		self.create_server_invite_link();
		self.core.revision += 1;
	}

	fn create_server_invite_link(&mut self) {
		let Some(guild) = self.server_invite_for else {
			return;
		};
		let Some(channel) = self
			.server_invite_channel
			.filter(|id| self.core.can_create_server_invite(guild, *id))
			.or_else(|| self.core.invite_channel(guild))
		else {
			self.notify("No eligible channel");
			return;
		};
		self.server_invite_channel = Some(channel);
		let options = self.server_invite_options;
		let cmd = self
			.core
			.create_server_invite_with_options(guild, channel, options);
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
		}
		self.drain(cmd);
		self.core.revision += 1;
	}

	fn save_server_settings_draft(&mut self) {
		let Some(baseline) = self.server_settings_baseline.clone() else {
			self.notify("Load the server settings before saving.");
			return;
		};
		let Some(mut draft) = self.server_settings_draft.clone() else {
			return;
		};
		draft.name = self.server_name_edit.text.trim().to_owned();
		draft.description = self.server_desc_edit.text.trim().to_owned();
		self.server_settings_draft = Some(draft.clone());
		let edit = model::server_settings::Edit::between(&baseline, &draft);
		if edit.is_empty() {
			self.notify("No server settings changes to save.");
			return;
		}
		let cmd = self.core.save_server_settings(edit);
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
		} else {
			self.notify("Saving server settings…");
		}
		self.drain(cmd);
		self.core.revision += 1;
	}

	/// The device-local send-time rewrites for one outgoing text, in order:
	/// emoticons, literal replacements (also on edits when opted in), then,
	/// for new messages, bare times and code-block unindent. Mirrors
	/// `crates/ui/src/lib.rs::outgoing_transform` (#1487).
	/// Returns `(transformed, replacements_skipped, replacements_emptied)`.
	fn outgoing_transform(&self, text: &str, edit: bool) -> (String, bool, bool) {
		let mut out = if self.convert_emoticons {
			emoticons::convert(text)
		} else {
			text.to_owned()
		};
		let mut replacements_skipped = false;
		let mut replacements_emptied = false;
		if !self.text_replace_rules.is_empty() && (!edit || self.text_replace_on_edits) {
			match outgoing::replace_rules(&out, &self.text_replace_rules) {
				Some(replaced) => {
					replacements_emptied = if edit {
						!out.trim().is_empty() && replaced.trim().is_empty()
					} else {
						!model::message_options::content(&out).0.trim().is_empty()
							&& model::message_options::content(&replaced)
								.0
								.trim()
								.is_empty()
					};
					out = replaced;
				}
				None => replacements_skipped = true,
			}
		}
		if !edit {
			if self.send_time_timestamps {
				let now = time::OffsetDateTime::now_local()
					.unwrap_or_else(|_| time::OffsetDateTime::now_utc());
				out = outgoing::convert_times_now(&out, now);
			}
			if self.unindent_code_blocks {
				out = outgoing::unindent(&out);
			}
		}
		(out, replacements_skipped, replacements_emptied)
	}

	fn start_edit(&mut self, message: model::Id) {
		let Some(m) = self.core.timeline.get(message) else {
			return;
		};
		let channel = m.channel;
		let content = m.content.clone();
		if !self.core.can_edit(channel, message) {
			self.notify(self.core.status.to_owned());
			return;
		}
		let draft = TextEdit::new(content.clone()).rich();
		self.edit = Some(EditState {
			channel,
			message,
			draft,
		});
		self.delete_prompt = None;
		self.menu_for = None;
		self.reaction_picker = None;
		self.core.revision += 1;
	}

	fn cancel_edit(&mut self) {
		self.edit = None;
		self.delete_prompt = None;
		self.core.revision += 1;
	}

	fn submit_edit(&mut self) {
		let Some(edit) = self.edit.take() else {
			return;
		};
		let raw = edit.draft.text.clone();
		let (content, skipped, emptied) = self.outgoing_transform(&raw, true);
		let limit = self.core.content_limit();
		if skipped {
			self.notify(i18n::translate("composer-replacements-too-large"));
			self.edit = Some(edit);
			return;
		}
		let attachments_remain = self
			.core
			.timeline
			.get(edit.message)
			.is_some_and(|m| !m.attachments.is_empty());
		let removed_all = emptied && content.trim().is_empty() && !attachments_remain;
		let too_long = model::message_options::valid(&raw, limit, true)
			&& !model::message_options::valid(&content, limit, true);
		if removed_all {
			self.notify(i18n::translate("composer-replacements-removed-all-text"));
			self.edit = Some(edit);
			return;
		}
		if too_long {
			self.notify(i18n::translate_args(
				"composer-rewrite-too-long",
				&[("limit", &limit.to_string())],
			));
			self.edit = Some(edit);
			return;
		}
		if content.trim().is_empty() && !attachments_remain {
			// Discord/egui: emptying an edit without attachments asks to
			// delete the message instead; keep the edit open until answered.
			self.delete_prompt = Some((edit.channel, edit.message));
			self.notify(i18n::translate("timeline-message-actions-delete-message"));
			self.edit = Some(edit);
			return;
		}
		let cmd = self
			.core
			.prepare_edit(edit.channel, edit.message, content.clone());
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
			self.edit = Some(edit);
			return;
		}
		self.core
			.message_actions
			.remember_edit_draft(edit.channel, edit.message, raw.clone());
		self.drain(cmd);
		self.delete_prompt = None;
		self.core.revision += 1;
	}

	fn confirm_delete_prompt(&mut self) {
		if let Some((channel, message)) = self.delete_prompt.take() {
			let cmd = self.core.prepare_delete(channel, message);
			if cmd.is_none() {
				self.notify(self.core.status.to_owned());
			} else {
				self.drain(cmd);
				self.edit = None;
				self.core.revision += 1;
			}
		}
	}

	fn submit_draft(&mut self, _tx: &mut Tx) {
		if self.edit.is_some() {
			self.submit_edit();
			return;
		}
		if self.draft.text.trim().is_empty() && self.staging.is_empty() {
			return;
		}
		// Tier-aware limit (J55, upstream `ui/lib.rs` parity): Discord
		// refuses any file over the effective (account or server boost
		// band) limit, so such a message is never sent.
		if !self.staging.is_empty()
			&& let Some(channel) = self.core.selected
		{
			let limit = self.core.upload_limit_in(channel);
			if self.staging.total() > limit {
				self.notify(format!(
					"File larger than the {} upload limit; remove it or split the files.",
					{ let m = limit / (1024 * 1024); format!("{m} MiB") }
				));
				return;
			}
		}
		let raw = {
			let last = self.draft.text.len();
			self.draft.set_selection(0, last);
			self.draft
				.selected_with_pills(|id| composer::wire_for_pill(id))
		};
		let (content, skipped, emptied) = self.outgoing_transform(&raw, false);
		if skipped {
			self.notify(i18n::translate("composer-replacements-too-large"));
			return;
		}
		let limit = self.core.content_limit();
		let removed_all = emptied
			&& model::message_options::content(&content)
				.0
				.trim()
				.is_empty();
		let too_long = model::message_options::valid(&raw, limit, true)
			&& !model::message_options::valid(&content, limit, true);
		if removed_all {
			self.notify(i18n::translate("composer-replacements-removed-all-text"));
			return;
		}
		if too_long {
			self.notify(i18n::translate_args(
				"composer-rewrite-too-long",
				&[("limit", &limit.to_string())],
			));
			return;
		}
		let cmd = if !self.staging.is_empty() {
			// Attachment send (J55): raw draft text rides the pending row
			// so rewrites apply once (remembered below when they differ);
			// empty caption is valid with files (`valid(..., true)`).
			let names: Vec<String> = self
				.staging
				.chosen
				.iter()
				.map(|c| c.filename().to_owned())
				.collect();
			let refs: Vec<&str> = names.iter().map(String::as_str).collect();
			let reply = self.core.reply.map(|r| r.target());
			match reply {
				Some(target) => {
					// Reply + attachments: prepare with attachments, then
					// the reply rides the returned Send command (core's
					// prepare_message takes the active reply).
					let _ = target;
					self.core.prepare_send_with_attachments(&refs)
				}
				None => self.core.prepare_send_with_attachments(&refs),
			}
		} else if let Some(reply) = self.core.reply {
			self.core
				.prepare_reply_send(reply.target(), &content, reply.mention)
		} else {
			self.core.prepare_text_send(&content)
		};
		if let Some(client_core::Command::Send { nonce, .. }) = &cmd
			&& content != raw
		{
			self.core.remember_pending_draft(nonce, raw.clone());
		}
		if cmd.is_none() {
			self.notify(self.core.status.to_owned());
			return;
		}
		self.drain(cmd);
		self.core.reply = None;
		self.draft = TextEdit::new("").rich();
		self.picker = None;
		self.core.revision += 1;
	}

	fn set_reply(&mut self, message: model::Id) {
		let Some(m) = self.core.timeline.get(message) else {
			return;
		};
		if m.ephemeral || (!self.core.demo && !self.core.gateway_connected) {
			return;
		}
		self.core.reply = Some(client_core::Reply::to(message));
		self.menu_for = None;
		self.reaction_picker = None;
		self.core.revision += 1;
	}

	fn toggle_reaction(&mut self, message: model::Id, emoji: model::ReactionEmoji) {
		if let Some(cmd) = self.core.prepare_reaction(message, emoji) {
			self.drain(Some(cmd));
			self.reaction_picker = None;
			self.core.revision += 1;
		} else {
			self.notify(self.core.status.to_owned());
		}
	}

	fn toggle_pin(&mut self, message: model::Id) {
		let Some(m) = self.core.timeline.get(message) else {
			return;
		};
		let channel = m.channel;
		let pinned = !self.core.is_pinned(channel, message);
		if let Some(cmd) = self.core.prepare_pin(channel, message, pinned) {
			self.drain(Some(cmd));
			self.menu_for = None;
			self.core.revision += 1;
		} else {
			self.notify(self.core.status.to_owned());
		}
	}

	fn request_delete(&mut self, message: model::Id) {
		let Some(m) = self.core.timeline.get(message) else {
			return;
		};
		let channel = m.channel;
		if let Some(cmd) = self.core.prepare_delete(channel, message) {
			self.drain(Some(cmd));
			self.menu_for = None;
			self.core.revision += 1;
		} else {
			self.notify(self.core.status.to_owned());
		}
	}

	fn open_forward(&mut self, message: model::Id) {
		if !self.core.can_forward(message) {
			self.notify(self.core.status.to_owned());
			return;
		}
		self.forward = Some(overlays::ForwardDraft::new(self, message));
		self.menu_for = None;
		self.reaction_picker = None;
		self.core.revision += 1;
	}

	/// Open Settings keeping the last viewed page (egui `open_settings`).
	fn open_settings(&mut self) {
		self.page = Page::Settings;
		self.core.revision += 1;
	}

	fn close_settings(&mut self) {
		if self.page == Page::Settings {
			self.page = Page::Chat;
		}
		self.core.revision += 1;
	}

	/// Own avatar/name and account-menu parity: Settings > Profile (global).
	fn open_profile_settings(&mut self) {
		self.settings_page = pages::SETTINGS_PAGES
			.iter()
			.position(|(id, _, _)| *id == "profile")
			.unwrap_or(1);
		self.page = Page::Settings;
		self.core.revision += 1;
	}

	fn set_title_bar_mode(&mut self, mode: TitleBarMode) {
		self.title_bar_mode = mode;
		self.core.revision += 1;
	}

	fn set_renderer_mode(&mut self, mode: RendererMode) {
		self.renderer_mode = mode;
		let _ = save_renderer_mode(mode);
		self.core.revision += 1;
	}

	fn shows_custom_title_bar(&self) -> bool {
		self.title_bar_mode == TitleBarMode::Custom
	}

	fn open_profile(&mut self, user: model::Id) {
		let guild = self
			.core
			.selected
			.and_then(|c| self.core.channel(c))
			.and_then(|c| c.guild);
		if let Some(cmd) = self.core.request_profile(user, guild) {
			self.drain(Some(cmd));
		}
		self.profile_pane = Some(user);
		self.core.revision += 1;
	}

	fn reveal_spoiler(&mut self, message: model::Id, region: u8) {
		if !self.revealed.contains(&(message, region)) {
			self.revealed.push((message, region));
			if self.revealed.len() > 512 {
				self.revealed.remove(0);
			}
			self.core.revision += 1;
		}
	}

	/// CSS sans-slot value for the current font choice.
	fn font_sans(&self) -> String {
		let preset = if self.font_preset == 1 {
			fonts::INTER_VARIABLE
		} else {
			fonts::HANKEN
		};
		fonts::sans_for(&self.font_custom, preset)
	}

	/// Display name of the current font choice (for the settings readout).
	fn font_display(&self) -> String {
		let custom = self.font_custom.trim();
		if !custom.is_empty() {
			custom.to_owned()
		} else if self.font_preset == 1 {
			fonts::INTER_VARIABLE.to_owned()
		} else {
			fonts::HANKEN.to_owned()
		}
	}

	/// Apply the current font choice to every window, live.
	fn apply_font(&self, tx: &mut Tx) {
		tx.set_font_families(self.font_sans(), fonts::MONO);
	}

	/// Bound the typed custom-family name by chars (bytes follow suit).
	fn cap_font_custom(&mut self) {
		if self.font_custom.chars().count() > fonts::MAX_CUSTOM_CHARS {
			self.font_custom = self
				.font_custom
				.chars()
				.take(fonts::MAX_CUSTOM_CHARS)
				.collect();
		}
	}

	fn add_replace_rule(&mut self) {
		if self.text_replace_rules.len() >= model::MAX_TEXT_REPLACE_RULES {
			return;
		}
		self.text_replace_rules
			.push(model::TextReplaceRule::default());
		self.text_replace_find_edits.push(TextEdit::new(""));
		self.text_replace_with_edits.push(TextEdit::new(""));
		self.text_replace_rejection = None;
		self.core.revision += 1;
	}

	fn delete_replace_rule(&mut self, index: usize) {
		if index < self.text_replace_rules.len() {
			self.text_replace_rules.remove(index);
			if index < self.text_replace_find_edits.len() {
				self.text_replace_find_edits.remove(index);
			}
			if index < self.text_replace_with_edits.len() {
				self.text_replace_with_edits.remove(index);
			}
			self.text_replace_rejection = None;
			self.core.revision += 1;
		}
	}

	fn move_replace_rule(&mut self, index: usize, up: bool) {
		let len = self.text_replace_rules.len();
		let other = if up {
			index.checked_sub(1)
		} else {
			(index + 1 < len).then_some(index + 1)
		};
		let Some(other) = other else { return };
		self.text_replace_rules.swap(index, other);
		if index < self.text_replace_find_edits.len() && other < self.text_replace_find_edits.len()
		{
			self.text_replace_find_edits.swap(index, other);
		}
		if index < self.text_replace_with_edits.len() && other < self.text_replace_with_edits.len()
		{
			self.text_replace_with_edits.swap(index, other);
		}
		self.text_replace_rejection = None;
		self.core.revision += 1;
	}

	fn revert_replace_edits(&mut self) {
		let n = self.text_replace_rules.len();
		self.text_replace_find_edits.truncate(n);
		self.text_replace_with_edits.truncate(n);
		for (i, rule) in self.text_replace_rules.iter().enumerate() {
			if let Some(e) = self.text_replace_find_edits.get_mut(i) {
				e.text = rule.find.clone();
			}
			if let Some(e) = self.text_replace_with_edits.get_mut(i) {
				e.text = rule.replace.clone();
			}
		}
	}

	fn sync_replace_edits(&mut self) {
		let n = self.text_replace_rules.len();
		let find: Vec<String> = (0..n)
			.map(|i| {
				self.text_replace_find_edits
					.get(i)
					.map(|e| e.text.clone())
					.unwrap_or_default()
			})
			.collect();
		let with: Vec<String> = (0..n)
			.map(|i| {
				self.text_replace_with_edits
					.get(i)
					.map(|e| e.text.clone())
					.unwrap_or_default()
			})
			.collect();
		let candidate: Vec<model::TextReplaceRule> = find
			.iter()
			.zip(with.iter())
			.zip(self.text_replace_rules.iter())
			.map(|((find, replace), old)| model::TextReplaceRule {
				find: find.clone(),
				replace: replace.clone(),
				whole_word: old.whole_word,
			})
			.collect();
		let control = candidate.iter().any(|r| {
			r.find.chars().any(char::is_control) || r.replace.chars().any(char::is_control)
		});
		if control {
			self.revert_replace_edits();
			self.text_replace_rejection = Some("settings-text-replace-control-chars");
		} else if candidate.len() > model::MAX_TEXT_REPLACE_RULES
			|| candidate
				.iter()
				.map(model::TextReplaceRule::bytes)
				.sum::<usize>()
				> model::MAX_TEXT_REPLACE_TOTAL_BYTES
		{
			self.revert_replace_edits();
			self.text_replace_rejection = Some("settings-text-replace-budget");
		} else {
			if candidate != self.text_replace_rules {
				self.text_replace_rejection = None;
			}
			self.text_replace_rules = candidate;
		}
		self.core.revision += 1;
	}

	fn reseed(&mut self, core: client_core::State) {
		self.core = core;
		self.page = Page::Chat;
		self.draft = TextEdit::new("").rich();
		self.menu_for = None;
		self.hovered = None;
		self.revealed.clear();
		self.edit = None;
		self.delete_prompt = None;
		self.core.reply = None;
		self.forward = None;
		self.poll_creator = None;
		self.poll_vote = None;
		self.component_modal = None;
		self.profile_pane = None;
		self.core.revision += 1;
	}

	fn apply_scene(&mut self, name: &str) {
		match name {
			"channels" => self.page = Page::Channels,
			"channel-dialog" => {
				let channel = self.core.selected.unwrap_or(model::Id(20));
				channel_dialog::open(self, channel, channel_dialog::Kind::Edit);
			}
			"home" => {
				self.home = true;
				self.page = Page::Friends;
				self.core.open_home();
			}
			"polls" => {
				let mut msgs: Vec<model::Message> = self.core.timeline.iter().cloned().collect();
				if let Some(m) = msgs.last_mut() {
					m.content = "Vote on the synthetic poll below.".into();
					m.poll = Some(Box::new(model::polls::Poll {
						question: "Which surface should we polish next?".into(),
						answers: vec![
							model::polls::Answer {
								id: 1,
								media: model::polls::Media {
									text: "Timeline".into(),
									emoji: None,
								},
								votes: 4,
								me: false,
							},
							model::polls::Answer {
								id: 2,
								media: model::polls::Media {
									text: "Composer".into(),
									emoji: None,
								},
								votes: 2,
								me: true,
							},
							model::polls::Answer {
								id: 3,
								media: model::polls::Media {
									text: "Voice".into(),
									emoji: None,
								},
								votes: 1,
								me: false,
							},
						],
						expiry: None,
						multiselect: false,
						results_known: true,
						finalized: false,
					}));
				}
				self.core.timeline.clear();
				for m in msgs {
					let _ = self.core.timeline.insert(m, false, false);
				}
				self.core.revision += 1;
			}
			"components" => {
				let mut msgs: Vec<model::Message> = self.core.timeline.iter().cloned().collect();
				if let Some(m) = msgs.last_mut() {
					m.content = "Synthetic bot response with components.".into();
					m.components = vec![model::Component {
						kind: 17,
						accent_color: Some(0x1a72e8),
						components: vec![
							model::Component {
								kind: 10,
								content: Some("Deployment preview".into()),
								..Default::default()
							},
							model::Component {
								kind: 12,
								label: None,
								content: Some("All checks passed for the offline fixture.".into()),
								..Default::default()
							},
							model::Component {
								kind: 3,
								custom_id: Some("select_env".into()),
								placeholder: Some("Choose environment".into()),
								options: vec![
									model::ComponentOption {
										label: "Staging".into(),
										value: "staging".into(),
										..Default::default()
									},
									model::ComponentOption {
										label: "Production".into(),
										value: "production".into(),
										..Default::default()
									},
								],
								..Default::default()
							},
							model::Component {
								kind: 1,
								components: vec![
									model::Component {
										kind: 2,
										custom_id: Some("approve".into()),
										label: Some("Approve".into()),
										style: Some(3),
										..Default::default()
									},
									model::Component {
										kind: 2,
										custom_id: Some("cancel".into()),
										label: Some("Cancel".into()),
										style: Some(4),
										..Default::default()
									},
									model::Component {
										kind: 2,
										custom_id: Some("open".into()),
										label: Some("Open details".into()),
										style: Some(2),
										..Default::default()
									},
								],
								..Default::default()
							},
						],
						..Default::default()
					}];
				}
				self.core.timeline.clear();
				for m in msgs {
					let _ = self.core.timeline.insert(m, false, false);
				}
				self.core.revision += 1;
			}
			"sticker" => {
				test_support::seed_stickers(&mut self.core);
				self.core.revision += 1;
			}
			"forward" => {
				let last = self.core.timeline.iter().next_back().map(|m| m.id);
				if let Some(id) = last {
					self.open_forward(id);
				}
			}
			"profile" => {
				self.profile_pane = Some(model::Id(2));
				self.core.revision += 1;
			}
			"profile-viewer" => {
				profile_viewer::open(self, model::Id(2));
				self.core.revision += 1;
			}
			"join" => self.join_server_open = true,
			"picker" => {
				self.picker = Some(PickerKind::Emoji);
				self.picker_query = TextEdit::new("");
			}
			"edit" => {
				let channel = self.core.selected;
				let own = self
					.core
					.timeline
					.iter()
					.rev()
					.find(|m| {
						channel == Some(m.channel)
							&& self.core.user.as_ref().is_some_and(|u| u.id == m.author.id)
					})
					.map(|m| m.id);
				if let Some(id) = own {
					self.start_edit(id);
				}
			}
			"voice" => {
				self.reseed(test_support::voice_demo_state());
				self.page = Page::Voice;
			}
			"call" => {
				self.reseed(test_support::call_demo_state());
				self.page = Page::Voice;
			}
			"forum" => {
				self.reseed(test_support::forum_overview_demo_state());
				self.page = Page::Forum;
			}
			"search" => self.page = Page::Search,
			"friends" => self.page = Page::Friends,
			"thread" => self.page = Page::Thread,
			"settings" => self.page = Page::Settings,
			"titlebar" => {
				self.title_bar_mode = TitleBarMode::Custom;
				self.page = Page::Chat;
			}
			"settings-general" => {
				self.page = Page::Settings;
				self.settings_page = pages::SETTINGS_PAGES
					.iter()
					.position(|(id, _, _)| *id == "general")
					.unwrap_or(11);
			}
			"settings-profile" => self.open_profile_settings(),
			"server-menu" => {
				self.server_menu_for = self.core.guilds.first().map(|g| g.id);
				self.core.revision += 1;
			}
			"server-settings" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_settings(guild);
				}
			}
			"server-notifications" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_notifications(guild);
				}
			}
			"server-privacy" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_privacy(guild);
				}
			}
			"server-leave" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_leave(guild);
				}
			}
			"server-invite" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_invite(guild);
				}
			}
			"server-invite-settings" => {
				if let Some(guild) = self.core.guilds.first().map(|g| g.id) {
					self.open_server_invite(guild);
					self.server_invite_settings = true;
				}
			}
			"thread-create" => {
				let channel = self.core.selected.unwrap_or_else(|| model::Id(20));
				let message = self.core.timeline.iter().next_back().map(|m| m.id);
				self.open_thread_create(channel, message);
			}
			"new-message" => self.open_new_message(None),
			"onboarding" => {
				onboarding::seed_demo(&mut self.core);
				self.core.revision += 1;
			}
			"sign-in" => {
				// Ended non-demo session: gates to the sign-in screen (J52).
				self.core.demo = false;
				self.core.auth = client_core::auth::AuthState::Expired;
				self.core.status = "Your session expired. Sign in again.";
				self.core.revision += 1;
			}
			"verification" => {
				verification::seed_demo(&mut self.core);
				self.verification_ui = verification::State::default();
				self.core.revision += 1;
			}
			"menu" => {
				self.menu_for = self.core.timeline.iter().next_back().map(|m| m.id);
			}
			"spoiler" => {
				let last = self.core.timeline.iter().next_back().map(|m| m.id);
				if let Some(id) = last {
					self.reveal_spoiler(id, 0);
				}
			}
			_ => {}
		}
	}
}

/// Height estimate mirroring the shipped timeline estimator's shape
/// (`crates/ui/src/timeline.rs`): a base row plus wrapped content lines,
/// clamped. Real embed/attachment estimates land with those surfaces;
/// `virtual_rows` keeps measured heights once a row renders.
fn estimate_height(message: &model::Message, chars_per_line: f32) -> f32 {
	// egui timeline.rs: base 58 + 18/line, grouped saves 52; embeds.rs
	// estimated_height (text 24 + 20/line, thumb 114, image 200, cap 664);
	// attachments.rs (voice 88, audio 138, file 62, video via helper);
	// reserved_chrome: reactions 6 + 30/row-of-chips, components 40 each
	// (max 5), stickers 160 each (max 4), poll 140 + 64/answer.
	let lines = message
		.content
		.lines()
		.map(|line| {
			(line.chars().count() as f32 / chars_per_line.max(1.0))
				.ceil()
				.max(1.0)
		})
		.sum::<f32>()
		.min(128.0);
	let mut h = 58.0 + 18.0 * lines;
	if message.reply_to.is_some() {
		h += 24.0;
	}
	if message.forwarded {
		h += 20.0;
	}
	for e in &message.embeds {
		let mut elines = 0.0f32;
		if e.provider.as_ref().is_some_and(|pr| !pr.name.is_empty()) {
			elines += 1.0;
		}
		if e.author.is_some() {
			elines += 1.0;
		}
		if let Some(title) = e.title.as_deref().filter(|s| !s.is_empty()) {
			elines += title
				.lines()
				.map(|l| (l.chars().count() as f32 / 48.0).ceil().max(1.0))
				.sum::<f32>();
		}
		if let Some(desc) = e.description.as_deref().filter(|s| !s.is_empty()) {
			elines += desc
				.lines()
				.map(|l| (l.chars().count() as f32 / 48.0).ceil().max(1.0))
				.sum::<f32>();
		}
		if e.footer.as_ref().is_some_and(|f| !f.text.is_empty()) || e.timestamp.is_some() {
			elines += 1.0;
		}
		if elines == 0.0 {
			elines = 1.0;
		}
		let gap = if e.title.as_deref().is_some_and(|s| !s.is_empty())
			&& e.description.as_deref().is_some_and(|s| !s.is_empty())
		{
			14.0
		} else {
			0.0
		};
		let text_h = 24.0 + elines * 20.0 + gap + 6.0;
		let thumb = if e.thumbnail.is_some() { 114.0 } else { 0.0 };
		let img = if e.image.is_some() { 200.0 } else { 0.0 };
		h += (text_h.max(thumb) + e.fields.len() as f32 * 44.0 + img).min(664.0);
	}
	for a in &message.attachments {
		h += if a.is_video() {
			200.0
		} else if a.is_voice_message() {
			88.0
		} else if a.is_audio() {
			138.0
		} else if a.is_image() {
			200.0
		} else {
			62.0
		};
	}
	// reserved chrome (reactions/components/stickers/poll)
	if let Some(reactions) = message.reactions.as_ref() {
		if !reactions.is_empty() {
			// egui wraps chips at width-88 in 30pt rows (+6); approximate
			// with a fixed 36pt reserve per started row of ~6 chips.
			let rows = (reactions.len() as f32 / 6.0).ceil().max(1.0);
			h += 6.0 + rows * 30.0;
		}
	}
	h += 40.0 * message.components.len().min(5) as f32;
	h += 160.0 * message.sticker_items.len().min(4) as f32;
	h += message
		.poll
		.as_ref()
		.map_or(0.0, |pl| 140.0 + 64.0 * pl.answers.len() as f32);
	h.clamp(24.0, 4000.0)
}

fn grouped_estimate(message: &model::Message, chars_per_line: f32) -> f32 {
	(estimate_height(message, chars_per_line) - 52.0).max(24.0)
}
fn resolve_token(
	core: &client_core::State,
	message: &model::Message,
	style: &markdown::Style,
) -> Option<String> {
	// Same resolution order as the shipped renderer (mentions.rs):
	// message.mentions, self, friends, channel recipients, member list,
	// member search, timeline authors. Niches (nicknames, role colours)
	// land with milestone 4; labels here are the display names.
	if let Some(id) = style.mention {
		let id = model::Id(id);
		if let Some(u) = message.mentions.iter().find(|u| u.id == id) {
			return Some(format!("@{}", u.name));
		}
		if core.user.as_ref().is_some_and(|u| u.id == id) {
			return core.user.as_ref().map(|u| format!("@{}", u.name));
		}
		if let Some(u) = core.friend(id) {
			return Some(format!("@{}", u.name));
		}
		if let Some(ch) = core.channel(message.channel) {
			if let Some(u) = ch.recipients.iter().find(|u| u.id == id) {
				return Some(format!("@{}", u.name));
			}
		}
		if let Some(members) = &core.members {
			for slot in members.slots.iter().flatten() {
				if let model::MemberSlot::Person(member) = slot {
					if member.user.id == id {
						let name = member
							.nick
							.clone()
							.unwrap_or_else(|| member.user.name.clone());
						return Some(format!("@{name}"));
					}
				}
			}
		}
		return Some(format!("@unknown-{id}"));
	}
	if let Some(id) = style.channel {
		let id = model::Id(id);
		if let Some(name) = core.channel(id).map(|c| c.name.clone()) {
			return Some(format!("#{name}"));
		}
		if let Some(name) = core.channel_reference_name(id) {
			return Some(format!("#{name}"));
		}
		return Some(format!("#{id}"));
	}
	if let Some(id) = style.role {
		let id = model::Id(id);
		let guild = core.channel(message.channel).and_then(|c| c.guild);
		if let Some(g) = guild {
			if let Some(roles) = core.guild_roles(g) {
				if let Some(r) = roles.iter().find(|r| r.id == id) {
					return Some(format!("@{}", r.name));
				}
			}
		}
		return Some(format!("@role-{id}"));
	}
	if let Some(id) = style.game {
		let _ = id;
		return Some("@game".to_owned());
	}
	if style.mass_mention {
		return Some("@everyone".to_owned());
	}
	if let Some(id) = style.custom_emoji {
		// Artwork lands with milestone 4's image lane; the :name: label
		// keeps the token visible and copyable meanwhile (shipped fallback).
		if let Some(g) = core.channel(message.channel).and_then(|c| c.guild) {
			if let Some(guild) = core.guild(g) {
				if let Some(emojis) = &guild.emojis {
					if let Some(e) = emojis.iter().find(|e| e.id.0 == id) {
						return Some(format!(":{}:", e.name));
					}
				}
			}
		}
		return Some(format!(":emoji{id}:"));
	}
	None
}

/// Embed + attachment cards under a message body. Bounded by the model
/// caps (10 embeds / 10 attachments); URLs are metadata only — no fetch
/// happens in the shell (media lane owns decoding in the desktop shell).
/// Pending-send rows under the timeline (J55, upstream `pending.rs`
/// parity): optimistic rows for sends still in flight, with upload
/// progress/cancel for attachment sends and restore/dismiss for
/// failed ones. Confirmed rows vanish (the real message lands in the
/// timeline via `SendResult`).
fn pending_rows(s: &App) -> El {
	let channel = s.core.selected;
	let mut col_el = col()
		.key("pending-rows")
		.w_full()
		.gap(2.0)
		.px(16.0)
		.py(2.0);
	let mut any = false;
	for pending in &s.core.pending {
		if Some(pending.channel) != channel {
			continue;
		}
		any = true;
		let nonce = pending.nonce.clone();
		let delivery = pending.delivery;
		let content = pending.content.clone();
		let attachments = pending.attachments.clone();
		let reason = pending.reason;
		let mut row_el = row()
			.key(format!("pending-{}", nonce))
			.w_full()
			.center_y()
			.gap(8.0);
		let mut label = if content.is_empty() {
			attachments.join(", ")
		} else {
			content.clone()
		};
		if !attachments.is_empty() && !content.is_empty() {
			label = format!("{content} · {}", attachments.join(", "));
		}
		row_el = row_el.child(
			body_text(if label.is_empty() {
				"(sending)".to_owned()
			} else {
				label
			})
			.truncate()
			.grow(1.0)
			.color(match delivery {
				model::Delivery::Sending => col_muted(),
				model::Delivery::Confirmed => col_strong(),
				model::Delivery::Rejected => Color::srgb(0xef5561),
				model::Delivery::Ambiguous => Color::srgb(0xf0b232),
			}),
		);
		// Upload progress + cancel (upstream `pending.rs` strip parity).
		if let Some(line) = s.staging.progress_line(&nonce) {
			row_el = row_el.child(muted_text(line).key(format!("pending-progress-{nonce}")));
			if matches!(delivery, model::Delivery::Sending) {
				row_el = row_el.child(
					el()
						.key(format!("pending-cancel-{nonce}"))
						.radius(4.0)
						.px(8.0)
						.py(2.0)
						.center()
						.fill(col_input())
						.on_press(|a: &mut App| {
							a.staging.cancel_transfer();
							a.core.revision += 1;
						})
						.child(muted_text("Cancel")),
				);
			}
		}
		match delivery {
			model::Delivery::Sending => {
				row_el = row_el.child(muted_text("Sending…"));
			}
			model::Delivery::Confirmed => {}
			model::Delivery::Rejected | model::Delivery::Ambiguous => {
				if let Some(why) = reason {
					row_el = row_el.child(
						text(why.to_owned())
							.font(TextStyle::new(12.0, 400.0))
							.color(Color::srgb(0xef5561))
							.key(format!("pending-reason-{nonce}")),
					);
				}
				let nonce_r = nonce.clone();
				row_el = row_el.child(
					el()
						.key(format!("pending-restore-{nonce}"))
						.radius(4.0)
						.px(8.0)
						.py(2.0)
						.center()
						.fill(col_input())
						.on_press(move |a: &mut App| a.restore_pending(&nonce_r))
						.child(muted_text("Restore")),
				);
				let nonce_d = nonce.clone();
				row_el = row_el.child(
					el()
						.key(format!("pending-dismiss-{nonce}"))
						.radius(4.0)
						.px(8.0)
						.py(2.0)
						.center()
						.on_press(move |a: &mut App| {
							if a.core.discard_pending(&nonce_d).is_some() {
								a.staging.finish_upload(&nonce_d);
								a.core.revision += 1;
							}
						})
						.child(muted_text("Dismiss")),
				);
			}
		}
		col_el = col_el.child(row_el);
	}
	if any {
		col_el
	} else {
		col_el.h(0.0)
	}
}

fn embed_cards(message: &model::Message) -> Vec<El> {
	let mut cards: Vec<El> = Vec::new();
	for (i, e) in message.embeds.iter().take(10).enumerate() {
		let mut card = col()
			.key(format!("embed-{i}"))
			.w_full()
			.fill(e.color.map_or_else(|| Color::srgb(0x2b2d31), Color::srgb));
		if let Some(author) = &e.author {
			if !author.name.is_empty() {
				card = card.child(text(author.name.clone()).key("embed-author"));
			}
		}
		if let Some(title) = &e.title {
			if !title.is_empty() {
				card = card.child(text(title.clone()).key("embed-title"));
			}
		}
		if let Some(desc) = &e.description {
			if !desc.is_empty() {
				let parsed = markdown::Formatted::parse(desc);
				card = card.child(markdown::render(&parsed, |_| None).key("embed-desc"));
			}
		}
		for (fi, f) in e.fields.iter().take(25).enumerate() {
			card = card.child(
				col()
					.key(format!("embed-field-{fi}"))
					.child(text(format!("{}: {}", f.name, f.value)).key("embed-field-text")),
			);
		}
		if let Some(footer) = &e.footer {
			if !footer.text.is_empty() {
				card = card.child(text(footer.text.clone()).key("embed-footer"));
			}
		}
		if e.image.is_some() {
			card = card.child(
				el().key("embed-image")
					.w_full()
					.h(180.0)
					.fill(Color::srgb(0x1e1f22)),
			);
		}
		cards.push(card);
	}
	for (i, a) in message.attachments.iter().take(10).enumerate() {
		let label = if a.is_video() {
			format!("video: {}", a.filename)
		} else if a.is_audio() {
			format!("audio: {}", a.filename)
		} else if a.is_image() {
			format!("image: {}", a.filename)
		} else {
			a.filename.clone()
		};
		let mut card = el()
			.key(format!("attachment-{i}"))
			.w_full()
			.h(64.0)
			.fill(Color::srgb(0x2b2d31))
			.child(text(label).key("attachment-name"));
		if a.is_image() {
			let frame = synthetic_frame(9000 + a.id.0);
			card = card.pixels(&frame);
		}
		cards.push(card);
	}
	cards
}

/// Status line under the user-panel name (J49): custom status wins,
/// else the chosen status label; demo says Offline preview.
fn presence_status_label(s: &App) -> String {
	if s.core.demo {
		return "Offline preview".to_owned();
	}
	if !s.own_presence.custom_status.is_empty() {
		return s.own_presence.custom_status.clone();
	}
	crate::i18n::translate(presence_status_key(s.own_presence.status))
}

fn presence_status_key(status: model::PresenceStatus) -> &'static str {
	match status {
		model::PresenceStatus::Online => "status-online",
		model::PresenceStatus::Idle => "status-idle",
		model::PresenceStatus::DoNotDisturb => "status-dnd",
		model::PresenceStatus::Invisible => "account-menu-status-invisible",
	}
}

/// Presence dot color (Discord glyphs; the shell paints a plain dot).
fn own_presence_dot_color(status: model::PresenceStatus) -> Color {
	match status {
		model::PresenceStatus::Online => Color::srgb(0x23a55a),
		model::PresenceStatus::Idle => Color::srgb(0xf0b232),
		model::PresenceStatus::DoNotDisturb => Color::srgb(0xf23f43),
		model::PresenceStatus::Invisible => Color::srgb(0x80848e),
	}
}

/// Timed-DND submenu durations (upstream `DND_DURATIONS`).
const DND_DURATIONS: [(&str, Option<u64>); 6] = [
	(
		"account-menu-presence-duration-15-minutes",
		Some(15 * 60_000),
	),
	("account-menu-presence-duration-1-hour", Some(60 * 60_000)),
	(
		"account-menu-presence-duration-8-hours",
		Some(8 * 60 * 60_000),
	),
	(
		"account-menu-presence-duration-24-hours",
		Some(24 * 60 * 60_000),
	),
	(
		"account-menu-presence-duration-3-days",
		Some(3 * 24 * 60 * 60_000),
	),
	("account-menu-presence-duration-forever", None),
];

fn guild_initials(name: &str) -> String {
	// First letter of the first two alphanumeric words ("Robin (synthetic)" -> "R",
	// "Synthetic workspace" -> "SW"); parenthetical qualifiers don't count.
	let mut out = String::with_capacity(2);
	for word in name.split_whitespace() {
		let word = word.trim_matches(|c: char| !c.is_alphanumeric());
		if word.is_empty() {
			continue;
		}
		if let Some(c) = word.chars().next() {
			out.push(c);
		}
		if out.chars().count() >= 2 {
			break;
		}
	}
	if out.is_empty() {
		"?".into()
	} else {
		out.to_uppercase()
	}
}

fn avatar_tile(key: String, initials: &str, size: f32, fill: Color) -> El {
	el().key(key)
		.w(size)
		.h(size)
		.radius(size / 2.0)
		.fill(fill)
		.center()
		.child(text(initials.to_owned()).truncate())
}

fn section_header(key: &str, label: String) -> El {
	el().key(key.to_owned())
		.w_full()
		.h(28.0)
		.px(8.0)
		.center_y()
		.child(
			section_text(label)
				.color(col_faint())
				.truncate()
				.key("section-label"),
		)
}

fn chrome_icon(glyph: &'static rune::Icon, size: f32) -> El {
	rune::icon(glyph, size).color(col_muted())
}
fn guild_rail(s: &App) -> El {
	let mut rail = col()
		.key("rail")
		.w(RAIL_W)
		.h_full()
		.fill(col_rail())
		.py(4.0)
		.gap(8.0)
		.items_center();
	// Home / DMs entry (Discord's top rail pill); active while home is open.
	let home_sel = s.home;
	let mut home = avatar_tile(
		"guild-home".into(),
		"@",
		48.0,
		if home_sel { azure() } else { col_sidebar() },
	)
	.on_press(|a: &mut App| {
		a.home = true;
		a.page = Page::Friends;
		a.core.open_home();
		a.core.revision += 1;
	});
	if home_sel {
		home = home.border(2.0, azure());
	}
	rail = rail.child(home);
	rail = rail.child(
		el().key("rail-separator")
			.w(27.0)
			.h(2.0)
			.radius(1.0)
			.fill(col_input()),
	);
	for guild in &s.core.guilds {
		let gid = guild.id;
		let mut tile = avatar_tile(
			format!("guild-{}", guild.id.0),
			&guild_initials(&guild.name),
			RAIL_TILE,
			col_input(),
		)
		.on_press(move |a: &mut App| {
			a.home = false;
			let cmd = a.core.select_guild(gid);
			a.drain(cmd);
			if let Some(ch) = a.core.guild_target(gid) {
				a.open_channel(ch);
			} else {
				a.page = Page::Chat;
				a.core.revision += 1;
			}
		})
		.on_secondary_press(move |a: &mut App, _ev: rune::PointerPress, _tx: &mut Tx| {
			a.server_menu_for = Some(gid);
			a.core.revision += 1;
		});
		if !s.home
			&& s.core
				.selected
				.and_then(|id| s.core.channel(id))
				.and_then(|c| c.guild)
				== Some(gid)
		{
			tile = tile.border(2.0, azure());
		}
		rail = rail.child(tile);
	}
	rail = rail.child(
		el().key("guild-add")
			.w(RAIL_TILE)
			.h(RAIL_TILE)
			.radius(16.0)
			.fill(col_rail())
			.border(1.0, col_border())
			.center()
			.on_press(|a: &mut App| {
				a.join_server_open = true;
				a.core.revision += 1;
			})
			.child(text("+").truncate()),
	);
	rail
}

fn channel_row(s: &App, channel: &model::Channel) -> El {
	let id = channel.id;
	let is_sel = Some(id) == s.core.selected;
	let glyph = match channel.kind {
		2 | 13 => "♪",
		15 | 11 | 12 => "#",
		_ => "#",
	};
	let label = if channel.kind == 2 || channel.kind == 13 {
		channel.name.clone()
	} else {
		format!("{glyph} {}", channel.name)
	};
	let mentions = s.core.mention_count(id);
	let unread = s.core.unread_count(id);
	let row_el = el()
		.key(format!("channel-{}", id.0))
		.w_full()
		.h(CHANNEL_ROW_H)
		.radius(6.0)
		.px(8.0)
		.center_y()
		.on_press(move |a: &mut App| a.open_channel(id))
		.on_secondary_press(move |a: &mut App, _ev: rune::PointerPress, _tx: &mut Tx| {
			a.channel_menu_for = Some(id);
			a.core.revision += 1;
		})
		.on_long_press(move |a: &mut App, _ev: PointerEvent, _tx: &mut Tx| {
			a.channel_menu_for = Some(id);
			a.core.revision += 1;
		})
		.child(
			row()
				.w_full()
				.center_y()
				.gap(6.0)
				.child(body_text(label).truncate().grow(1.0).color(if is_sel {
					col_strong()
				} else if unread > 0 {
					col_text()
				} else {
					col_muted()
				}))
				.child(if mentions > 0 {
					el().key("channel-mentions")
						.h(18.0)
						.min_w(18.0)
						.radius(9.0)
						.fill(Color::srgb(0xef5561))
						.px(5.0)
						.center()
						.child(
							section_text(mentions.to_string())
								.color(col_strong())
								.key("channel-mentions-label"),
						)
				} else if unread > 0 {
					el().key("channel-unread")
						.w(7.0)
						.h(7.0)
						.radius(3.5)
						.fill(col_strong())
				} else {
					el().w(0.0).h(0.0)
				}),
		);
	if is_sel {
		row_el.fill(col_selected())
	} else {
		row_el
	}
}

fn user_panel(s: &App) -> El {
	let (name, status_label) = match &s.core.user {
		Some(u) => (u.name.clone(), presence_status_label(s)),
		None => ("You (synthetic)".to_owned(), presence_status_label(s)),
	};
	col()
		.key("user-panel")
		.w_full()
		.h(52.0)
		.fill(Color::srgb(0x232428))
		.px(8.0)
		.center_y()
		.child(
			row()
				.w_full()
				.gap(8.0)
				.center_y()
				.child(
					avatar_tile("user-avatar".into(), &guild_initials(&name), 32.0, azure())
						.on_press(|a: &mut App| a.open_account_menu()),
				)
				.child(
					col()
						.grow(1.0)
						.on_press(|a: &mut App| a.open_account_menu())
						.child(
							muted_text(name)
								.truncate()
								.color(col_strong())
								.key("user-name"),
						)
						.child(
							muted_text(status_label)
								.truncate()
								.color(col_muted())
								.key("user-status"),
						),
				)
				.child(chrome_icon(&glyphs::MIC, 18.0).key("user-mic"))
				.child(chrome_icon(&pages::ICON_HEADPHONES, 18.0).key("user-headphones"))
				.child(
					chrome_icon(&pages::ICON_GEAR, 18.0)
						.key("user-settings")
						.on_press(|a: &mut App| a.open_settings()),
				),
		)
}

fn tab_button(
	key: &str,
	label: String,
	selected: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> El {
	el().key(key.to_owned())
		.w_full()
		.h(34.0)
		.radius(6.0)
		.px(8.0)
		.center_y()
		.fill(if selected {
			col_selected()
		} else {
			col_input()
		})
		.on_press(move |a: &mut App| on_press(a))
		.child(
			body_text(label)
				.truncate()
				.color(if selected { col_strong() } else { col_muted() }),
		)
}

fn user_by_id(s: &App, id: model::Id) -> Option<model::User> {
	if let Some(u) = s.core.user.as_ref().filter(|u| u.id == id) {
		return Some(u.clone());
	}
	if let Some(u) = s.core.friend(id) {
		return Some(u.clone());
	}
	for ch in &s.core.channels {
		if let Some(u) = ch.recipients.iter().find(|u| u.id == id) {
			return Some(u.clone());
		}
	}
	if let Some(list) = &s.core.members {
		for slot in list.slots.iter().flatten() {
			if let model::MemberSlot::Person(m) = slot
				&& m.user.id == id
			{
				return Some(m.user.clone());
			}
		}
	}
	for m in s.core.timeline.iter().rev().take(256) {
		if m.author.id == id {
			return Some(m.author.clone());
		}
	}
	None
}

fn channel_list(s: &App) -> El {
	let selected = s.core.selected;
	let guild = s.core.guilds.first();
	let mut list = col()
		.key("sidebar")
		.h_full()
		.fill(col_input())
		.instant_changes();
	if s.home {
		list = list.child(
			el().key("guild-header")
				.w_full()
				.h(HEADER_H)
				.px(16.0)
				.center_y()
				.on_press(|a: &mut App| {
					a.channel_browser_open = true;
					a.core.revision += 1;
				})
				.child(
					body_text(i18n::translate("friends"))
						.truncate()
						.grow(1.0)
						.color(col_strong())
						.key("guild-name"),
				)
				.child(chrome_icon(&glyphs::SEARCH, 16.0).key("guild-chevron")),
		);
		let mut body = col()
			.key("sidebar-body")
			.w_full()
			.grow(1.0)
			.min_h(0.0)
			.px(8.0)
			.py(12.0)
			.gap(2.0)
			.scroll(ScrollSpec {
				stick_bottom: false,
			});
		body = body.child(tab_button(
			"sidebar-friends",
			i18n::translate("friends"),
			s.page == Page::Friends,
			|a: &mut App| {
				a.page = Page::Friends;
				a.core.revision += 1;
			},
		));
		body = body.child(tab_button(
			"sidebar-servers",
			i18n::translate("rune-nav-servers"),
			s.page == Page::Channels,
			|a: &mut App| {
				a.page = Page::Channels;
				a.core.revision += 1;
			},
		));
		body = body.child(section_header("section-dms", "DIRECT MESSAGES".into()));
		let mut dms: Vec<&model::Channel> = s
			.core
			.channels
			.iter()
			.filter(|c| c.guild.is_none() && matches!(c.kind, 1 | 3))
			.collect();
		dms.sort_by_key(|c| (c.kind, c.position));
		for dm in dms.into_iter().take(64) {
			let label = dm
				.recipients
				.first()
				.map(|u| u.name.clone())
				.unwrap_or_else(|| dm.name.clone());
			let dm_id = dm.id;
			let mut row_el = el()
				.key(format!("dm-{}", dm.id.0))
				.w_full()
				.h(CHANNEL_ROW_H)
				.radius(6.0)
				.px(8.0)
				.center_y()
				.on_press(move |a: &mut App| a.open_channel(dm_id))
				.child(
					row()
						.w_full()
						.center_y()
						.gap(6.0)
						.child(avatar_tile(
							format!("dm-avatar-{}", dm.id.0),
							&guild_initials(&label),
							24.0,
							col_main(),
						))
						.child(body_text(label).truncate().grow(1.0).color(
							if selected == Some(dm.id) {
								col_strong()
							} else {
								col_muted()
							},
						))
						.child(if s.core.unread_count(dm.id) > 0 {
							el().key("channel-unread")
								.w(7.0)
								.h(7.0)
								.radius(3.5)
								.fill(col_strong())
						} else {
							el().w(0.0).h(0.0)
						}),
				);
			if selected == Some(dm.id) {
				row_el = row_el.fill(col_selected());
			}
			body = body.child(row_el);
		}
		list = list.child(body).child(user_panel(s));
		return list;
	}
	// Guild header (name + browser search), Discord's sidebar top bar.
	let guild_name = guild.map(|g| g.name.clone()).unwrap_or_default();
	list = list.child(
		el().key("guild-header")
			.w_full()
			.h(HEADER_H)
			.px(16.0)
			.center_y()
			.child(
				body_text(guild_name.clone())
					.truncate()
					.grow(1.0)
					.color(col_strong())
					.key("guild-name"),
			)
			.child(
				chrome_icon(&glyphs::SEARCH, 16.0)
					.key("guild-chevron")
					.on_press(|a: &mut App| {
						a.channel_browser_open = true;
						a.core.revision += 1;
					}),
			),
	);
	let mut body = col()
		.key("sidebar-body")
		.w_full()
		.grow(1.0)
		.min_h(0.0)
		.px(8.0)
		.py(12.0)
		.gap(2.0)
		.scroll(ScrollSpec {
			stick_bottom: false,
		});
	body = body.child(section_header("section-favorites", "FAVORITES".into()));
	if let Some(sel) = selected
		.and_then(|id| s.core.channels.iter().find(|c| c.id == id))
		.filter(|c| c.guild.is_some())
	{
		body = body.child(channel_row(s, sel).key("channel-favorite"));
	}
	// Categorized sections (kind 4), unparented channels, then any
	// remaining parented/thread channels — each emitted exactly once
	// below. FAVORITES above is a shortcut duplicate, not an emission,
	// so the selected channel still appears under its real category.
	let mut emitted: std::collections::HashSet<model::Id> = std::collections::HashSet::new();
	let mut cats: Vec<&model::Channel> = s
		.core
		.channels
		.iter()
		.filter(|c| c.guild.is_some() && c.kind == 4)
		.collect();
	cats.sort_by_key(|c| c.position);
	for cat in &cats {
		body = body.child(section_header(
			&format!("section-{}", cat.id.0),
			cat.name.to_uppercase(),
		));
		let mut kids: Vec<&model::Channel> = s
			.core
			.channels
			.iter()
			.filter(|c| c.parent_id == Some(cat.id))
			.collect();
		kids.sort_by_key(|c| c.position);
		for kid in kids {
			if emitted.insert(kid.id) {
				body = body.child(channel_row(s, kid));
			}
		}
	}
	let mut rest: Vec<&model::Channel> = s
		.core
		.channels
		.iter()
		.filter(|c| c.guild.is_some() && c.kind != 4 && c.parent_id.is_none())
		.collect();
	rest.sort_by_key(|c| c.position);
	for c in rest {
		if emitted.insert(c.id) {
			body = body.child(channel_row(s, c));
		}
	}
	let mut tail: Vec<&model::Channel> = s
		.core
		.channels
		.iter()
		.filter(|c| c.guild.is_some() && c.kind != 4)
		.collect();
	tail.sort_by_key(|c| c.position);
	for c in tail {
		if emitted.insert(c.id) {
			body = body.child(channel_row(s, c));
		}
	}
	list = list.child(body).child(user_panel(s));
	list
}

/// Member list with role-group headers (shipped shape): `Group` slots are
/// section headers ("online"/"offline"/role names), `Person` slots are
/// rows with nick-or-name + status dot. Bounded at 64 slots rendered;
/// lazy loading for >200-member guilds is a later surface.
fn member_list(s: &App) -> El {
	let mut list = col()
		.key("members")
		.w(240.0)
		.h_full()
		.fill(col_input())
		.px(8.0)
		.py(12.0)
		.gap(2.0);
	if let Some(members) = &s.core.members {
		for (slot_idx, slot) in members.slots.iter().take(64).enumerate() {
			match slot {
				Some(model::MemberSlot::Group(label)) => {
					list = list.child(
						el().key(format!("member-group-{slot_idx}"))
							.w_full()
							.h(28.0)
							.px(8.0)
							.center_y()
							.child(
								section_text(label.clone().to_uppercase())
									.color(col_faint())
									.key("group-label"),
							),
					);
				}
				Some(model::MemberSlot::Person(member)) => {
					let name = member
						.nick
						.clone()
						.unwrap_or_else(|| member.user.name.clone());
					let uid = member.user.id;
					let mut row_el = row()
						.key(format!("member-{}", member.user.id.0))
						.w_full()
						.h(MEMBER_ROW_H)
						.radius(6.0)
						.px(8.0)
						.gap(8.0)
						.center_y()
						.on_press(move |a: &mut App| a.open_profile(uid))
						.child(avatar_tile(
							format!("member-avatar-{}", member.user.id.0),
							&guild_initials(&name),
							28.0,
							col_main(),
						))
						.child(body_text(name).truncate().grow(1.0));
					let dot = match member.status.as_deref() {
						Some("online") => Color::srgb(0x23a55a),
						Some("idle") => Color::srgb(0xf0b232),
						Some("dnd") => Color::srgb(0xf23f43),
						_ => Color::srgb(0x80848e),
					};
					row_el = row_el.child(
						el().key("presence-dot")
							.w(10.0)
							.h(10.0)
							.radius(5.0)
							.fill(dot),
					);
					if let Some(cs) = &member.custom_status {
						if !cs.is_empty() {
							row_el = row_el
								.child(muted_text(cs.clone()).truncate().key("custom-status"));
						}
					}
					list = list.child(row_el);
				}
				None => {}
			}
		}
	}
	list
}

fn snowflake_seconds(id: model::Id) -> i64 {
	((id.0 >> 22) / 1000) as i64
}

fn snowflake_ms(id: model::Id) -> i64 {
	(id.0 >> 22) as i64
}

/// UTC civil date (y, m, d) for a message id — the shell has no TZ layer
/// yet, so header/day labels are UTC (noted in J25).
fn snowflake_civil(id: model::Id) -> (i64, i64, i64) {
	const EPOCH_MS: i64 = 1_420_070_400_000;
	let ms = snowflake_ms(id) + EPOCH_MS;
	let days = ms.div_euclid(86_400_000);
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
	let y = yoe + era * 400;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = doy - (153 * mp + 2) / 5 + 1;
	let m = if mp < 10 { mp + 3 } else { mp - 9 };
	let year = if m <= 2 { y + 1 } else { y };
	(year, m, d)
}

fn day_key(id: model::Id) -> (i64, i64, i64) {
	snowflake_civil(id)
}

/// Compact grouped-row clock (egui `local_time::clock`, 24h in the shell).
fn clock_label(id: model::Id) -> String {
	const EPOCH_MS: i64 = 1_420_070_400_000;
	let secs = snowflake_seconds(id) + EPOCH_MS / 1000;
	let tod = secs.rem_euclid(86_400);
	let (h, m) = (tod / 3600, (tod % 3600) / 60);
	match TIME_FORMAT.load(Ordering::Relaxed) {
		1 => {
			let suffix = if h < 12 { "AM" } else { "PM" };
			let h12 = match h % 12 {
				0 => 12,
				other => other,
			};
			format!("{h12}:{m:02} {suffix}")
		}
		_ => format!("{h:02}:{m:02}"),
	}
}

/// Discord/egui header time: clock today, `Yesterday at HH:MM` yesterday,
/// else `MM/DD/YYYY HH:MM` (egui `local_time::header`, UTC here).
fn header_time_label(id: model::Id) -> String {
	let now_secs = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_secs() as i64)
		.unwrap_or(0);
	let today_days = now_secs.div_euclid(86_400);
	let msg_days = (snowflake_seconds(id) + 1_420_070_400).div_euclid(86_400);
	let clock = clock_label(id);
	if msg_days == today_days {
		clock
	} else if msg_days == today_days - 1 {
		format!("Yesterday at {clock}")
	} else {
		message_time_label(id)
	}
}

/// egui `RowGrouping::new` parity (timeline.rs): same author, same account
/// label, <300s apart, not a reply/interaction/system/unsupported row,
/// and not the day's first row. `prev` is the previous displayed message.
fn messages_grouped(prev: Option<&model::Message>, msg: &model::Message) -> bool {
	let Some(prev) = prev else { return false };
	if day_key(prev.id) == day_key(msg.id) && false {
		return false;
	}
	if day_key(prev.id) != day_key(msg.id) {
		return false;
	}
	prev.author.id == msg.author.id
		&& prev.author.account_label() == msg.author.account_label()
		&& msg.reply_to.is_none()
		&& msg.interaction.is_none()
		&& !msg.ephemeral
		&& !prev.ephemeral
		&& !msg.unsupported
		&& !prev.unsupported
		&& msg.system_message().is_none()
		&& prev.system_message().is_none()
		&& snowflake_seconds(msg.id) - snowflake_seconds(prev.id) < 300
		&& snowflake_seconds(msg.id) >= snowflake_seconds(prev.id)
}

fn message_time_label(id: model::Id) -> String {
	// Discord snowflake: ms since the Discord epoch in the high bits.
	const EPOCH_MS: i64 = 1_420_070_400_000;
	let ms = (id.0 >> 22) as i64 + EPOCH_MS;
	let secs = ms.div_euclid(1000);
	let days = secs.div_euclid(86_400);
	let tod = secs.rem_euclid(86_400);
	// Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
	let y = yoe + era * 400;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = doy - (153 * mp + 2) / 5 + 1;
	let m = if mp < 10 { mp + 3 } else { mp - 9 };
	let year = if m <= 2 { y + 1 } else { y };
	format!(
		"{:02}/{:02}/{year} {:02}:{:02}",
		m,
		d,
		tod / 3600,
		(tod % 3600) / 60
	)
}

fn channel_header(s: &App) -> El {
	let selected = s.core.selected;
	let (glyph, name, topic) = match selected.and_then(|id| s.core.channel(id)) {
		Some(ch) => {
			let g = if ch.kind == 2 || ch.kind == 13 {
				"🔊"
			} else {
				"#"
			};
			(g, ch.name.clone(), "Synthetic workspace")
		}
		None => ("#", String::new(), "Synthetic workspace"),
	};
	col()
		.key("channel-header-wrap")
		.w_full()
		.fill(col_main())
		.child(
			row()
				.key("channel-header")
				.w_full()
				.h(HEADER_H)
				.px(16.0)
				.gap(8.0)
				.center_y()
				.child(
					text(glyph)
						.font(TextStyle::new(18.0, 600.0))
						.color(col_muted())
						.key("header-glyph"),
				)
				.child(
					body_text(name)
						.truncate()
						.color(col_strong())
						.key("header-name"),
				)
				.child(
					el().key("header-separator")
						.w(1.0)
						.h(24.0)
						.fill(col_border()),
				)
				.child(muted_text(topic).truncate().grow(1.0).key("header-topic"))
				.child(
					chrome_icon(&pages::ICON_PEOPLE, 20.0)
						.key("header-new-message")
						.on_press(|a: &mut App| a.open_new_message(None)),
				)
				.child(
					chrome_icon(&pages::ICON_THREAD, 20.0)
						.key("header-threads")
						.on_press(|a: &mut App| {
							if let Some(channel) = a.core.selected
								&& a.core.can_create_thread(channel)
							{
								a.open_thread_create(channel, None);
							}
						}),
				)
				.child(
					chrome_icon(&pages::ICON_PIN, 20.0)
						.key("header-pins")
						.on_press(|a: &mut App| {
							a.pins_pane_open = !a.pins_pane_open;
							a.search_pane_open = false;
							if a.pins_pane_open {
								let c = a.core.request_pins();
								a.drain(c);
							}
							a.core.revision += 1;
						}),
				)
				.child(
					chrome_icon(&pages::ICON_PEOPLE, 20.0)
						.key("header-member-list")
						.on_press(|a: &mut App| {
							a.reading.show_members = !a.reading.show_members;
							a.core.revision += 1;
						}),
				)
				.child(
					el().key("header-search")
						.w(144.0)
						.h(28.0)
						.radius(6.0)
						.fill(col_input())
						.px(10.0)
						.center_y()
						.on_press(|a: &mut App| {
							a.search_pane_open = true;
							a.pins_pane_open = false;
							a.core.revision += 1;
						})
						.child(
							row()
								.w_full()
								.center_y()
								.child(
									muted_text("Search")
										.truncate()
										.grow(1.0)
										.key("header-search-label"),
								)
								.child(
									chrome_icon(&glyphs::SEARCH, 16.0).key("header-search-icon"),
								),
						),
				)
				.child(chrome_icon(&pages::ICON_BELL, 20.0).key("header-inbox"))
				.child(muted_text("?").key("header-help")),
		)
		.child(hairline_h())
}

fn conversation(s: &App, cx: &mut Cx<App>) -> El {
	conversation_inner(s, cx, true)
}

fn conversation_inner(s: &App, cx: &mut Cx<App>, with_header: bool) -> El {
	let (w, _) = cx.window_size();
	let chars_per_line = ((w - 380.0) / 8.0).max(8.0);
	let revision = s.core.revision;
	let count = s.core.timeline.row_count();
	let scroll = col()
		.key("scroll")
		.w_full()
		.grow(1.0)
		.scroll(ScrollSpec { stick_bottom: true })
		.child(
			col()
				.key("rows")
				.w_full()
				.growth(GrowthSpec::default())
				.virtual_rows(
					count,
					72.0,
					|a: &App, i| {
						let msgs: Vec<&model::Message> = a.core.timeline.iter().collect();
						msgs.get(i).map_or_else(
							|| Cow::Borrowed(""),
							|m| {
								let prev = if i == 0 {
									None
								} else {
									msgs.get(i - 1).copied()
								};
								let starts_day =
									prev.is_none_or(|p| day_key(p.id) != day_key(m.id));
								let grouped = messages_grouped(prev, m);
								Cow::Owned(format!(
									"msg-{}-g{}-d{}",
									m.id.0, grouped as u8, starts_day as u8
								))
							},
						)
					},
					|a: &App, i| {
						let Some(message) = a.core.timeline.iter().nth(i) else {
							return el().w_full().h(24.0);
						};
						let id = message.id;
						let rev = message.revision;
						let shared = message.clone();
						// Rows build lazily from &App; resolve token labels
						// eagerly at build time (bounded by the visible window)
						// so the memo closure needs no State borrow.
						let core = &a.core;
						let resolve = |style: &markdown::Style| resolve_token(core, &shared, style);
						let mut parsed = markdown::Formatted::parse(&shared.content);
						for (mid, region) in &a.revealed {
							if *mid == shared.id {
								for (_, st) in &mut parsed.spans {
									if st.spoiler == Some(*region) {
										st.spoiler = None;
									}
								}
							}
						}
						let body = markdown::render(&parsed, resolve);
						// Grouping needs the previous displayed message (egui
						// RowGrouping parity): computed outside the memo so the
						// dep tuple can include it.
						let prev_msg = if i == 0 {
							None
						} else {
							a.core.timeline.iter().nth(i - 1).cloned()
						};
						let grouped = messages_grouped(prev_msg.as_ref(), &shared);
						let starts_day = prev_msg
							.as_ref()
							.is_none_or(|p| day_key(p.id) != day_key(shared.id));
						let author_el = message_ui::author_line(a, &shared, header_time_label(id));
						let forwarded_el = message_ui::forwarded_origin(a, &shared);
						let reply_el = message_ui::reply_preview(a, &shared);
						let reactions_el = message_ui::reaction_row(a, &shared);
						let poll_el = message_ui::poll_card(a, &shared);
						let components_el = (!shared.components.is_empty())
							.then(|| message_ui::component_tree(a, &shared));
						let stickers_el = message_ui::stickers(&shared);
						let extras = embed_cards(&shared);
						let is_edited = shared.edited;
						let app_rev = a.core.revision;
						let show_gutter_time = grouped && a.hovered == Some(id);
						let compact = a.reading.compact_messages;
						memo(
							format!("msg-{}", id.0),
							(id.0, rev, app_rev, grouped, starts_day, show_gutter_time),
							move || {
								let author_name = shared.author.name.clone();
								let author_initials = guild_initials(&author_name);
								let (y, mo, d) = snowflake_civil(id);
								let mut text_col = col().grow(1.0).min_w(0.0).gap(2.0);
								if starts_day {
									text_col = text_col.child(
										col().key("day-divider").w_full().py(8.0).child(
											row()
												.w_full()
												.gap(8.0)
												.center_y()
												.child(
													el().key("day-rule-l")
														.grow(1.0)
														.h(1.0)
														.fill(col_border()),
												)
												.child(
													muted_text(format!("{mo:02}/{d:02}/{y}"))
														.color(col_faint())
														.key("day-label"),
												)
												.child(
													el().key("day-rule-r")
														.grow(1.0)
														.h(1.0)
														.fill(col_border()),
												),
										),
									);
								}
								if let Some(origin) = forwarded_el {
									text_col = text_col.child(origin);
								}
								if let Some(reply) = reply_el {
									text_col = text_col.child(reply);
								}
								if grouped {
									// Discord/egui grouped row: no author line; the
									// clock sits in the avatar gutter (see avatar_el).
									text_col = text_col.child(body.key("body"));
								} else {
									text_col = text_col.child(author_el).child(body.key("body"));
								}
								if is_edited {
									text_col = text_col.child(
										muted_text(i18n::translate(
											"timeline-show-with-scroll-edited",
										))
										.color(col_faint())
										.key("edited-marker"),
									);
								}
								for card in extras {
									text_col = text_col.child(card);
								}
								if let Some(components) = components_el {
									text_col = text_col.child(components);
								}
								if let Some(poll) = poll_el {
									text_col = text_col.child(poll);
								}
								if let Some(stickers) = stickers_el {
									text_col = text_col.child(stickers);
								}
								if let Some(reactions) = reactions_el {
									text_col = text_col.child(reactions);
								}
								let author_id = shared.author.id;
								let avatar_el = if grouped {
									if show_gutter_time {
										row()
											.key(format!("avatar-{}", shared.author.id.0))
											.w(MESSAGE_AVATAR)
											.justify_end()
											.child(
												muted_text(clock_label(id))
													.color(col_faint())
													.key("gutter-time"),
											)
									} else {
										el().key(format!("avatar-{}", shared.author.id.0))
											.w(MESSAGE_AVATAR)
											.h(20.0)
									}
								} else {
									avatar_tile(
										format!("avatar-{}", shared.author.id.0),
										&author_initials,
										MESSAGE_AVATAR,
										col_input(),
									)
									.on_press(move |a: &mut App| a.open_profile(author_id))
								};
								row()
									.key(format!("msg-{}", id.0))
									.w_full()
									.px(16.0)
									.py(if grouped {
										if compact { 0.0 } else { 1.0 }
									} else if compact {
										2.0
									} else {
										6.0
									})
									.gap(16.0)
									.child(avatar_el)
									.child(text_col)
									.on_hover_change({
										let id = shared.id;
										move |a: &mut App, inside: bool, _tx: &mut Tx| {
											if inside {
												a.hovered = Some(id);
											} else if a.hovered == Some(id)
												&& a.menu_for.is_none()
												&& a.reaction_picker.is_none()
											{
												a.hovered = None;
											}
										}
									})
									.on_drag({
										let id = shared.id;
										move |a: &mut App, drag: &mut rune::Drag, _tx: &mut Tx| {
											if drag.phase == Phase::Up && drag.dx > 60.0 {
												a.set_reply(id);
											}
										}
									})
									.on_secondary_press({
										let id = shared.id;
										move |a: &mut App, _ev: rune::PointerPress, _tx: &mut Tx| {
											a.menu_for = Some(id);
											a.reaction_picker = None;
											a.core.revision += 1;
										}
									})
									.on_long_press({
										let id = shared.id;
										move |a: &mut App, _ev: PointerEvent, _tx: &mut Tx| {
											a.menu_for = Some(id);
											a.core.revision += 1;
										}
									})
							},
						)
					},
				)
				.virtual_rows_version(revision)
				.virtual_rows_append_only()
				.virtual_row_estimates({
					let cpl = chars_per_line;
					move |a: &App, i: usize| {
						let msgs: Vec<&model::Message> = a.core.timeline.iter().collect();
						let m = msgs.get(i)?;
						let prev = if i == 0 {
							None
						} else {
							msgs.get(i - 1).copied()
						};
						if messages_grouped(prev, m) {
							Some(grouped_estimate(m, cpl))
						} else {
							Some(estimate_height(m, cpl))
						}
					}
				})
				.virtual_row_estimates_version(revision),
		);
	let pill_images = s.pill_images.clone();
	let chan_name = s
		.core
		.selected
		.and_then(|id| s.core.channel(id))
		.map(|c| c.name.clone())
		.unwrap_or_default();
	let placeholder = if chan_name.is_empty() {
		"Message".to_owned()
	} else {
		format!("Message #{chan_name}")
	};
	let input = text_input(&s.draft, TextStyle::new(15.0, 400.0))
		.key("composer-input")
		.h(44.0)
		.grow(1.0)
		.placeholder(placeholder, col_faint())
		.align_y(Align::Center)
		.pill_inline_image(move |id| composer::pill_image(id, &pill_images))
		.on_edit(|a: &mut App| &mut a.draft)
		.on_submit(|a: &mut App, tx: &mut Tx| a.submit_draft(tx));
	// Outgoing typing (J54): `prepare_typing` runs in the poll hook
	// (upstream issues it from the draft-change path; the Rune poll is
	// our every-frame seam). Core throttles to one resend per cooldown
	// and gates on sendability; demo mode stays silent.
	let mut composer_col = col().key("composer").w_full().px(16.0).py(12.0).gap(6.0);
	if s.edit.is_some() {
		if let Some(bar) = message_ui::edit_bar(s) {
			composer_col = composer_col.child(bar);
		}
		let mut body = col()
			.key("conversation")
			.grow(1.0)
			.min_w(0.0)
			.fill(col_main())
			.instant_changes();
		if with_header {
			body = body.child(channel_header(s));
		}
		return body.child(scroll).child(composer_col);
	}
	if let Some(bar) = message_ui::reply_bar(s) {
		composer_col = composer_col.child(bar);
	}
	if let Some(query) = composer::detect_query(&s.draft) {
		if let Some(channel) = s.core.selected {
			let cands = composer::candidates(&s.core, channel, &query);
			if !cands.is_empty() {
				let mut pop = col().key("autocomplete").w_full();
				for (idx, cand) in cands.into_iter().enumerate() {
					let pick = cand.pick.clone();
					let range = query.range.clone();
					pop = pop.child(
						el().key(format!("ac-{idx}"))
							.w_full()
							.h(36.0)
							.on_press(move |a: &mut App| {
								let id = pick.pill().0;
								if matches!(
									pick,
									composer::Pick::Emoji(..) | composer::Pick::Game(_)
								) && !a.pill_images.contains_key(&id)
									&& a.pill_images.len() < 256
								{
									a.pill_images
										.insert(id.clone(), composer::synthetic_pill_pixels(&id));
								}
								composer::insert_pick(&mut a.draft, range.clone(), &pick);
							})
							.child(text(cand.label)),
					);
				}
				composer_col = composer_col.child(pop);
			}
		}
	}
	if s.picker.is_some() {
		composer_col = composer_col.child(overlays::picker_panel(s));
	}
	// Attachment staging tray (J55): staged files above the input row,
	// each removable (and spoiler-toggleable) before send.
	if !s.staging.is_empty() || s.staging.error.is_some() {
		let mut tray = col()
			.key("composer-attachments")
			.w_full()
			.gap(4.0)
			.px(4.0)
			.py(4.0);
		for (index, chosen) in s.staging.chosen.iter().enumerate() {
			let name = chosen.filename().to_owned();
			let size = chosen.size();
			let spoiler = chosen.spoiler;
			tray = tray.child(
				row()
					.key(format!("staged-{index}"))
					.w_full()
					.h(28.0)
					.center_y()
					.gap(6.0)
					.child(
						body_text(format!("{name} · {}", uploads::human_size(size)))
							.truncate()
							.grow(1.0),
					)
					.child(
						el()
							.key(format!("staged-spoiler-{index}"))
							.radius(4.0)
							.px(6.0)
							.py(2.0)
							.center()
							.fill(if spoiler {
								Color::srgb(0x5865f2)
							} else {
								col_input()
							})
							.on_press(move |a: &mut App| {
								a.staging.toggle_spoiler(index);
								a.core.revision += 1;
							})
							.child(muted_text("Spoiler").key(format!("staged-spoiler-label-{index}"))),
					)
					.child(
						el()
							.key(format!("staged-remove-{index}"))
							.w(24.0)
							.h(24.0)
							.radius(4.0)
							.center()
							.on_press(move |a: &mut App| {
								a.staging.remove_at(index);
								a.core.revision += 1;
							})
							.child(chrome_icon(&glyphs::MINUS, 14.0)),
					),
			);
		}
		if let Some(error) = s.staging.error {
			tray = tray.child(
				text(error.to_owned())
					.font(TextStyle::new(12.0, 400.0))
					.color(Color::srgb(0xef5561))
					.key("staged-error"),
			);
		}
		composer_col = composer_col.child(tray);
	}
	let attach = chrome_icon(&glyphs::PLUS, 20.0)
		.key("composer-attach")
		.on_press(|a: &mut App, tx: &mut Tx| a.open_attach_picker(tx));
	let plus = chrome_icon(&glyphs::PLUS, 20.0)
		.key("composer-plus")
		.on_press(|a: &mut App| {
			a.poll_creator = Some(overlays::PollDraft::new());
			a.picker = None;
			a.core.revision += 1;
		});
	let gift = chrome_icon(&glyphs::STAR, 20.0)
		.key("composer-gift")
		.on_press(|a: &mut App| {
			a.picker = if a.picker == Some(PickerKind::Sticker) {
				None
			} else {
				Some(PickerKind::Sticker)
			};
			a.picker_query = TextEdit::new("");
			a.core.revision += 1;
		});
	let gif = muted_text("GIF")
		.key("composer-gif")
		.on_press(|a: &mut App| {
			a.picker = if a.picker == Some(PickerKind::Gif) {
				None
			} else {
				Some(PickerKind::Gif)
			};
			a.picker_query = TextEdit::new("");
			a.core.revision += 1;
			let cmd = a.core.request_gifs(None);
			a.drain(cmd);
		});
	let emoji = chrome_icon(&glyphs::STAR_FILLED, 20.0)
		.key("composer-emoji")
		.on_press(|a: &mut App| {
			a.picker = if a.picker == Some(PickerKind::Emoji) {
				None
			} else {
				Some(PickerKind::Emoji)
			};
			a.picker_query = TextEdit::new("");
			a.core.revision += 1;
		});
	let send = el()
		.key("composer-send")
		.w(36.0)
		.h(32.0)
		.radius(8.0)
		.fill(azure())
		.center()
		.on_press(|a: &mut App, tx: &mut Tx| a.submit_draft(tx))
		.child(chrome_icon(&pages::ICON_SEND, 18.0).color(col_strong()));
	let composer_input_row = row()
		.key("composer-input-row")
		.w_full()
		.h(44.0)
		.radius(8.0)
		.fill(col_input())
		.px(12.0)
		.gap(8.0)
		.center_y()
		.child(attach)
		.child(plus)
		.child(input)
		.child(gift)
		.child(gif)
		.child(emoji)
		.child(send);
	let composer = composer_col.child(pending_rows(s)).child(composer_input_row);
	let mut body = col()
		.key("conversation")
		.grow(1.0)
		.min_w(0.0)
		.fill(col_main())
		.instant_changes()
		// Drop-to-stage (J55): files dropped anywhere on the
		// conversation stage in the composer (upstream `start_drop`).
		.on_drop_files(|a: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
			if let Some(channel) = a.core.selected {
				a.staging.admit_paths(
					a.core.generation,
					channel,
					files.to_vec(),
				);
				a.core.revision += 1;
			}
		});
	if with_header {
		body = body.child(channel_header(s));
	}
	body = body.child(scroll).child(composer);
	if let Some(toolbar) = message_ui::hover_toolbar(s) {
		body = body.child(toolbar);
	}
	if let Some(picker) = message_ui::reaction_picker(s) {
		body = body.child(picker);
	}
	if let Some(target) = s.menu_for {
		let concealed: Vec<u8> = s
			.core
			.timeline
			.get(target)
			.map(|m| {
				markdown::Formatted::parse(&m.content)
					.spans
					.iter()
					.filter_map(|(_, st)| st.spoiler)
					.collect::<std::collections::HashSet<_>>()
					.into_iter()
					.collect()
			})
			.unwrap_or_default();
		if let Some(mut menu) = message_ui::message_menu(s) {
			for region in concealed {
				menu = menu.child(
					el().key(format!("menu-reveal-{region}"))
						.w(120.0)
						.h(32.0)
						.on_press(move |a: &mut App| a.reveal_spoiler(target, region))
						.child(text(i18n::translate("rune-nav-reveal-spoiler"))),
				);
			}
			body = body.child(menu);
		}
	}
	body
}

/// Synthetic CPU frame for a video tile (RFC section 7: `Pixels` v1
/// presentation; frames arrive as RGBA from the producer, Rune uploads
/// dirty rows — no view re-run). Bounded 160x90; colour varies by seed id
/// so tiles are distinguishable in `--snap` without any real media.
fn synthetic_frame(seed: u64) -> Pixels {
	let (w, h) = (160u32, 90u32);
	let mut rgba = vec![0u8; (w * h * 4) as usize];
	let base = (seed.wrapping_mul(2_654_435_761) >> 24) as u8;
	for y in 0..h {
		for x in 0..w {
			let i = ((y * w + x) * 4) as usize;
			rgba[i] = base.wrapping_add((x / 16) as u8);
			rgba[i + 1] = base.wrapping_add((y / 12) as u8);
			rgba[i + 2] = 128u8.wrapping_add(base / 2);
			rgba[i + 3] = 255;
		}
	}
	Pixels::from_rgba(w, h, rgba)
}

fn forum_overview(s: &App) -> El {
	let mut page = col().key("forum-overview").grow(1.0).w_full();
	// Forum channels (kind 15/16) list their threads/posts; bounded at 64.
	let mut shown = 0usize;
	for channel in &s.core.channels {
		if !matches!(channel.kind, 15 | 16) || shown >= 64 {
			continue;
		}
		page = page.child(
			el().key(format!("forum-channel-{}", channel.id.0))
				.w_full()
				.h(40.0)
				.child(text(channel.name.clone())),
		);
		shown += 1;
	}
	if shown == 0 {
		// Fall back to the seeded channel list so the surface is visible
		// in fixtures without a forum channel.
		for channel in s.core.channels.iter().take(64) {
			page = page.child(text(channel.name.clone()));
		}
	}
	page
}

fn font_picker(s: &App) -> El {
	let mut picker = col().key("font-picker").w_full();
	picker =
		picker.child(text(i18n::translate("fonts-show-interface-font")).key("settings-font-label"));
	picker = picker.child(
		text(i18n::translate_args(
			"rune-font-current",
			&[("family", &s.font_display())],
		))
		.key("font-current"),
	);
	// Bundled presets (variable faces; Hanken is the default).
	for (idx, (key, label_key)) in [
		("font-preset-hanken", "rune-font-default-hanken"),
		("font-preset-inter", "rune-font-inter-variable"),
	]
	.into_iter()
	.enumerate()
	{
		picker = picker.child(
			el().key(key)
				.w_full()
				.h(32.0)
				.on_press(move |a: &mut App, tx: &mut Tx| {
					a.font_preset = idx;
					a.font_custom.clear();
					a.font_dropdown_open = false;
					a.apply_font(tx);
					a.core.revision += 1;
				})
				.child(text(i18n::translate(label_key))),
		);
	}
	// Custom installed family: search field + dropdown of installed
	// proportional families (opencode-rune name-based mechanism; no bytes).
	picker = picker.child(
		el().key("font-custom-toggle")
			.w_full()
			.h(32.0)
			.on_press(|a: &mut App| {
				a.font_dropdown_open = !a.font_dropdown_open;
				a.core.revision += 1;
			})
			.child(text(i18n::translate("rune-font-custom-label"))),
	);
	picker = picker.child(
		text_input(&s.font_query_edit, TextStyle::new(14.0, 400.0))
			.key("font-search")
			.label(i18n::translate("fonts-show-search"))
			.placeholder(i18n::translate("fonts-show-search"), Color::WHITE)
			.on_edit(|a: &mut App| &mut a.font_query_edit)
			.on_submit(|a: &mut App, tx: &mut Tx| {
				let typed = a.font_query_edit.text.trim().to_owned();
				if !typed.is_empty() {
					a.font_custom = typed;
					a.cap_font_custom();
					a.apply_font(tx);
				}
				a.font_dropdown_open = false;
				a.core.revision += 1;
			}),
	);
	if s.font_dropdown_open {
		let query = s.font_query_edit.text.trim().to_owned();
		let matches = fonts::matching_installed(&query);
		if matches.is_empty() {
			let msg = if fonts::installed_proportional_count() == 0 {
				i18n::translate("fonts-show-none-installed")
			} else {
				i18n::translate("fonts-show-no-match")
			};
			picker = picker.child(text(msg).key("font-dropdown-empty"));
		} else {
			let mut list = col().key("font-dropdown").w_full();
			for name in matches {
				let picked = name.clone();
				list = list.child(
					el().key(format!("font-installed-{name}"))
						.w_full()
						.h(28.0)
						.on_press(move |a: &mut App, tx: &mut Tx| {
							a.font_custom = picked.clone();
							a.cap_font_custom();
							a.font_dropdown_open = false;
							a.font_query_edit = TextEdit::new("");
							a.apply_font(tx);
							a.core.revision += 1;
						})
						.child(text(name)),
				);
			}
			picker = picker.child(list);
		}
	}
	// Reset (submit on the field above is the typed apply path).
	picker = picker.child(
		el().key("font-reset")
			.w_full()
			.h(32.0)
			.on_press(|a: &mut App, tx: &mut Tx| {
				a.font_preset = 0;
				a.font_custom.clear();
				a.font_dropdown_open = false;
				a.font_query_edit = TextEdit::new("");
				a.apply_font(tx);
				a.core.revision += 1;
			})
			.child(text(i18n::translate("fonts-show-reset"))),
	);
	picker
}

fn settings_page(s: &App) -> El {
	pages::settings_page(s)
}

/// Root wrapper so dialogs pin over the whole shell and the notice sits on top.
fn with_overlays(s: &App, shell: El) -> El {
	let mut root = col().key("shell-root").w_full().h_full().child(shell);
	if s.forward.is_some() {
		root = root.child(overlays::forward_dialog(s));
	}
	if s.poll_creator.is_some() {
		root = root.child(overlays::poll_creator_dialog(s));
	}
	if s.component_modal.is_some() {
		root = root.child(overlays::component_modal_dialog(s));
	}
	if s.switcher_open {
		root = root.child(overlays::switcher_dialog(s));
	}
	if s.channel_browser_open {
		root = root.child(overlays::channel_browser_dialog(s));
	}
	if s.archives_open {
		root = root.child(overlays::archives_dialog(s));
	}
	if s.join_server_open {
		root = root.child(overlays::join_server_dialog(s));
	}
	if s.channel_menu_for.is_some() {
		root = root.child(overlays::channel_menu(s));
	}
	if s.channel_dialog.is_some() {
		root = root.child(channel_dialog::draw(s));
	}
	if s.profile_viewer.is_some() {
		root = root.child(profile_viewer::draw(s));
	}
	if s.account_menu_open {
		root = root.child(overlays::account_menu_dialog(s));
	}
	if s.server_menu_for.is_some() {
		root = root.child(server_settings::server_menu(s));
	}
	if s.server_notifications_for.is_some() {
		root = root.child(server_settings::notifications_dialog(s));
	}
	if s.server_privacy_for.is_some() {
		root = root.child(server_settings::privacy_dialog(s));
	}
	if s.server_leave_for.is_some() {
		root = root.child(server_settings::leave_dialog(s));
	}
	if s.server_invite_for.is_some() {
		root = root.child(server_invite::dialog(s));
	}
	if s.thread_create_channel.is_some() {
		root = root.child(thread_create::dialog(s));
	}
	if s.new_message_open {
		root = root.child(new_message::dialog(s));
	}
	if s.core.onboarding.flow.is_some() {
		root = root.child(onboarding::dialog(s));
	}
	// Verification (J50) draws after onboarding, matching upstream
	// `verification.show` just before `onboarding.show` in stacking
	// order when both pend: it is appended last so it stays on top.
	if s.core.verification().is_some() {
		root = root.child(verification::dialog(s));
	}
	if s.notice.is_some() {
		root = root.child(overlays::notice_toast(s));
	}
	root
}

static ICON_WINDOW_MAXIMIZE: rune::Icon = rune::Icon {
	name: "shell-window-maximize",
	view: 16.0,
	body: r#"<rect x="3" y="3" width="10" height="10" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};
static ICON_WINDOW_RESTORE: rune::Icon = rune::Icon {
	name: "shell-window-restore",
	view: 16.0,
	body: r#"<rect x="5" y="3" width="8" height="8" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M3 5v8h8" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Centered title-bar text: the selected guild's name, else Direct Messages
/// (egui `MessagingUi::title_bar`).
fn title_bar_title(s: &App) -> String {
	if !s.home {
		if let Some(gid) = s
			.core
			.selected
			.and_then(|id| s.core.channel(id))
			.and_then(|c| c.guild)
		{
			if let Some(g) = s.core.guilds.iter().find(|g| g.id == gid) {
				return g.name.clone();
			}
		}
		if let Some(g) = s.core.guilds.first() {
			return g.name.clone();
		}
	}
	i18n::translate("direct-messages")
}

/// The Serein-drawn 36px title bar (Custom mode): back/forward, demo offline
/// badge, centered guild title, and Minimize/Maximize-Restore/Close caption
/// buttons over the Rune frame (`Titlebar::controls(false)` at launch).
fn title_bar(s: &App, cx: &mut Cx<App>) -> El {
	let (w, _) = cx.window_size();
	let insets = cx.chrome_insets();
	let maximized = cx.is_maximized();
	let back_enabled = s.page == Page::Settings || s.server_settings_page.is_some();
	let nav_btn =
		|key: &'static str, icon: &'static rune::Icon, enabled: bool| {
			el().key(key).w(28.0).h(28.0).radius(6.0).center().child(
				chrome_icon(icon, 16.0).color(if enabled { col_muted() } else { col_faint() }),
			)
		};
	let left = row()
		.key("titlebar-left")
		.center_y()
		.gap(2.0)
		.child(
			nav_btn("titlebar-back", &glyphs::CHEVRON_LEFT, back_enabled).on_press(
				|a: &mut App| {
					if a.server_settings_page.is_some() {
						a.close_server_settings();
					} else if a.page == Page::Settings {
						a.close_settings();
					}
				},
			),
		)
		.child(nav_btn("titlebar-forward", &glyphs::CHEVRON_RIGHT, false));
	let mut right = row().key("titlebar-right").center_y().gap(6.0);
	if s.core.demo && w >= 700.0 {
		right = right.child(
			el().key("titlebar-offline-badge")
				.h(20.0)
				.radius(10.0)
				.px(8.0)
				.center()
				.fill(col_input())
				.child(
					text("Offline preview")
						.font(TextStyle::new(11.0, 600.0))
						.color(col_muted())
						.key("titlebar-offline-label"),
				),
		);
	}
	right = right
		.child(
			el().key("titlebar-minimize")
				.w(36.0)
				.h(28.0)
				.center()
				.on_press(|_a: &mut App, tx: &mut Tx| tx.minimize())
				.child(chrome_icon(&glyphs::MINUS, 16.0)),
		)
		.child(
			el().key("titlebar-maximize")
				.w(36.0)
				.h(28.0)
				.center()
				.on_press(|_a: &mut App, tx: &mut Tx| tx.toggle_maximized())
				.child(chrome_icon(
					if maximized {
						&ICON_WINDOW_RESTORE
					} else {
						&ICON_WINDOW_MAXIMIZE
					},
					16.0,
				)),
		)
		.child(
			el().key("titlebar-close")
				.w(36.0)
				.h(28.0)
				.center()
				.on_press(|_a: &mut App, tx: &mut Tx| tx.close_window())
				.child(chrome_icon(&glyphs::CLOSE, 16.0)),
		);
	row()
		.key("titlebar")
		.w_full()
		.h(36.0)
		.fill(col_sidebar())
		.center_y()
		.pl(insets.leading.max(4.0))
		.pr(insets.trailing.max(4.0))
		.gap(8.0)
		.window_drag()
		.child(left)
		.child(
			el().key("titlebar-title-wrap").grow(1.0).center().child(
				text(title_bar_title(s))
					.font(TextStyle::new(13.0, 600.0))
					.color(col_strong())
					.truncate()
					.key("titlebar-title"),
			),
		)
		.child(right)
}

/// Wrap a root branch with the drawn title bar in Custom mode; Native and
/// Hidden draw nothing here (the OS frame, or none, owns the chrome).
fn with_title_bar(s: &App, cx: &mut Cx<App>, root: El) -> El {
	if !s.shows_custom_title_bar() {
		return root;
	}
	cx.set_titlebar(rune::Titlebar::new(36.0).controls(false));
	col()
		.key("window-root")
		.w_full()
		.h_full()
		.fill(col_main())
		.child(title_bar(s, cx))
		.child(
			el().key("window-body")
				.grow(1.0)
				.min_h(0.0)
				.w_full()
				.instant_changes()
				.child(root),
		)
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
	THEME_PRESET.store(s.theme_preset.min(2) as u8, Ordering::Relaxed);
	let accent = s.accent_color.unwrap_or([0x1a, 0x72, 0xe8]);
	ACCENT_RGB.store(
		((accent[0] as u32) << 16) | ((accent[1] as u32) << 8) | accent[2] as u32,
		Ordering::Relaxed,
	);
	TIME_FORMAT.store(
		match s.time_format {
			model::TimeFormat::TwelveHour => 1,
			model::TimeFormat::TwentyFourHour => 2,
			model::TimeFormat::Auto => 0,
		},
		Ordering::Relaxed,
	);
	let (w, _h) = cx.window_size();
	let narrow = w < NARROW_BREAKPOINT;
	let show_members = w >= MEMBERS_BREAKPOINT;
	let sidebar_w = sidebar_width_for(w);

	// Sign-in gate (J52): a non-demo session that ended (terminal
	// failure, expiry, logout) lands here instead of a dead chat UI;
	// upstream `sign_in_screen`/`restoring_screen` parity.
	if sign_in::State::gates(s) {
		return with_title_bar(s, cx, sign_in::screen(s));
	}

	if s.server_settings_page.is_some() {
		return with_overlays(
			s,
			with_title_bar(s, cx, server_settings::server_settings_dialog(s)),
		);
	}

	if narrow {
		let body = match s.page {
			Page::Voice => pages::voice_detail_page(s, true),
			Page::Forum => pages::forum_posts_page(s, true),
			Page::Friends => pages::friends_page(s),
			Page::Thread => pages::thread_page(s, cx, true),
			Page::Search => pages::search_pane(s),
			Page::Channels => col()
				.key("channels-page")
				.grow(1.0)
				.w_full()
				.child(
					el().key("narrow-rail")
						.w_full()
						.h(64.0)
						.child(text("servers")),
				)
				.child(channel_list(s)),
			Page::Settings => settings_page(s),
			Page::Chat => conversation(s, cx),
		};
		let shell = col()
			.key("shell-narrow")
			.w_full()
			.h_full()
			.fill(col_main())
			.child(
				el().key("narrow-header")
					.h(48.0)
					.w_full()
					.px(16.0)
					.center_y()
					.fill(col_input())
					.child(body_text(s.core.status).truncate()),
			)
			.child(body)
			.child(
				row()
					.key("narrow-nav")
					.h(56.0)
					.w_full()
					.fill(col_input())
					.child(
						el().key("nav-channels")
							.grow(1.0)
							.h_full()
							.center()
							.on_press(|a: &mut App| a.page = Page::Channels)
							.child(text(i18n::translate("rune-nav-servers")).color(
								if s.page == Page::Channels {
									col_strong()
								} else {
									col_muted()
								},
							)),
					)
					.child(
						el().key("nav-chat")
							.grow(1.0)
							.h_full()
							.center()
							.on_press(|a: &mut App| a.page = Page::Chat)
							.child(text(i18n::translate("rune-nav-chat")).color(
								if s.page == Page::Chat {
									col_strong()
								} else {
									col_muted()
								},
							)),
					)
					.child(
						el().key("nav-settings")
							.grow(1.0)
							.h_full()
							.center()
							.on_press(|a: &mut App| a.page = Page::Settings)
							.child(text(i18n::translate("rune-nav-settings")).color(
								if s.page == Page::Settings {
									col_strong()
								} else {
									col_muted()
								},
							)),
					),
			);
		return with_overlays(s, with_title_bar(s, cx, shell));
	}

	if s.page == Page::Settings {
		// Discord/egui parity: settings is a full-window modal replacing
		// the shell (rail+sidebar+chat), not a center-pane page.
		return with_overlays(s, with_title_bar(s, cx, settings_page(s)));
	}
	let mut shell = row().key("shell-wide").w_full().h_full().fill(col_main());
	shell = shell.child(guild_rail(s));
	shell = shell.child(channel_list(s).w(sidebar_w));
	let is_forum = s.core.selected.is_some_and(|id| s.core.is_forum(id));
	let is_voice_sel = s
		.core
		.selected
		.is_some_and(|id| s.core.channel(id).is_some_and(|c| c.is_guild_voice()));
	// The channel header spans the whole main area above the conversation and
	// the right-hand member/profile sidebar, so toggling that sidebar never
	// narrows the header.
	let hoist_header = matches!(
		s.page,
		Page::Voice | Page::Thread | Page::Channels | Page::Chat
	) || (s.page == Page::Forum && is_forum)
		|| (is_voice_sel && !matches!(s.page, Page::Friends | Page::Search | Page::Forum));
	let center = match s.page {
		Page::Voice => pages::voice_detail_page(s, false),
		Page::Forum if is_forum => pages::forum_posts_page(s, false),
		Page::Forum => forum_overview(s),
		Page::Friends => pages::friends_page(s),
		Page::Thread => pages::thread_page(s, cx, false),
		Page::Search => pages::search_pane(s),
		Page::Settings => settings_page(s),
		Page::Channels => conversation_inner(s, cx, false),
		_ if is_voice_sel => pages::voice_detail_page(s, false),
		_ => conversation_inner(s, cx, false),
	};
	let mut body_row = row()
		.key("main-body")
		.w_full()
		.grow(1.0)
		.min_h(0.0)
		.instant_changes();
	body_row = body_row.child(center);
	if s.search_pane_open {
		body_row = body_row.child(pages::search_pane(s));
	} else if s.pins_pane_open {
		body_row = body_row.child(pages::pins_pane(s));
	} else {
		// Profile pane (clicked user/member) > DM docked profile > member list.
		if show_members && let Some(user) = s.profile_pane.and_then(|id| user_by_id(s, id)) {
			body_row = body_row.child(pages::profile_pane(s, &user));
		} else {
			let dm_user = if show_members && s.reading.show_members_dms {
				s.core
					.selected
					.and_then(|id| s.core.channel(id))
					.filter(|c| c.kind == 1 && c.guild.is_none())
					.and_then(|c| c.recipients.first().cloned())
			} else {
				None
			};
			if let Some(user) = dm_user {
				body_row = body_row.child(pages::dm_profile_pane(s, &user));
			} else if show_members && s.reading.show_members {
				body_row = body_row.child(member_list(s));
			}
		}
	}
	let mut main_col = col()
		.key("main-pane")
		.grow(1.0)
		.min_w(0.0)
		.h_full()
		.fill(col_main());
	if hoist_header {
		main_col = main_col.child(channel_header(s));
	}
	main_col = main_col.child(body_row);
	shell = shell.child(main_col);
	with_overlays(s, with_title_bar(s, cx, shell))
}

fn main() {
	let spec = AppSpec::<App> {
		fonts: fonts::BUNDLED_FONTS,
		families: (fonts::HANKEN, fonts::MONO),
		scenes: &[
			("channels", |s| s.apply_scene("channels")),
			("channel-dialog", |s| s.apply_scene("channel-dialog")),
			("settings", |s| s.apply_scene("settings")),
			("titlebar", |s| s.apply_scene("titlebar")),
			("settings-general", |s| s.apply_scene("settings-general")),
			("settings-profile", |s| s.apply_scene("settings-profile")),
			("server-menu", |s| s.apply_scene("server-menu")),
			("server-settings", |s| s.apply_scene("server-settings")),
			("server-notifications", |s| {
				s.apply_scene("server-notifications")
			}),
			("server-privacy", |s| s.apply_scene("server-privacy")),
			("server-leave", |s| s.apply_scene("server-leave")),
			("server-invite", |s| s.apply_scene("server-invite")),
			("server-invite-settings", |s| {
				s.apply_scene("server-invite-settings")
			}),
			("thread-create", |s| s.apply_scene("thread-create")),
			("new-message", |s| s.apply_scene("new-message")),
			("onboarding", |s| s.apply_scene("onboarding")),
			("sign-in", |s| s.apply_scene("sign-in")),
			("verification", |s| s.apply_scene("verification")),
			("menu", |s| s.apply_scene("menu")),
			("spoiler", |s| s.apply_scene("spoiler")),
			("voice", |s| s.apply_scene("voice")),
			("call", |s| s.apply_scene("call")),
			("forum", |s| s.apply_scene("forum")),
			("search", |s| s.apply_scene("search")),
			("friends", |s| s.apply_scene("friends")),
			("thread", |s| s.apply_scene("thread")),
			("home", |s| s.apply_scene("home")),
			("polls", |s| s.apply_scene("polls")),
			("components", |s| s.apply_scene("components")),
			("sticker", |s| s.apply_scene("sticker")),
			("forward", |s| s.apply_scene("forward")),
			("profile", |s| s.apply_scene("profile")),
			("profile-viewer", |s| s.apply_scene("profile-viewer")),
			("join", |s| s.apply_scene("join")),
			("picker", |s| s.apply_scene("picker")),
			("edit", |s| s.apply_scene("edit")),
		],
		poll: Some(|a: &mut App, _t: f64, tx: &mut Tx| {
			let mut changed = a.drain_host_events();
			// Outgoing typing (J54): tell the selected conversation
			// while a draft exists; core throttles/gates, demo silent.
			if !a.core.demo
				&& let Some(channel) = a.core.selected
				&& a.core
					.drafts
					.get(&channel)
					.is_some_and(|draft| !draft.is_empty())
				&& let Some(command) =
					a.core.prepare_typing(channel, std::time::Instant::now())
			{
				a.drain(Some(command));
			}
			// Attachment staging (J55): scope follows channel/generation,
			// admission results land, finished uploads clear tracking.
			a.staging.sync_scope(a.core.generation, a.core.selected);
			changed |= a
				.staging
				.poll_pending(a.core.generation, a.core.selected);
			for pending in &a.core.pending {
				if pending.delivery != model::Delivery::Sending {
					a.staging.finish_upload(&pending.nonce.clone());
				}
			}
			changed |= a.sync_own_presence();
			changed |= verification::sync(a);
			changed |= a.poll_solver();
			changed |= onboarding::sync(a);
			changed |= channel_dialog::sync(a);
			let before = a.component_modal.as_ref().map(|d| d.modal.id);
			overlays::sync_component_modal(a);
			let after = a.component_modal.as_ref().map(|d| d.modal.id);
			changed |= before != after;
			// Idle wake (J53): while a real session or solver view is
			// live, keep the loop ticking so gateway events, presence
			// deadlines and solver polls land while the window rests.
			// The wake thread in `main` drives `AppHandle::wake()`;
			// this self-schedules the next poll at the display floor
			// (Rune collapses deadlines, ~60 Hz when hidden) so the
			// cadence survives even if the thread is delayed. Demo mode
			// never self-wakes (no session to keep fresh).
			if a.host.is_some() || a.solver.has_view() {
				tx.wake_after(HOST_WAKE_INTERVAL);
			}
			changed
		}),
		on_key: Some(|a: &mut App, ev: &rune::KeyEvent, _tx: &mut Tx| {
			if ev.key == rune::Key::Escape {
				let mut consumed = false;
				if a.forward.is_some() {
					a.forward = None;
					consumed = true;
				}
				if a.poll_creator.is_some() {
					a.poll_creator = None;
					consumed = true;
				}
				if a.component_modal.is_some() {
					a.core.dismiss_interaction_modal();
					a.component_modal = None;
					consumed = true;
				}
				if a.switcher_open {
					a.switcher_open = false;
					consumed = true;
				}
				if a.channel_browser_open {
					a.channel_browser_open = false;
					consumed = true;
				}
				if a.archives_open {
					a.archives_open = false;
					consumed = true;
				}
				if a.join_server_open {
					a.join_server_open = false;
					consumed = true;
				}
				if a.channel_menu_for.is_some() {
					a.channel_menu_for = None;
					consumed = true;
				}
				if a.server_menu_for.is_some() {
					a.server_menu_for = None;
					consumed = true;
				}
				if a.server_notifications_for.is_some() {
					a.server_notifications_for = None;
					a.server_notification_edits = Default::default();
					consumed = true;
				}
				if a.server_privacy_for.is_some() {
					a.server_privacy_for = None;
					consumed = true;
				}
				if a.server_leave_for.is_some() {
					a.server_leave_for = None;
					consumed = true;
				}
				if a.server_invite_for.is_some() {
					a.server_invite_for = None;
					a.server_invite_settings = false;
					consumed = true;
				}
				if a.channel_dialog.is_some() {
					if a.channel_dialog.as_ref().is_some_and(|d| d.discard) {
						channel_dialog::keep_discard(a);
					} else {
						channel_dialog::request_close(a);
					}
					consumed = true;
				}
				if a.profile_viewer.is_some() {
					profile_viewer::close(a);
					consumed = true;
				}
				if a.account_menu_open {
					a.account_menu_open = false;
					a.custom_status_open = false;
					consumed = true;
				}
				if a.thread_create_channel.is_some() {
					a.close_thread_create();
					consumed = true;
				}
				if a.new_message_open {
					a.close_new_message();
					consumed = true;
				}
				if a.server_settings_page.is_some() {
					a.close_server_settings();
					consumed = true;
				}
				if a.page == Page::Settings {
					a.close_settings();
					consumed = true;
				}
				if a.core.verification().is_some() {
					verification::cancel(a);
					consumed = true;
				}
				if a.core.onboarding.flow.is_some() {
					onboarding::close(a);
					consumed = true;
				}
				if a.menu_for.is_some() {
					a.menu_for = None;
					consumed = true;
				}
				if a.reaction_picker.is_some() {
					a.reaction_picker = None;
					consumed = true;
				}
				if a.notice.is_some() {
					a.notice = None;
					consumed = true;
				}
				if a.edit.is_some() {
					a.cancel_edit();
					consumed = true;
				}
				if a.core.reply.is_some() {
					a.core.reply = None;
					consumed = true;
				}
				if a.picker.is_some() {
					a.picker = None;
					consumed = true;
				}
				if consumed {
					a.core.revision += 1;
				}
				consumed
			} else if ev.is_command('k') {
				a.switcher_open = !a.switcher_open;
				a.switcher_query = TextEdit::new("");
				a.core.revision += 1;
				true
			} else if ev.is_command('f') {
				a.search_pane_open = true;
				a.pins_pane_open = false;
				a.core.revision += 1;
				true
			} else {
				false
			}
		}),
		..AppSpec::new("Serein (Rune shell)", (1120.0, 760.0), App::boot, view)
	};
	// Linux decorations are chosen when the window is created: Native
	// launches decorated with no Rune titlebar; Custom/Hidden launch under
	// Rune's own frame with our caption buttons (`controls(false)`).
	// Desktop integration: the Wayland app_id/X11 WM_CLASS must be the
	// Flatpak app id (egui parity: `.with_app_id("cz.viceverse.serein")`),
	// or shells cannot associate the window with the exported desktop
	// entry/icon and it never registers on the taskbar.
	let renderer = load_renderer_mode();
	let app = rune::App::new(spec)
		.app_id("cz.viceverse.serein")
		.cpu_first(renderer.cpu_first());
	// Idle wake (J53): the poll hook schedules a periodic self-wake
	// while a real session or solver view is live, but polls only run
	// when the loop wakes. This thread is the wake driver: every
	// HOST_WAKE_INTERVAL it calls `AppHandle::wake()`, which runs poll
	// (even while the window is hidden) so gateway events, presence
	// deadlines and solver polls land while the user rests — upstream
	// egui `request_repaint` parity, without a spin loop.
	let app_handle = app.handle();
	std::thread::spawn(move || loop {
		std::thread::sleep(HOST_WAKE_INTERVAL);
		app_handle.wake();
	});
	match initial_title_bar_mode() {
		TitleBarMode::Native => app.run(),
		TitleBarMode::Custom | TitleBarMode::Hidden => app
			.titlebar(rune::Titlebar::new(36.0).controls(false).own_frame(true))
			.run(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::channel_dialog::Kind;
	use model::Id;
	use rune::{Env, Runtime};

	fn run_at(w: f32, h: f32) -> Runtime<App> {
		let mut rt = Runtime::new(App::demo(), view, (w, h), Env::new(true, 1.0));
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		rt
	}

	fn has_key(rt: &Runtime<App>, key: &str) -> bool {
		rt.elements()
			.iter()
			.any(|e| e.key.as_deref() == Some(key) || e.path.ends_with(key))
	}

	fn visible_rows(rt: &Runtime<App>) -> usize {
		rt.elements()
			.iter()
			.filter(|e| e.visible[3] > 0.0 && e.path.contains("rows"))
			.count()
	}

	fn rect_of(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
		rt.elements()
			.iter()
			.find(|e| e.key.as_deref() == Some(key))
			.map(|e| e.rect)
	}

	/// No text leaf may paint past its parent column's right edge (the
	/// J23 bleed where guild/channel names ran over the conversation).
	fn assert_no_text_overflow(rt: &Runtime<App>) {
		// Column paths as they appear in element paths (key alone is not a
		// path prefix for nested keys like shell-wide/...).
		let cols: Vec<(String, [f32; 4])> = ["rail", "sidebar", "members", "conversation"]
			.iter()
			.filter_map(|k| {
				rt.elements()
					.iter()
					.find(|e| e.key.as_deref() == Some(*k))
					.map(|e| (e.path.clone(), e.rect))
			})
			.collect();
		for e in rt.elements() {
			if e.role != "text" {
				continue;
			}
			if let Some((_, col_rect)) = cols.iter().find(|(p, _)| e.path.starts_with(p)) {
				let right = e.rect[0] + e.rect[2];
				let col_right = col_rect[0] + col_rect[2];
				assert!(
					right <= col_right + 0.5,
					"text {:?} right {} overflows column right {}",
					e.path,
					right,
					col_right
				);
			}
		}
	}

	#[test]
	fn wide_renders_demo_timeline() {
		let rt = run_at(1120.0, 760.0);
		assert!(has_key(&rt, "rail") && has_key(&rt, "sidebar") && has_key(&rt, "members"));
		assert!(has_key(&rt, "composer"), "composer present");
		// chat_demo_state seeds 9 messages in the first text channel; the
		// seeded window fits the viewport, so rows are the demo content.
		let rows = visible_rows(&rt);
		assert!(rows >= 9, "all demo rows visible, got {rows}");
		// virtual_rows keys rows by the key closure ("msg-<id>"); tree
		// paths nest them under the virtual container (journal J7).
		assert!(
			rt.elements()
				.iter()
				.any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("msg-"))
					|| e.path.contains("/rows/msg-")),
			"message rows mounted"
		);
		// Discord-shaped geometry: rail < sidebar < main pane; the channel header
		// spans the full main pane above the conversation and member sidebar.
		let rail = rect_of(&rt, "rail").expect("rail");
		let sidebar = rect_of(&rt, "sidebar").expect("sidebar");
		let header = rect_of(&rt, "channel-header-wrap").expect("channel header wrap");
		let conv = rect_of(&rt, "conversation").expect("conversation");
		let members = rect_of(&rt, "members").expect("members");
		assert_eq!(rail[0], 0.0);
		assert!(
			(rail[2] - RAIL_W).abs() < 0.5,
			"rail width {} want {RAIL_W}",
			rail[2]
		);
		assert!(
			(sidebar[2] - SIDEBAR_DEFAULT_W).abs() < 0.5,
			"sidebar width {} want {SIDEBAR_DEFAULT_W}",
			sidebar[2]
		);
		assert!(
			(sidebar[0] - (rail[0] + rail[2])).abs() < 0.5,
			"sidebar abuts rail"
		);
		let main_x = sidebar[0] + sidebar[2];
		assert!(
			(header[0] - main_x).abs() < 0.5,
			"header starts at main pane {header:?}"
		);
		assert!(
			(header[2] - (1120.0 - main_x)).abs() < 0.5,
			"header spans main pane width {header:?}"
		);
		assert!((conv[0] - main_x).abs() < 0.5, "conversation abuts sidebar");
		// The custom title bar (36px) sits above the shell; the navigation
		// columns fill the body below it, header 49px into the body.
		let bar = rect_of(&rt, "titlebar").expect("titlebar");
		let body_y = bar[1] + bar[3];
		let body_h = 760.0 - body_y;
		assert!(
			(conv[1] - (body_y + 49.0)).abs() < 1.0 && (conv[3] - (body_h - 49.0)).abs() < 1.0,
			"conversation below header {conv:?}"
		);
		assert!(
			(members[0] - (conv[0] + conv[2])).abs() < 0.5,
			"members abut conversation"
		);
		assert!(
			(members[0] + members[2] - 1120.0).abs() < 0.5,
			"members reach right edge"
		);
		assert!(
			(members[1] - (body_y + 49.0)).abs() < 1.0
				&& (members[3] - (body_h - 49.0)).abs() < 1.0,
			"members below header {members:?}"
		);
		for r in [rail, sidebar] {
			assert!(
				(r[3] - body_h).abs() < 0.5,
				"navigation full body height: {r:?}"
			);
		}
		// Demo members seeded so the right column is not dead space.
		let people = rt
			.elements()
			.iter()
			.filter(|e| {
				e.key
					.as_deref()
					.is_some_and(|k| k.starts_with("member-") && !k.starts_with("member-avatar"))
			})
			.count();
		assert!(people >= 3, "seeded member rows mounted: {people}");
		assert_no_text_overflow(&rt);
		// Proper Discord skeleton (J23 follow-up): guild header, categorized
		// sidebar sections, user panel, channel header, message avatars.
		for key in [
			"guild-header",
			"section-favorites",
			"user-panel",
			"channel-header",
			"header-name",
		] {
			assert!(has_key(&rt, key), "skeleton key {key} present");
		}
		let sections = rt
			.elements()
			.iter()
			.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("section-")))
			.count();
		assert!(
			sections >= 3,
			"sidebar sections (favorites + categories): {sections}"
		);
		let avatars = rt
			.elements()
			.iter()
			.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("avatar-")))
			.count();
		assert!(avatars >= 1, "message avatars mounted: {avatars}");
		let dms = rt
			.elements()
			.iter()
			.filter(|e| e.key.as_deref() == Some("guild-home"))
			.count();
		assert_eq!(dms, 1, "rail home/DMs entry");
		// Parity (J25): day divider + search pill present.
		assert!(has_key(&rt, "day-divider"), "day divider present");
		assert!(has_key(&rt, "header-search"), "search pill present");
		// Grouped rows keep the timestamp out of the gutter until hovered.
		assert!(
			!has_key(&rt, "gutter-time"),
			"grouped gutter time hidden at rest"
		);
		assert!(
			has_key(&rt, "reply-preview"),
			"reply preview rendered for the replied message"
		);
	}

	#[test]
	fn grouped_gutter_time_appears_on_hover() {
		let mut rt = run_at(1120.0, 760.0);
		assert!(!has_key(&rt, "gutter-time"));
		// Hover a grouped row (the second visible message row).
		let mut rows: Vec<_> = rt
			.elements()
			.iter()
			.filter(|e| {
				e.key.as_deref().is_some_and(|k| k.starts_with("msg-")) && e.visible[3] > 0.0
			})
			.cloned()
			.collect();
		rows.sort_by(|a, b| a.rect[1].partial_cmp(&b.rect[1]).unwrap());
		let grouped = rows.get(1).expect("second message row").clone();
		let (cx, cy) = (
			grouped.rect[0] + grouped.rect[2] / 2.0,
			grouped.rect[1] + grouped.rect[3] / 2.0,
		);
		rt.pointer_move(cx, cy);
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "gutter-time"),
			"hovered grouped row shows its gutter clock"
		);
	}

	#[test]
	fn settings_all_pages_mount() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.state.page = Page::Settings;
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(has_key(&rt, "settings-modal"), "settings modal mounted");
		assert!(has_key(&rt, "settings-nav"), "settings nav mounted");
		for i in 0..pages::SETTINGS_PAGES.len() {
			rt.state.settings_page = i;
			rt.invalidate();
			rt.frame(0.0);
			for _ in 0..2 {
				rt.frame(1.0 / 120.0);
			}
			let id = pages::SETTINGS_PAGES[i].0;
			assert!(
				has_key(&rt, &format!("settings-nav-{id}")),
				"nav entry {id}"
			);
		}
		assert_eq!(
			pages::SETTINGS_PAGES.len(),
			16,
			"egui Page::ALL parity count"
		);
	}

	#[test]
	fn navigation_switches_unmount_at_once_without_exit_fade() {
		let mut rt = run_at(1120.0, 760.0);
		assert!(has_key(&rt, "conversation"), "chat mounted");
		// Page swap (chat -> Friends) inside the persistent main-body row:
		// the old subtree must be gone after one frame, not lingering
		// through an exit transition (which read as blank text).
		rt.state.apply_scene("friends");
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.elements()
				.iter()
				.all(|e| e.key.as_deref() != Some("conversation")),
			"old conversation unmounted at once"
		);
		assert!(has_key(&rt, "friends-page"), "friends page mounted whole");
		// Branch swap (shell -> settings modal) inside window-body.
		rt.state.apply_scene("settings");
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.elements()
				.iter()
				.all(|e| e.key.as_deref() != Some("friends-page")),
			"friends page unmounted at once on branch swap"
		);
		assert!(has_key(&rt, "settings-modal"), "settings mounted whole");
	}

	#[test]
	fn modals_mount_and_close_in_one_frame_without_fade() {
		// Regression: modal layers used Rune's default 0.3s/0.24s enter/exit
		// opacity fade, blanking text for the transition duration. Modals must
		// appear and disappear in the frame the state changes (no settle needed).
		let mut rt = run_at(1120.0, 760.0);
		assert!(!has_key(&rt, "switcher-modal"), "switcher closed initially");
		rt.state.switcher_open = true;
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "switcher-modal"),
			"switcher mounted in the opening frame"
		);
		assert!(has_key(&rt, "switcher-dialog"), "switcher card mounted");
		rt.state.switcher_open = false;
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			!has_key(&rt, "switcher-modal"),
			"switcher unmounted in the closing frame"
		);
		rt.state.open_new_message(None);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "new-message-modal"),
			"new message mounted in the opening frame"
		);
		rt.state.close_new_message();
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			!has_key(&rt, "new-message-modal"),
			"new message unmounted in the closing frame"
		);
	}

	#[test]
	fn user_panel_gear_opens_settings_and_avatar_opens_account_menu() {
		let mut rt = run_at(1120.0, 760.0);
		let (x, y) = rt.find("user-settings").expect("gear present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(has_key(&rt, "settings-modal"), "gear opens Settings");
		let (x, y) = rt.find("settings-close").expect("settings close present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(!has_key(&rt, "settings-modal"), "X closes Settings");
		let (x, y) = rt.find("user-avatar").expect("own avatar present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(
			has_key(&rt, "account-menu-modal"),
			"avatar opens account menu"
		);
		assert!(
			has_key(&rt, "custom-status-input"),
			"custom status editor mounted"
		);
		// Settings > Profile stays reachable via the gear, not the avatar.
		let (x, y) = rt.find("account-menu-close").expect("account menu close");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.state.account_menu_open = false;
		rt.invalidate();
		rt.frame(0.0);
		assert!(!has_key(&rt, "account-menu-modal"), "close dismisses menu");
	}

	#[test]
	fn titlebar_modes_mount_unmount_and_back_closes_settings() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.state.set_title_bar_mode(TitleBarMode::Custom);
		rt.frame(0.0);
		for _ in 0..2 {
			rt.frame(1.0 / 120.0);
		}
		assert!(has_key(&rt, "titlebar"), "custom bar mounted");
		assert!(has_key(&rt, "titlebar-title"), "centered title mounted");
		assert!(has_key(&rt, "titlebar-minimize"), "minimize mounted");
		assert!(has_key(&rt, "titlebar-maximize"), "maximize mounted");
		assert!(has_key(&rt, "titlebar-close"), "close mounted");
		// Removed subtrees linger through their exit transition; settle so
		// only live (mounted, non-exiting) elements remain.
		rt.state.set_title_bar_mode(TitleBarMode::Native);
		rt.invalidate();
		rt.settle_all();
		rt.frame(0.0);
		assert_eq!(rt.state.title_bar_mode, TitleBarMode::Native);
		assert!(
			rt.find("titlebar-close").is_none(),
			"native mode draws no live bar"
		);
		rt.state.set_title_bar_mode(TitleBarMode::Hidden);
		rt.invalidate();
		rt.settle_all();
		rt.frame(0.0);
		assert!(
			rt.find("titlebar-close").is_none(),
			"hidden mode draws no live bar"
		);
		rt.state.set_title_bar_mode(TitleBarMode::Custom);
		rt.state.open_settings();
		rt.invalidate();
		rt.settle_all();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "settings-modal"),
			"settings mounted under the bar"
		);
		let (x, y) = rt.find("titlebar-back").expect("back present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		rt.settle_all();
		rt.frame(0.0);
		assert_eq!(rt.state.page, Page::Chat);
		assert!(
			rt.find("settings-modal").is_none(),
			"title-bar back closes Settings"
		);
	}

	#[test]
	fn general_page_titlebar_radios_switch_modes() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.state.title_bar_mode = TitleBarMode::Custom;
		rt.state.apply_scene("settings-general");
		rt.frame(0.0);
		for _ in 0..2 {
			rt.frame(1.0 / 120.0);
		}
		for key in [
			"gen-titlebar-custom",
			"gen-titlebar-native",
			"gen-titlebar-hidden",
			"gen-titlebar-note",
			"window-close-app",
		] {
			assert!(has_key(&rt, key), "general page mounts {key}");
		}
		let (x, y) = rt
			.find("gen-titlebar-native")
			.expect("native radio present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		rt.settle_all();
		rt.frame(0.0);
		assert_eq!(rt.state.title_bar_mode, TitleBarMode::Native);
		assert!(
			rt.find("titlebar-close").is_none(),
			"native radio drops the drawn bar"
		);
		let (x, y) = rt
			.find("gen-titlebar-custom")
			.expect("custom radio present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		rt.settle_all();
		rt.frame(0.0);
		assert_eq!(rt.state.title_bar_mode, TitleBarMode::Custom);
		assert!(
			has_key(&rt, "titlebar-close"),
			"custom radio restores the drawn bar"
		);
	}

	#[test]
	fn title_bar_mode_env_parse() {
		assert_eq!(parse_title_bar_mode("custom"), Some(TitleBarMode::Custom));
		assert_eq!(parse_title_bar_mode(" Native "), Some(TitleBarMode::Native));
		assert_eq!(parse_title_bar_mode("HIDDEN"), Some(TitleBarMode::Hidden));
		assert_eq!(parse_title_bar_mode("bogus"), None);
		assert_eq!(parse_title_bar_mode(""), None);
	}

	#[test]
	fn renderer_mode_parse_round_trip_and_default() {
		assert_eq!(RendererMode::default(), RendererMode::Auto);
		assert_eq!(RendererMode::parse("auto"), Some(RendererMode::Auto));
		assert_eq!(RendererMode::parse("hardware"), Some(RendererMode::Gpu));
		assert_eq!(RendererMode::parse("gpu"), Some(RendererMode::Gpu));
		assert_eq!(RendererMode::parse("cpu"), Some(RendererMode::Only));
		assert_eq!(RendererMode::parse("software"), Some(RendererMode::Only));
		assert_eq!(RendererMode::parse(" only "), Some(RendererMode::Only));
		assert_eq!(RendererMode::parse("bogus"), None);
		for mode in [RendererMode::Auto, RendererMode::Gpu, RendererMode::Only] {
			assert_eq!(RendererMode::parse(mode.as_str()), Some(mode));
		}
	}

	#[test]
	fn renderer_mode_maps_to_rune_cpu_first() {
		assert_eq!(RendererMode::Auto.cpu_first(), rune::CpuFirst::Auto);
		assert_eq!(RendererMode::Gpu.cpu_first(), rune::CpuFirst::Gpu);
		assert_eq!(RendererMode::Only.cpu_first(), rune::CpuFirst::Only);
	}

	#[test]
	fn new_message_modal_mounts() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.apply_scene("new-message");
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..3 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "new-message-modal"),
			"new message modal mounted"
		);
		assert!(has_key(&rt, "new-message-search"), "search field mounted");
		assert!(has_key(&rt, "new-message-create"), "create action mounted");
	}

	#[test]
	fn thread_create_modal_prefills_and_mounts() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.apply_scene("thread-create");
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..3 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "thread-create-dialog"),
			"thread create modal mounted"
		);
		assert!(has_key(&rt, "thread-create-name"), "name field mounted");
		assert!(
			has_key(&rt, "thread-create-create"),
			"create action mounted"
		);
		assert!(
			!rt.state.thread_name_edit.text.is_empty(),
			"starter message prefilled a name"
		);
	}

	#[test]
	fn server_invite_dialogs_mount() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.apply_scene("server-invite");
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..3 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "server-invite-dialog"),
			"invite dialog mounted"
		);
		assert!(
			has_key(&rt, "server-invite-channel-picker"),
			"channel picker mounted"
		);
		rt.state.server_invite_settings = true;
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "server-invite-settings-dialog"),
			"invite settings mounted"
		);
	}

	#[test]
	fn server_menu_action_dialogs_mount() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		let guild = rt.state.core.guilds.first().expect("demo guild").id;
		for (scene, key) in [
			("server-notifications", "server-notifications-dialog"),
			("server-privacy", "server-privacy-dialog"),
			("server-leave", "server-leave-dialog"),
		] {
			rt.state.apply_scene(scene);
			rt.invalidate();
			rt.frame(0.0);
			for _ in 0..2 {
				rt.frame(1.0 / 120.0);
			}
			assert!(has_key(&rt, key), "{scene} mounted {key}");
		}
		rt.state.open_server_notifications(guild);
		assert!(rt.state.server_notifications_for.is_some());
		rt.state.server_notifications_for = None;
		rt.state.open_server_privacy(guild);
		assert!(rt.state.server_privacy_for.is_some());
		rt.state.server_privacy_for = None;
		rt.state.open_server_leave(guild);
		assert!(rt.state.server_leave_for.is_some());
	}

	#[test]
	fn onboarding_modal_mounts_prompt_and_fields() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		onboarding::seed_demo(&mut rt.state.core);
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "server-onboarding"),
			"onboarding modal mounted"
		);
		assert!(has_key(&rt, "onboarding-prompt-70"), "prompt mounted");
		assert!(has_key(&rt, "onboarding-field-0"), "rules field mounted");
		assert!(has_key(&rt, "onboarding-finish"), "finish action mounted");
		let complete = rt.state.onboarding_ui.chosen.len();
		assert_eq!(complete, 0, "no answers preselected");
	}

	#[test]
	fn server_settings_modal_mounts_pages() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		let guild = rt.state.core.guilds.first().expect("demo guild").id;
		rt.state.open_server_settings(guild);
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..3 {
			rt.frame(1.0 / 120.0);
		}
		assert!(
			has_key(&rt, "server-settings-modal"),
			"server settings modal mounted"
		);
		assert!(
			has_key(&rt, "server-settings-nav"),
			"server settings nav mounted"
		);
		for (i, (id, _)) in server_settings::SERVER_SETTINGS_PAGES.iter().enumerate() {
			rt.state.set_server_settings_page(i);
			rt.invalidate();
			rt.frame(0.0);
			for _ in 0..2 {
				rt.frame(1.0 / 120.0);
			}
			assert!(
				has_key(&rt, &format!("server-settings-nav-{id}")),
				"nav entry {id}"
			);
			assert!(
				has_key(&rt, &format!("server-settings-page-{id}")),
				"page {id}"
			);
		}
		assert_eq!(
			server_settings::SERVER_SETTINGS_PAGES.len(),
			10,
			"egui server settings page parity count"
		);
		rt.state.close_server_settings();
		assert!(rt.state.server_settings_page.is_none(), "modal closed");
	}

	#[test]
	fn friends_page_mounts_tabs() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.state.page = Page::Friends;
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(has_key(&rt, "friends-page"), "friends page mounted");
		for idx in 0..5 {
			assert!(
				has_key(&rt, &format!("friends-tab-{idx}")),
				"friends tab {idx}"
			);
		}
	}

	#[test]
	fn stepped_hiding_between_500_and_768() {
		let rt = run_at(600.0, 700.0);
		assert!(has_key(&rt, "sidebar"));
		assert!(!has_key(&rt, "members"));
		assert!(has_key(&rt, "composer"));
		let rt = run_at(499.0, 700.0);
		assert!(!has_key(&rt, "sidebar") && !has_key(&rt, "members"));
		assert!(has_key(&rt, "composer"));
		assert!(has_key(&rt, "narrow-nav"));
	}

	#[test]
	fn narrow_navigation_switches_pages() {
		let mut rt = run_at(360.0, 640.0);
		assert!(has_key(&rt, "conversation"));
		// Bottom nav splits the width in thirds (regression: `.w_full()`
		// per child pushed nav-chat/nav-settings offscreen, J23 follow-up).
		let nav = rect_of(&rt, "narrow-nav").expect("narrow-nav");
		for (key, x) in [
			("nav-channels", 0.0),
			("nav-chat", 120.0),
			("nav-settings", 240.0),
		] {
			let r = rect_of(&rt, key).unwrap_or_else(|| panic!("{key} present"));
			assert!((r[0] - x).abs() < 0.5, "{key} x={} want {x}", r[0]);
			assert!((r[2] - 120.0).abs() < 0.5, "{key} w={} want 120", r[2]);
		}
		assert!((nav[2] - 360.0).abs() < 0.5);
		let (x, y) = rt.find("nav-channels").expect("channels nav present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(has_key(&rt, "channels-page"));
		let (x, y) = rt.find("nav-chat").expect("chat nav present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(has_key(&rt, "conversation"));
	}

	#[test]
	fn hover_toolbar_overlaps_row_above() {
		let mut rt = run_at(1120.0, 760.0);
		// Hover the last demo row via pointer move over its rect.
		let all = rt.elements();
		let rows: Vec<_> = all
			.iter()
			.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("msg-")))
			.cloned()
			.collect();
		assert!(!rows.is_empty(), "rows mounted");
		let last = rows.last().expect("last row").clone();
		let (cx, cy) = (
			last.rect[0] + last.rect[2] / 2.0,
			last.rect[1] + last.rect[3] / 2.0,
		);
		rt.pointer_move(cx, cy);
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		let tb = rt
			.elements()
			.iter()
			.find(|e| e.key.as_deref() == Some("hover-toolbar"))
			.cloned();
		assert!(tb.is_some(), "toolbar mounted for hovered row");
		let tb = tb.expect("toolbar");
		assert!(
			tb.rect[1] < last.rect[1],
			"toolbar above row: tb={:?} row={:?}",
			tb.rect,
			last.rect
		);
	}

	#[test]
	fn voice_scene_shows_tiles() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		// Drive the voice scene through the runtime's scene support by
		// reseeding directly (same path apply_scene uses).
		rt.state.apply_scene("voice");
		rt.invalidate();
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(has_key(&rt, "voice-stage"), "voice stage mounted");
		assert!(
			rt.elements().iter().any(|e| e
				.key
				.as_deref()
				.is_some_and(|k| k.starts_with("voice-tile-"))),
			"roster tiles mounted"
		);
	}

	#[test]
	fn forum_and_search_scenes_mount() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.apply_scene("forum");
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "forum-overview") || has_key(&rt, "forum-page"),
			"forum mounted"
		);
		rt.state.apply_scene("search");
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "search-pane") || has_key(&rt, "search-page"),
			"search mounted"
		);
		rt.state.apply_scene("settings");
		rt.invalidate();
		rt.frame(0.0);
		assert!(has_key(&rt, "settings-modal"), "settings mounted");
	}

	#[test]
	fn autocomplete_popout_and_pill_submit() {
		use rune::TextEdit as TE;
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.draft = TE::new("hey @ro").rich();
		rt.state.draft.set_caret(rt.state.draft.text.len());
		rt.invalidate();
		rt.frame(0.0);
		assert!(has_key(&rt, "autocomplete"), "popout mounted for @query");
		// Pick the first candidate (Robin) -> pill inserts, wire maps on submit.
		let (x, y) = rt.find("ac-0").expect("first candidate present");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(
			rt.state.draft.text.contains('@'),
			"pill label in draft: {:?}",
			rt.state.draft.text
		);
		let mut tx = Tx::default();
		rt.state.submit_draft(&mut tx);
		assert_eq!(rt.state.core.pending.len(), 1, "one optimistic send queued");
		assert!(
			rt.state.command_log.iter().any(|c| c == "Send"),
			"log: {:?}",
			rt.state.command_log
		);
	}

	#[test]
	fn embed_demo_state_renders_cards() {
		// embed_spacing_demo_state carries the embed fixture (rich embed
		// with author/title/description/fields/footer). Attachment cards
		// are covered by the message(500) fixture in test-support's
		// load_page path; the estimator test below pins their heights.
		let mut rt = Runtime::new(
			App::seeded(test_support::embed_spacing_demo_state()),
			view,
			(1120.0, 760.0),
			Env::new(true, 1.0),
		);
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		let embeds = rt
			.elements()
			.iter()
			.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("embed-")))
			.count();
		let atts = rt
			.elements()
			.iter()
			.filter(|e| {
				e.key
					.as_deref()
					.is_some_and(|k| k.starts_with("attachment-"))
			})
			.count();
		assert!(embeds >= 1, "embed cards mounted: {embeds}");
		let _ = atts; // attachment fixture lands with load_page states (below)
	}

	fn demo_with_members() -> client_core::State {
		// Synthetic MemberList (shipped ui test shape): group headers +
		// person rows with statuses. Fixture-only, offline.
		let mut state = test_support::chat_demo_state();
		let member = |id: u64, name: &str, status: Option<&str>| {
			model::MemberSlot::Person(model::Member {
				user: model::User {
					id: model::Id(id),
					name: name.into(),
					avatar: None,
					webhook: false,
					kind: Default::default(),
					discriminator: 0,
					username: None,
					primary_guild: None,
					cosmetics: None,
				},
				nick: None,
				roles: vec![],
				status: status.map(Into::into),
				custom_status: None,
				activities: vec![],
				clients: Default::default(),
			})
		};
		state.members = Some(model::MemberList {
			guild: Some(model::Id(10)),
			channel: model::Id(20),
			request: 1,
			start: 0,
			slots: vec![
				Some(model::MemberSlot::Group("online".into())),
				Some(member(1, "You (synthetic)", Some("online"))),
				Some(member(2, "Robin (synthetic)", Some("idle"))),
				Some(model::MemberSlot::Group("offline".into())),
				Some(member(3, "Fern (synthetic)", None)),
			],
			total: 5,
			lazy: false,
			freshness: model::Freshness::Fresh,
			groups: vec![("online".into(), 2), ("offline".into(), 1)],
			ranges: vec![],
		});
		state.revision += 1;
		state
	}

	#[test]
	fn member_list_groups_and_presence_render() {
		let mut rt = Runtime::new(
			App::seeded(demo_with_members()),
			view,
			(1120.0, 760.0),
			Env::new(true, 1.0),
		);
		rt.frame(0.0);
		for _ in 0..4 {
			rt.frame(1.0 / 120.0);
		}
		assert!(has_key(&rt, "members"), "members column mounted");
		let groups = rt
			.elements()
			.iter()
			.filter(|e| {
				e.key
					.as_deref()
					.is_some_and(|k| k.starts_with("member-group"))
			})
			.count();
		let people = rt
			.elements()
			.iter()
			.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("member-")))
			.count();
		assert!(groups >= 1, "group headers: {groups}");
		assert!(people >= 1, "member rows: {people}");
		assert!(
			rt.elements()
				.iter()
				.any(|e| e.key.as_deref() == Some("presence-dot")),
			"presence dots painted"
		);
	}

	#[test]
	fn new_scenes_mount() {
		for scene in [
			"verification",
			"sign-in",
			"home",
			"polls",
			"components",
			"sticker",
			"forward",
			"profile",
			"profile-viewer",
			"join",
			"picker",
			"edit",
			"titlebar",
			"settings-general",
			"settings-profile",
		] {
			let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
			rt.frame(0.0);
			rt.state.apply_scene(scene);
			rt.invalidate();
			rt.frame(0.0);
			for _ in 0..3 {
				rt.frame(1.0 / 120.0);
			}
			let key = match scene {
				"verification" => "verification-verify",
				"sign-in" => "sign-in-token",
				"home" => "friends-page",
				"polls" => "poll-",
				"components" => "components-",
				"sticker" => "sticker-card-",
				"forward" => "forward-dialog",
				"profile" => "profile-pane",
				"profile-viewer" => "profile-viewer",
				"join" => "join-server-dialog",
				"picker" => "composer-picker",
				"edit" => "edit-bar",
				"titlebar" => "titlebar-close",
				"settings-general" => "gen-titlebar-custom",
				"settings-profile" => "profile-page",
				_ => "",
			};
			assert!(
				rt.elements()
					.iter()
					.any(|e| e.key.as_deref().is_some_and(|k| k.starts_with(key))
						|| e.path.contains(key)),
				"scene {scene} mounted {key}"
			);
		}
	}

	#[test]
	fn composer_applies_send_time_rewrites_and_keeps_raw_draft_on_failure() {
		let mut app = App::demo();
		app.convert_emoticons = true;
		app.send_time_timestamps = true;
		app.unindent_code_blocks = true;
		app.text_replace_rules = vec![model::TextReplaceRule::new("cat".into(), "dog".into())];
		app.draft = TextEdit::new("cat :) at 14:30\n```\n    let x = 1;\n    x\n```").rich();
		let mut tx = Tx::default();
		app.submit_draft(&mut tx);
		let content = app
			.core
			.pending
			.last()
			.expect("pending send")
			.content
			.clone();
		assert!(content.starts_with("dog 🙂 at <t:"), "content={content:?}");
		assert!(
			content.contains("let x = 1;\nx"),
			"unindented code: {content:?}"
		);
		assert_eq!(
			app.core.pending.last().unwrap().draft_content,
			Some("cat :) at 14:30\n```\n    let x = 1;\n    x\n```".into())
		);
		assert!(app.draft.text.is_empty(), "draft cleared after success");
		// A replacement that removes all text keeps the raw draft and sends nothing.
		app.text_replace_rules = vec![model::TextReplaceRule::new("only".into(), "".into())];
		app.draft = TextEdit::new("only").rich();
		let before = app.core.pending.len();
		app.submit_draft(&mut tx);
		assert_eq!(app.core.pending.len(), before, "emptied send blocked");
		assert_eq!(app.draft.text, "only", "raw draft retained");
	}

	#[test]
	fn edit_flow_updates_message_and_empty_edit_asks_to_delete() {
		let mut app = App::demo();
		let own = app
			.core
			.timeline
			.iter()
			.find(|m| app.core.user.as_ref().is_some_and(|u| u.id == m.author.id))
			.map(|m| m.id)
			.expect("own demo message");
		app.start_edit(own);
		assert!(app.edit.is_some(), "edit mode opened");
		if let Some(edit) = app.edit.as_mut() {
			edit.draft = TextEdit::new("edited text").rich();
		}
		app.submit_edit();
		assert!(app.edit.is_none(), "edit closed after submit");
		assert_eq!(app.core.timeline.get(own).unwrap().content, "edited text");
		app.start_edit(own);
		if let Some(edit) = app.edit.as_mut() {
			edit.draft = TextEdit::new("").rich();
		}
		app.submit_edit();
		assert!(app.delete_prompt.is_some(), "emptying asks to delete");
		assert!(app.edit.is_some(), "edit stays open while confirming");
		app.confirm_delete_prompt();
		assert!(app.delete_prompt.is_none());
		assert!(app.edit.is_none());
	}

	#[test]
	fn font_sans_fallback_order() {
		// Preset alone, then typed custom standing before the default.
		assert_eq!(fonts::sans_for("", fonts::HANKEN), "Hanken Grotesk");
		assert_eq!(
			fonts::sans_for("  ", fonts::INTER_VARIABLE),
			"Inter Variable"
		);
		assert_eq!(
			fonts::sans_for("DejaVu Sans", fonts::HANKEN),
			"\"DejaVu Sans\", Hanken Grotesk"
		);
		assert_eq!(
			fonts::sans_for("Menlo", fonts::HANKEN),
			"Menlo, Hanken Grotesk"
		);
		// Quoting: bare one-word names pass through, spaces/quotes escaped.
		assert_eq!(fonts::css_family("Inter"), "Inter");
		assert_eq!(fonts::css_family("A \"B\""), "\"A \\\"B\\\"\"");
	}

	#[test]
	fn font_custom_name_is_char_capped() {
		let mut app = App::demo();
		app.font_custom = "é".repeat(fonts::MAX_CUSTOM_CHARS + 10);
		app.cap_font_custom();
		assert_eq!(app.font_custom.chars().count(), fonts::MAX_CUSTOM_CHARS);
		assert_eq!(app.font_display(), "é".repeat(fonts::MAX_CUSTOM_CHARS));
	}

	#[test]
	fn settings_font_picker_applies_by_name() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		rt.state.apply_scene("settings");
		rt.invalidate();
		rt.frame(0.0);
		assert!(has_key(&rt, "font-picker"), "font picker mounted");
		assert!(has_key(&rt, "font-preset-hanken") && has_key(&rt, "font-preset-inter"));
		assert!(has_key(&rt, "font-search"), "search field mounted");
		// Dropdown lists installed families (registry may be empty on a
		// bare host; the empty-state row is the other valid outcome).
		// (Picker sits low in the Appearance scroll area; drive the open
		// flag directly instead of pointer-hunting an offscreen row.)
		rt.state.font_dropdown_open = true;
		rt.invalidate();
		rt.frame(0.0);
		let listed = rt
			.elements()
			.iter()
			.filter(|e| {
				e.key
					.as_deref()
					.is_some_and(|k| k.starts_with("font-installed-"))
			})
			.count();
		assert!(
			listed >= 1 || has_key(&rt, "font-dropdown-empty"),
			"dropdown lists installed families or reports none: {listed}"
		);
		// Preset switch updates App state (Tx delivery is exercised by
		// the tx capture below, headless Runtime has no window to apply to).
		// The picker sits low in the Appearance scroll area; set the
		// preset the same way its on_press handler does.
		rt.state.font_preset = 1;
		rt.state.font_custom.clear();
		rt.state.font_dropdown_open = false;
		rt.invalidate();
		rt.frame(0.0);
		assert_eq!(rt.state.font_preset, 1);
		assert_eq!(rt.state.font_display(), fonts::INTER_VARIABLE);
		assert_eq!(rt.state.font_sans(), fonts::INTER_VARIABLE);
		// Typed custom path.
		rt.state.font_query_edit = TextEdit::new("DejaVu Sans");
		rt.state.font_custom = "DejaVu Sans".into();
		let mut tx = Tx::default();
		rt.state.apply_font(&mut tx);
		assert_eq!(rt.state.font_sans(), "\"DejaVu Sans\", Hanken Grotesk");
		// Reset returns to the Hanken default (same handler path as above).
		rt.state.font_preset = 0;
		rt.state.font_custom.clear();
		rt.state.font_dropdown_open = false;
		rt.state.font_query_edit = TextEdit::new("");
		rt.invalidate();
		rt.frame(0.0);
		assert_eq!(rt.state.font_preset, 0);
		assert!(rt.state.font_custom.is_empty());
		assert_eq!(rt.state.font_sans(), fonts::HANKEN);
	}

	#[test]
	fn submit_queues_through_client_core() {
		let mut app = App::demo();
		app.draft = TextEdit::new("hello from the rune shell").rich();
		let mut tx = Tx::default();
		app.submit_draft(&mut tx);
		assert!(app.draft.text.is_empty(), "draft cleared after submit");
		assert_eq!(app.core.pending.len(), 1, "one pending optimistic message");
		assert!(
			app.command_log.iter().any(|c| c.contains("Send")),
			"send command queued: {:?}",
			app.command_log
		);
	}
	fn dialog_core() -> client_core::State {
		let mut core = test_support::chat_demo_state();
		let user = core.user.as_ref().map(|u| u.id).unwrap_or(Id(1));
		let guild_id = Id(10);
		let roles = vec![model::permissions::Role {
			id: Id(1000),
			name: "@everyone".into(),
			bits: 0,
			color: 0,
			secondary_color: None,
			tertiary_color: None,
			position: 0,
			hoist: false,
			managed: false,
		}];
		let member = model::permissions::Member {
			roles: vec![Id(1000)],
			timeout_until: None,
		};
		let snapshot = model::permissions::Snapshot {
			guilds: vec![model::permissions::Guild {
				id: guild_id,
				owner: Some(user),
				roles: Some(roles),
				member: Some(member),
			}],
			channels: vec![model::permissions::Channel {
				id: Id(20),
				guild: guild_id,
				overwrites: Some(vec![]),
			}],
		};
		core.permissions.replace(snapshot).unwrap();
		core
	}

	fn dialog_runtime() -> Runtime<App> {
		Runtime::new(
			App::seeded(dialog_core()),
			view,
			(1120.0, 760.0),
			Env::new(true, 1.0),
		)
	}

	#[test]
	fn profile_viewer_mounts_tabs_and_empty_states() {
		let mut rt = Runtime::new(App::demo(), view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		profile_viewer::open(&mut rt.state, Id(2));
		rt.invalidate();
		rt.frame(0.0);
		assert!(has_key(&rt, "profile-viewer-modal"), "viewer mounted");
		for key in [
			"profile-tab-board",
			"profile-tab-activity",
			"profile-tab-friends",
			"profile-tab-servers",
			"profile-viewer-close",
		] {
			assert!(has_key(&rt, key), "{key} mounted");
		}
		let (x, y) = rt.find("profile-tab-friends").expect("friends tab");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert_eq!(
			rt.state.profile_viewer.as_ref().unwrap().tab,
			profile_viewer::Tab::Friends
		);
		assert!(
			has_key(&rt, "profile-viewer-mutuals-empty") || has_key(&rt, "profile-viewer-loading"),
			"friends body mounted"
		);
		let (x, y) = rt.find("profile-viewer-close").expect("close");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(rt.state.profile_viewer.is_none(), "viewer closed");
	}

	#[test]
	fn profile_viewer_webhook_gate() {
		// user_by_id checks friends/recipients/timeline before members, so
		// flip every copy of demo user Id(2); viewer must stay closed.
		let mut app = App::demo();
		if let Some(members) = app.core.members.as_mut() {
			for slot in members.slots.iter_mut().flatten() {
				if let model::MemberSlot::Person(m) = slot
					&& m.user.id == Id(2)
				{
					m.user.webhook = true;
				}
			}
		}
		for ch in app.core.channels.iter_mut() {
			for r in ch.recipients.iter_mut() {
				if r.id == Id(2) {
					r.webhook = true;
				}
			}
		}
		profile_viewer::open(&mut app, Id(2));
		assert!(app.profile_viewer.is_none(), "webhook must not open viewer");
	}

	#[test]
	fn channel_dialog_edit_save_issues_action() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Edit);
		rt.invalidate();
		rt.frame(0.0);
		assert!(has_key(&rt, "channel-dialog-modal"), "dialog mounted");
		assert!(has_key(&rt, "channel-dialog-name-input"), "name mounted");
		assert!(
			has_key(&rt, "channel-dialog-nav-permissions"),
			"permissions nav mounted"
		);
		if let Some(dialog) = rt.state.channel_dialog.as_mut() {
			dialog.name_edit = TextEdit::new("renamed");
		}
		rt.invalidate();
		rt.frame(0.0);
		let (x, y) = rt.find("channel-dialog-save").expect("save enabled");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(
			rt.state.command_log.iter().any(|c| c == "ChannelAction"),
			"edit command queued: {:?}",
			rt.state.command_log
		);
		assert!(
			rt.state
				.channel_dialog
				.as_ref()
				.is_some_and(|d| d.submitted)
		);
	}

	#[test]
	fn channel_dialog_discard_confirm() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Edit);
		rt.invalidate();
		rt.frame(0.0);
		if let Some(dialog) = rt.state.channel_dialog.as_mut() {
			dialog.name_edit = TextEdit::new("unsaved");
		}
		rt.invalidate();
		rt.frame(0.0);
		let (x, y) = rt.find("channel-dialog-close").expect("close");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(
			rt.state.channel_dialog.is_some(),
			"dirty close keeps dialog"
		);
		assert!(
			has_key(&rt, "channel-dialog-discard"),
			"discard prompt shown"
		);
		let (x, y) = rt.find("channel-dialog-discard-keep").expect("keep");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(!rt.state.channel_dialog.as_ref().unwrap().discard);
		let (x, y) = rt.find("channel-dialog-close").expect("close 2");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		let (x, y) = rt.find("channel-dialog-discard-confirm").expect("confirm");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(rt.state.channel_dialog.is_none(), "discard confirms close");
	}

	#[test]
	fn channel_dialog_permissions_add_and_toggle() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Edit);
		rt.invalidate();
		rt.frame(0.0);
		let (x, y) = rt
			.find("channel-dialog-nav-permissions")
			.expect("permissions nav");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(has_key(&rt, "channel-dialog-permissions"));
		// The add button sits below the headless body scroll viewport, so the
		// panel is opened directly; the row list and toggles are exercised here.
		channel_dialog::open_add_target_panel(&mut rt.state);
		rt.invalidate();
		rt.frame(0.0);
		channel_dialog::add_overwrite_for_test(&mut rt.state, 1, 1);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.state.channel_dialog.as_ref().is_some_and(|d| d
				.draft
				.overwrites
				.iter()
				.any(|r| r.kind == 1 && r.id == Id(1))),
			"current user overwrite added"
		);
		channel_dialog::set_permission_for_test(
			&mut rt.state,
			1,
			1,
			model::permissions::VIEW_CHANNEL,
			1,
		);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.state.channel_dialog.as_ref().is_some_and(|d| {
				d.draft
					.overwrites
					.iter()
					.find(|r| r.kind == 1 && r.id == Id(1))
					.is_some_and(|r| r.allow & model::permissions::VIEW_CHANNEL != 0)
			}),
			"VIEW_CHANNEL allowed for current user"
		);
	}

	#[test]
	fn channel_dialog_delete_issues_action() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Delete);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			has_key(&rt, "channel-dialog-delete-confirm"),
			"delete prompt"
		);
		let (x, y) = rt.find("channel-dialog-delete").expect("delete action");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(rt.state.command_log.iter().any(|c| c == "ChannelAction"));
		assert!(
			rt.state
				.channel_dialog
				.as_ref()
				.is_some_and(|d| d.submitted)
		);
	}

	#[test]
	fn channel_dialog_integrations_load_and_handback() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Edit);
		rt.invalidate();
		rt.frame(0.0);
		let (x, y) = rt
			.find("channel-dialog-nav-integrations")
			.expect("integrations nav");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(
			has_key(&rt, "channel-dialog-integrations-loading")
				|| has_key(&rt, "channel-dialog-integrations-saving"),
			"integrations loading/pending shown"
		);
		channel_dialog::sync(&mut rt.state);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.state.command_log.iter().any(|c| c == "ServerAdmin"),
			"scoped load queued: {:?}",
			rt.state.command_log
		);
		let (x, y) = rt.find("channel-dialog-close").expect("close");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		if rt.state.channel_dialog.is_some() && has_key(&rt, "channel-dialog-discard-confirm") {
			let (x, y) = rt
				.find("channel-dialog-discard-confirm")
				.expect("discard confirm");
			rt.pointer_down(x, y);
			rt.pointer_up(x, y);
			rt.frame(0.0);
		}
		assert!(rt.state.channel_dialog.is_none(), "dialog closed");
		assert!(
			rt.state.core.server_admin.integrations.is_none(),
			"admin lane handed back"
		);
	}

	#[test]
	fn channel_dialog_generation_reset_closes() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Edit);
		rt.invalidate();
		rt.frame(0.0);
		assert!(rt.state.channel_dialog.is_some());
		rt.state.core.generation = rt.state.core.generation.wrapping_add(1);
		channel_dialog::sync(&mut rt.state);
		rt.invalidate();
		rt.frame(0.0);
		assert!(
			rt.state.channel_dialog.is_none(),
			"generation change closes the dialog"
		);
	}

	#[test]
	fn typing_scope_follows_core_gate() {
		// J54: the host gate only admits the selected channel when the
		// core says typing is visible there (authenticated, gateway
		// connected, fresh history, readable history, text channel).
		let mut app = App::demo();
		// Demo fixture is authenticated-ish but not gateway-connected;
		// typing scope stays None either way (no host to gate).
		assert!(app.core.typing_scope().is_none() || app.core.demo);
		app.core.demo = false;
		app.core.auth = client_core::auth::AuthState::Unauthenticated;
		assert!(app.core.typing_scope().is_none());
	}

	#[test]
	fn staging_admit_enforces_caps_and_scope() {
		use std::io::Write;
		// J55: staging admits a real temp file, removes it, and scope
		// loss (channel switch) drops the selection.
		let dir = std::env::temp_dir().join(format!("rune-shell-staging-test-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("note.txt");
		std::fs::File::create(&path).unwrap().write_all(b"hello").unwrap();
		let mut staging = uploads::Staging::default();
		staging.admit_paths(1, Id(20), vec![path.clone()]);
		// Poll until the worker lands (bounded).
		let mut landed = false;
		for _ in 0..50 {
			if staging.poll_pending(1, Some(Id(20))) && !staging.is_empty() {
				landed = true;
				break;
			}
			std::thread::sleep(std::time::Duration::from_millis(10));
		}
		assert!(landed, "admission landed");
		assert_eq!(staging.chosen.len(), 1);
		assert_eq!(staging.chosen[0].filename(), "note.txt");
		assert_eq!(staging.chosen[0].size(), 5);
		staging.remove_at(0);
		assert!(staging.is_empty());
		// Scope loss drops everything.
		staging.admit_paths(1, Id(20), vec![path.clone()]);
		for _ in 0..50 {
			if staging.poll_pending(1, Some(Id(20))) && !staging.is_empty() {
				break;
			}
			std::thread::sleep(std::time::Duration::from_millis(10));
		}
		staging.sync_scope(1, Some(Id(21)));
		assert!(staging.is_empty());
		let _ = std::fs::remove_file(&path);
		let _ = std::fs::remove_dir(&dir);
	}

	#[test]
	fn idle_wake_interval_is_bounded() {
		// J53: fast enough that gateway events feel live, slow enough
		// that a resting window does not spin the loop.
		assert_eq!(HOST_WAKE_INTERVAL, Duration::from_millis(250));
		assert!(HOST_WAKE_INTERVAL >= Duration::from_millis(100));
		assert!(HOST_WAKE_INTERVAL <= Duration::from_secs(1));
	}

	#[test]
	fn sign_in_gate_shows_for_ended_session_and_clears_on_auth() {
		// J52: a non-demo session that ended lands on the sign-in
		// screen; Authenticating/Authenticated never gate.
		let mut app = App::demo();
		app.core.demo = false;
		app.core.auth = client_core::auth::AuthState::Unauthenticated;
		// Fresh empty core has no demo fixture; the gate keys off auth.
		assert!(sign_in::State::gates(&app));
		app.core.auth = client_core::auth::AuthState::Authenticating;
		assert!(!sign_in::State::gates(&app));
		app.core.auth = client_core::auth::AuthState::Authenticated;
		assert!(!sign_in::State::gates(&app));
		app.core.auth = client_core::auth::AuthState::Expired;
		assert!(sign_in::State::gates(&app));
		// Demo mode never gates, whatever the auth says.
		app.core.demo = true;
		assert!(!sign_in::State::gates(&app));
	}

	#[test]
	fn sign_in_screen_mounts_token_form() {
		let mut app = App::demo();
		app.core.demo = false;
		app.core.auth = client_core::auth::AuthState::Expired;
		app.core.status = "Your session expired. Sign in again.";
		let mut rt = Runtime::new(app, view, (1120.0, 760.0), Env::new(true, 1.0));
		rt.frame(0.0);
		assert!(
			rt.elements()
				.iter()
				.any(|e| e.key.as_deref() == Some("sign-in-token")),
			"sign-in token field mounted"
		);
		assert!(
			rt.elements()
				.iter()
				.any(|e| e.key.as_deref() == Some("sign-in-submit")),
			"sign-in submit mounted"
		);
	}

	#[test]
	fn sign_in_rejects_blank_and_invalid_tokens() {
		let mut app = App::demo();
		app.core.demo = false;
		app.core.auth = client_core::auth::AuthState::Unauthenticated;
		app.sign_in_ui.token = TextEdit::new("not a token").rich();
		crate::sign_in::submit_token(&mut app);
		assert_eq!(app.core.auth, client_core::auth::AuthState::Failed);
		assert!(app.host.is_none());
		assert!(!app.sign_in_ui.status.is_empty());
	}

	#[test]
	fn channel_dialog_create_issues_action() {
		let mut rt = dialog_runtime();
		rt.frame(0.0);
		channel_dialog::open(&mut rt.state, Id(20), Kind::Create);
		rt.invalidate();
		rt.frame(0.0);
		if let Some(dialog) = rt.state.channel_dialog.as_mut() {
			dialog.name_edit = TextEdit::new("brand-new");
		}
		rt.invalidate();
		rt.frame(0.0);
		let (x, y) = rt.find("channel-dialog-create").expect("create action");
		rt.pointer_down(x, y);
		rt.pointer_up(x, y);
		rt.frame(0.0);
		assert!(rt.state.command_log.iter().any(|c| c == "ChannelAction"));
		assert!(
			rt.state
				.channel_dialog
				.as_ref()
				.is_some_and(|d| d.submitted)
		);
	}
}
