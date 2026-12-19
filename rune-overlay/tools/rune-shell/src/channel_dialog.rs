//! Channel settings / create / duplicate / delete dialog (egui
//! `channel_menu.rs` parity, M1).
//!
//! Opens from the channel context menu (Edit / Duplicate / Create /
//! Create Category / Delete) and drives the shipped
//! `client_core::channel_actions` seam: `Action::Edit`,
//! `Action::Duplicate`, `Action::Create`, `Action::CreateCategory` and
//! `Action::Delete`. The Overview, Permissions and Integrations pages share
//! one draft; the dialog refuses to close with unsaved channel edits or a
//! pending/changed integrations save, and hands the server-admin lane back
//! when it closes from the Integrations page.

use crate::{
	App, body_text, chrome_icon, col_faint, col_input, col_muted, col_selected, col_sidebar,
	col_strong, hairline_h, muted_text, section_text,
};
use client_core::channel_actions::{
	Action, CreateKind, Edit, Event as ChannelActionEvent, ForumEdit, Outcome, valid_name,
};
use client_core::{Envelope, Event as CoreEvent};
use model::{
	Id,
	forum::{Layout, Sort},
	permissions as p,
};
use rune::{Color, El, ScrollSpec, TextEdit, TextStyle, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

fn t_args(key: &str, args: &[(&str, &str)]) -> String {
	crate::i18n::translate_args(key, args)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
	Edit,
	Duplicate,
	Create,
	CreateCategory,
	Delete,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
	Overview,
	Permissions,
	Integrations,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
	kind: u8,
	id: Id,
}

#[derive(Default)]
struct IntegrationsUi {
	name: TextEdit,
	submitting: bool,
	delete: Option<Id>,
	loaded_key: Option<u64>,
}

/// The dialog draft. Text fields keep their own `TextEdit` buffers (Rune
/// renders them directly); name/topic are copied into `draft` on submit and
/// for the dirty/valid checks via [`Dialog::effective`].
pub struct Dialog {
	pub channel: Id,
	pub guild: Id,
	pub kind: Kind,
	pub create_kind: CreateKind,
	pub draft: Edit,
	pub before: Edit,
	pub loaded: bool,
	pub submitted: bool,
	pub pending_request: Option<u64>,
	pub page: Page,
	pub discard: bool,
	pub generation: u64,
	pub name_edit: TextEdit,
	pub topic_edit: TextEdit,
	perm_selected: Option<Target>,
	perm_add_open: bool,
	perm_search: TextEdit,
	perm_member_id: TextEdit,
	integrations: IntegrationsUi,
	tag_selected: Option<usize>,
	tag_edit: TextEdit,
	tag_new_edit: TextEdit,
}

impl Dialog {
	fn new(channel: &model::Channel, kind: Kind, generation: u64) -> Self {
		let guild = channel.guild.expect("channel dialog requires a guild");
		let mut dialog = Self {
			channel: channel.id,
			guild,
			kind,
			create_kind: CreateKind::Text,
			draft: Edit::default(),
			before: Edit::default(),
			loaded: true,
			submitted: false,
			pending_request: None,
			page: Page::Overview,
			discard: false,
			generation,
			name_edit: TextEdit::new(""),
			topic_edit: TextEdit::new(""),
			perm_selected: Some(Target { kind: 0, id: guild }),
			perm_add_open: false,
			perm_search: TextEdit::new(""),
			perm_member_id: TextEdit::new(""),
			integrations: IntegrationsUi::default(),
			tag_selected: None,
			tag_edit: TextEdit::new(""),
			tag_new_edit: TextEdit::new(""),
		};
		match kind {
			Kind::Edit => {
				let forum = if matches!(channel.kind, 15 | 16) {
					Some(
						channel
							.tags
							.as_ref()
							.map(|tags| ForumEdit {
								tags: tags.available.clone(),
								require_tag: tags.required,
								reaction: tags.reaction.clone(),
								message_slowmode: 0,
								layout: tags.layout,
								sort: tags.sort,
								match_all: tags.match_all,
								hide_after: 60,
								flags: 0,
							})
							.unwrap_or_default(),
					)
				} else {
					None
				};
				dialog.draft = Edit {
					name: channel.name.clone(),
					topic: String::new(),
					slowmode: channel.slowmode as u32,
					nsfw: false,
					overwrites: Vec::new(),
					forum: forum.map(Box::new),
				};
				dialog.before = dialog.draft.clone();
				dialog.name_edit = TextEdit::new(dialog.draft.name.clone());
				dialog.topic_edit = TextEdit::new(dialog.draft.topic.clone());
				dialog.loaded = true;
			}
			Kind::Duplicate => {
				dialog.draft.name = format!("{} copy", channel.name).chars().take(100).collect();
				dialog.before = Edit::default();
				dialog.name_edit = TextEdit::new(dialog.draft.name.clone());
			}
			Kind::Create | Kind::CreateCategory => {
				dialog.draft = Edit::default();
				dialog.before = Edit::default();
				dialog.name_edit = TextEdit::new(String::new());
			}
			Kind::Delete => {
				dialog.draft.name = channel.name.clone();
				dialog.before = Edit::default();
				dialog.name_edit = TextEdit::new(channel.name.clone());
			}
		}
		dialog
	}

	fn effective(&self) -> Edit {
		let mut draft = self.draft.clone();
		draft.name = self.name_edit.text.clone();
		draft.topic = self.topic_edit.text.clone();
		draft
	}

	fn allowed(&self, core: &client_core::State) -> bool {
		match self.kind {
			Kind::Edit => core.can_open_channel_settings(self.channel),
			Kind::Delete => core.can_manage_channel(self.channel),
			Kind::Duplicate | Kind::Create | Kind::CreateCategory => {
				core.can_manage_channel(self.channel)
			}
		}
	}

	fn valid(&self) -> bool {
		let draft = self.effective();
		match self.kind {
			Kind::Edit => draft.valid(),
			Kind::Delete => true,
			Kind::Duplicate | Kind::Create | Kind::CreateCategory => valid_name(&draft.name),
		}
	}

	fn dirty(&self) -> bool {
		self.kind == Kind::Edit && !self.submitted && self.effective() != self.before
	}

	fn integrations_dirty(&self, core: &client_core::State) -> bool {
		self.page == Page::Integrations
			&& (self.integrations.submitting
				|| self.integrations.delete.is_some()
				|| core.server_admin.saving
				|| core.server_admin.pending)
	}
}

pub fn open(a: &mut App, channel: Id, kind: Kind) {
	let Some(channel_ref) = a.core.channel(channel) else {
		return;
	};
	let Some(guild) = channel_ref.guild else {
		return;
	};
	let generation = a.core.generation;
	let mut dialog = Dialog::new(channel_ref, kind, generation);
	if kind == Kind::Edit {
		if let Some(loaded) = a.core.channel_details(channel) {
			dialog.draft = loaded.clone();
			dialog.before = loaded.clone();
			dialog.name_edit = TextEdit::new(dialog.draft.name.clone());
			dialog.topic_edit = TextEdit::new(dialog.draft.topic.clone());
			dialog.loaded = true;
		} else if a.core.demo {
			// Offline prototype: the channel snapshot is the best available
			// baseline (topic/NSFW arrive with Action::Load in a live core).
			// Seed the core's cached edit so Action::Edit has the matching
			// `before` the core demands, without waiting on a transport.
			let overwrites = a
				.core
				.permissions
				.channels
				.get(&channel)
				.filter(|c| c.guild == guild)
				.and_then(|c| c.overwrites.clone())
				.unwrap_or_default();
			dialog.draft.overwrites = overwrites.clone();
			dialog.before.overwrites = overwrites;
			let edit = dialog.effective();
			if let Some(cmd) = a.core.request_channel_action(channel, Action::Load) {
				let request = match cmd {
					client_core::Command::ChannelAction { request, .. } => request,
					_ => 0,
				};
				a.drain(Some(cmd));
				if request != 0 {
					a.core.apply(Envelope {
						generation: a.core.generation,
						event: CoreEvent::ChannelAction(ChannelActionEvent::Finished {
							guild,
							channel,
							request,
							result: Ok(Outcome::Details(edit.clone())),
						}),
					});
				}
			}
			dialog.draft = edit.clone();
			dialog.before = edit;
			dialog.name_edit = TextEdit::new(dialog.draft.name.clone());
			dialog.topic_edit = TextEdit::new(dialog.draft.topic.clone());
		} else {
			dialog.loaded = false;
			if let Some(cmd) = a.core.request_channel_action(channel, Action::Load) {
				a.drain(Some(cmd));
			}
		}
	}
	a.channel_dialog = Some(dialog);
	a.channel_menu_for = None;
	a.core.revision += 1;
}

#[cfg(test)]
pub fn open_add_target_panel(a: &mut App) {
	if let Some(dialog) = a.channel_dialog.as_mut() {
		dialog.perm_add_open = true;
		a.core.revision += 1;
	}
}

#[cfg(test)]
pub fn add_overwrite_for_test(a: &mut App, kind: u8, id: u64) {
	if let Some(dialog) = a.channel_dialog.as_mut() {
		add_overwrite_target(dialog, Target { kind, id: Id(id) });
		a.core.revision += 1;
	}
}

#[cfg(test)]
pub fn set_permission_for_test(a: &mut App, kind: u8, id: u64, bit: u128, value: i8) {
	if let Some(dialog) = a.channel_dialog.as_mut() {
		set_bit(
			&mut dialog.draft.overwrites,
			Target { kind, id: Id(id) },
			bit,
			value,
		);
		a.core.revision += 1;
	}
}

pub fn close(a: &mut App) {
	let Some(dialog) = a.channel_dialog.take() else {
		return;
	};
	if dialog.page == Page::Integrations {
		a.core.close_server_admin();
	}
	let _ = dialog;
	a.core.revision += 1;
}

pub fn request_close(a: &mut App) {
	let Some(dialog) = a.channel_dialog.as_ref() else {
		return;
	};
	if dialog.dirty() || dialog.integrations_dirty(&a.core) {
		if let Some(dialog) = a.channel_dialog.as_mut() {
			dialog.discard = true;
		}
	} else {
		close(a);
	}
}

pub fn keep_discard(a: &mut App) {
	if let Some(dialog) = a.channel_dialog.as_mut() {
		dialog.discard = false;
	}
}

fn confirm_discard(a: &mut App) {
	close(a);
}

fn reset_draft(a: &mut App) {
	let Some(dialog) = a.channel_dialog.as_mut() else {
		return;
	};
	if dialog.kind != Kind::Edit || dialog.submitted || !dialog.loaded {
		return;
	}
	dialog.draft = dialog.before.clone();
	dialog.name_edit = TextEdit::new(dialog.before.name.clone());
	dialog.topic_edit = TextEdit::new(dialog.before.topic.clone());
	a.core.revision += 1;
}

/// Close once the core reports the submitted action succeeded and the result
/// is no longer pending. Also resets when the guild/channel generation changed
/// or the channel disappeared.
pub fn sync(a: &mut App) -> bool {
	let Some(mut dialog) = a.channel_dialog.take() else {
		return false;
	};
	let mut changed = false;
	let channel_exists = a.core.channel(dialog.channel).is_some();
	let guild_exists = channel_exists
		.then(|| a.core.channel(dialog.channel))
		.flatten()
		.and_then(|channel| channel.guild)
		.is_some_and(|guild| a.core.guild(guild).is_some());
	if dialog.generation != a.core.generation || !channel_exists || !guild_exists {
		if dialog.page == Page::Integrations {
			a.core.close_server_admin();
		}
		a.channel_dialog = None;
		a.core.revision += 1;
		return true;
	}
	let succeeded = a.core.channel_action_succeeded(dialog.channel);
	if dialog.kind == Kind::Edit && dialog.submitted && succeeded {
		dialog.submitted = false;
		dialog.pending_request = None;
		a.core.clear_channel_action_result(dialog.channel);
		if let Some(loaded) = a.core.channel_details(dialog.channel) {
			dialog.draft = loaded.clone();
			dialog.before = loaded.clone();
			dialog.name_edit = TextEdit::new(dialog.before.name.clone());
			dialog.topic_edit = TextEdit::new(dialog.before.topic.clone());
			dialog.loaded = true;
		} else {
			// The service echo retired the cached snapshot; the saved values
			// are the new baseline (Discord keeps the editor open).
			dialog.before = dialog.effective();
			dialog.draft = dialog.before.clone();
			dialog.loaded = true;
		}
		a.core.revision += 1;
		a.channel_dialog = Some(dialog);
		changed = true;
		return changed;
	}
	if dialog.kind != Kind::Edit && dialog.submitted && succeeded {
		if dialog.page == Page::Integrations {
			a.core.close_server_admin();
		}
		a.channel_dialog = None;
		a.core.revision += 1;
		return true;
	}
	if dialog.page == Page::Integrations {
		if dialog.integrations.loaded_key != Some(dialog.generation) {
			let can_load = a
				.core
				.can_manage_webhook_channel(dialog.guild, dialog.channel)
				|| a.core.can_open_integration_settings(dialog.guild);
			if can_load && !a.core.server_admin.pending && !a.core.server_admin.saving {
				let action = model::server_integrations::Action::Load {
					channel: Some(dialog.channel),
					integrations: false,
					webhooks: true,
				};
				if let Some(cmd) = a.core.request_server_admin(
					dialog.guild,
					model::server_admin::Action::Integrations(action),
				) {
					a.drain(Some(cmd));
					dialog.integrations.loaded_key = Some(dialog.generation);
					changed = true;
				}
			} else if !can_load {
				dialog.integrations.loaded_key = Some(dialog.generation);
			}
		}
	}
	a.channel_dialog = Some(dialog);
	changed
}

fn dialog_button(
	key: &str,
	label: impl Into<String>,
	enabled: bool,
	primary: bool,
	danger: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> El {
	let label = label.into();
	let fill = if !enabled {
		col_input()
	} else if danger {
		Color::srgb(0xef5561)
	} else if primary {
		crate::azure()
	} else {
		col_input()
	};
	el().key(key.to_owned())
		.radius(6.0)
		.fill(fill)
		.px(14.0)
		.py(8.0)
		.center()
		.child(body_text(label).color(if enabled {
			if danger || primary {
				Color::srgb(0xffffff)
			} else {
				col_strong()
			}
		} else {
			col_muted()
		}))
		.on_press(move |a: &mut App| {
			if enabled {
				on_press(a);
				a.core.revision += 1;
			}
		})
}

fn field(key: &str, label: String, input: El, hint: Option<String>) -> El {
	let mut col = col()
		.key(format!("{key}-field"))
		.w_full()
		.gap(4.0)
		.child(
			row()
				.w_full()
				.center_y()
				.child(section_text(label).color(col_muted())),
		)
		.child(input);
	if let Some(hint) = hint {
		col = col.child(muted_text(hint).key(format!("{key}-hint")));
	}
	col
}

fn text_field(key: &str, edit: &TextEdit, placeholder: &str, max_len: usize) -> El {
	rune::text_input(edit, TextStyle::new(15.0, 400.0))
		.key(key.to_owned())
		.grow(1.0)
		.max_len(max_len)
		.placeholder(placeholder.to_owned(), col_faint())
}

fn slowmode_label(seconds: u32) -> String {
	match seconds {
		0 => "Off".into(),
		5 => "5 seconds".into(),
		10 => "10 seconds".into(),
		30 => "30 seconds".into(),
		60 => "1 minute".into(),
		300 => "5 minutes".into(),
		600 => "10 minutes".into(),
		3600 => "1 hour".into(),
		21600 => "6 hours".into(),
		_ => format!("{seconds} seconds"),
	}
}

fn slowmode_options() -> Vec<(u32, String)> {
	[0, 5, 10, 30, 60, 300, 600, 3600, 21600]
		.into_iter()
		.map(|seconds| (seconds, slowmode_label(seconds)))
		.collect()
}

fn perm_value(row: &p::Overwrite, bit: u128) -> i8 {
	if row.deny & bit != 0 {
		-1
	} else if row.allow & bit != 0 {
		1
	} else {
		0
	}
}

fn add_overwrite_target(dialog: &mut Dialog, target: Target) {
	if dialog.draft.overwrites.len() < p::MAX_OVERWRITES {
		dialog.draft.overwrites.push(p::Overwrite {
			id: target.id,
			kind: target.kind,
			allow: 0,
			deny: 0,
		});
		dialog.perm_selected = Some(target);
	}
}

fn set_bit(rows: &mut Vec<p::Overwrite>, target: Target, bit: u128, value: i8) {
	if !rows
		.iter()
		.any(|row| row.id == target.id && row.kind == target.kind)
	{
		rows.push(p::Overwrite {
			id: target.id,
			kind: target.kind,
			allow: 0,
			deny: 0,
		});
	}
	let row = rows
		.iter_mut()
		.find(|row| row.id == target.id && row.kind == target.kind)
		.expect("target just added");
	row.allow = (row.allow & !bit) | if value == 1 { bit } else { 0 };
	row.deny = (row.deny & !bit) | if value == -1 { bit } else { 0 };
}

fn target_choices(state: &client_core::State, guild: Id) -> Vec<(Target, String)> {
	let mut choices = vec![(Target { kind: 0, id: guild }, "@everyone".into())];
	if let Some(guild_data) = state.permissions.guilds.get(&guild)
		&& let Some(roles) = guild_data.roles.as_ref()
	{
		for role in roles {
			choices.push((
				Target {
					kind: 0,
					id: role.id,
				},
				role.name.clone(),
			));
		}
	}
	if let Some(members) = state.members.as_ref() {
		if members.guild == Some(guild) {
			for slot in members.slots.iter().flatten() {
				let model::MemberSlot::Person(member) = slot else {
					continue;
				};
				choices.push((
					Target {
						kind: 1,
						id: member.user.id,
					},
					member.user.name.clone(),
				));
			}
		}
	}
	if let Some(user) = state.user.as_ref() {
		choices.push((
			Target {
				kind: 1,
				id: user.id,
			},
			user.name.clone(),
		));
	}
	let mut seen = std::collections::HashSet::new();
	choices.retain(|(target, _)| seen.insert((target.kind, target.id)));
	choices
}

fn permission_groups(
	channel: &model::Channel,
) -> Vec<(
	&'static str,
	&'static str,
	Vec<(u128, &'static str, &'static str)>,
)> {
	let general: Vec<(u128, &str, &str)> = vec![
		(
			p::VIEW_CHANNEL,
			"channel-permissions-add-view-channels",
			"channel-permissions-add-allows-members-to-view-these-channels",
		),
		(
			p::MANAGE_CHANNELS,
			"channel-permissions-add-manage-channels",
			"channel-permissions-add-allows-members-to-edit-channel-settings-and-delete-channels",
		),
		(
			p::MANAGE_ROLES,
			"channel-permissions-add-manage-permissions",
			"channel-permissions-add-allows-members-to-change-channel-permissions",
		),
		(
			p::MANAGE_WEBHOOKS,
			"channel-permissions-add-manage-webhooks",
			"channel-permissions-add-allows-members-to-create-edit-and-delete-webhooks",
		),
		(
			1,
			"channel-permissions-add-create-invite",
			"channel-permissions-add-allows-members-to-invite-people-to-this-server",
		),
	];
	let membership: Vec<(u128, &str, &str)> = vec![(
		1 << 12,
		"channel-permissions-add-create-invite",
		"channel-permissions-add-allows-members-to-invite-people-to-this-server",
	)];
	let text: Vec<(u128, &str, &str)> = vec![
		(
			p::SEND_MESSAGES,
			"channel-permissions-add-send-messages",
			"channel-permissions-add-allows-members-to-send-messages-in-these-channels",
		),
		(
			p::SEND_MESSAGES_IN_THREADS,
			"channel-permissions-add-send-messages-in-threads",
			"channel-permissions-add-allows-members-to-reply-in-threads",
		),
		(
			p::CREATE_PUBLIC_THREADS,
			"channel-permissions-add-create-public-threads",
			"channel-permissions-add-allows-members-to-start-public-threads",
		),
		(
			p::CREATE_PRIVATE_THREADS,
			"channel-permissions-add-create-private-threads",
			"channel-permissions-add-allows-members-to-start-private-threads",
		),
		(
			p::EMBED_LINKS,
			"channel-permissions-add-embed-links",
			"channel-permissions-add-shows-previews-for-links-members-send",
		),
		(
			p::ATTACH_FILES,
			"channel-permissions-add-attach-files",
			"channel-permissions-add-allows-members-to-upload-files-and-media",
		),
		(
			p::ADD_REACTIONS,
			"channel-permissions-add-add-reactions",
			"channel-permissions-add-allows-members-to-add-new-emoji-reactions",
		),
		(
			p::USE_EXTERNAL_EMOJIS,
			"channel-permissions-add-use-external-emoji",
			"channel-permissions-add-allows-emoji-from-other-servers",
		),
		(
			p::USE_EXTERNAL_STICKERS,
			"channel-permissions-add-use-external-stickers",
			"channel-permissions-add-allows-stickers-from-other-servers",
		),
		(
			p::MENTION_EVERYONE,
			"channel-permissions-add-mention-everyone-here-and-all-roles",
			"channel-permissions-add-allows-mentions-that-notify-everyone-or-entire-roles",
		),
		(
			p::MANAGE_MESSAGES,
			"channel-permissions-add-manage-messages",
			"channel-permissions-add-allows-members-to-delete-others-messages",
		),
		(
			p::PIN_MESSAGES,
			"channel-permissions-add-pin-messages",
			"channel-permissions-add-allows-members-to-pin-and-unpin-messages",
		),
		(
			p::MANAGE_THREADS,
			"channel-permissions-add-manage-threads",
			"channel-permissions-add-allows-members-to-manage-and-delete-threads",
		),
		(
			p::READ_MESSAGE_HISTORY,
			"channel-permissions-add-read-message-history",
			"channel-permissions-add-allows-members-to-read-previous-messages",
		),
		(
			p::SEND_TTS_MESSAGES,
			"channel-permissions-add-send-text-to-speech-messages",
			"channel-permissions-add-allows-messages-read-aloud-with-text-to-speech",
		),
	];
	let voice: Vec<(u128, &str, &str)> = vec![
		(
			p::CONNECT,
			"channel-permissions-add-connect",
			"channel-permissions-add-allows-members-to-join-voice-channels",
		),
		(
			p::SPEAK,
			"channel-permissions-add-speak",
			"channel-permissions-add-allows-members-to-speak-in-voice-channels",
		),
		(
			p::STREAM,
			"channel-permissions-add-video",
			"channel-permissions-add-allows-members-to-share-video-and-their-screen",
		),
		(
			p::USE_VAD,
			"channel-permissions-add-use-voice-activity",
			"channel-permissions-add-allows-speaking-without-push-to-talk",
		),
		(
			p::MUTE_MEMBERS,
			"channel-permissions-add-mute-members",
			"channel-permissions-add-allows-members-to-mute-others-in-voice-channels",
		),
		(
			p::DEAFEN_MEMBERS,
			"channel-permissions-add-deafen-members",
			"channel-permissions-add-allows-members-to-deafen-others-in-voice-channels",
		),
		(
			p::MOVE_MEMBERS,
			"channel-permissions-add-move-members",
			"channel-permissions-add-allows-members-to-move-others-between-voice-channels",
		),
	];
	let mut groups: Vec<(&'static str, &'static str, Vec<(u128, &str, &str)>)> = vec![
		(
			"channel-permissions-add-general-permissions",
			"channel-permissions-add-general-channel-permissions",
			general,
		),
		(
			"channel-permissions-add-membership-permissions",
			"channel-permissions-add-membership-permissions",
			membership,
		),
	];
	if channel.supports_text() {
		groups.push((
			"channel-permissions-add-text-permissions",
			"channel-permissions-add-text-channel-permissions",
			text,
		));
	}
	if matches!(channel.kind, 2 | 4 | 13) {
		groups.push((
			"channel-permissions-add-voice-permissions",
			"channel-permissions-add-voice-channel-permissions",
			voice,
		));
	}
	groups
}

fn perm_row(
	key: &str,
	label: String,
	help: String,
	value: i8,
	enabled: bool,
	on_change: impl Fn(&mut App, i8) + Clone + 'static,
) -> El {
	let mut row = row()
		.key(key.to_owned())
		.w_full()
		.gap(8.0)
		.center_y()
		.child(
			col()
				.grow(1.0)
				.child(body_text(label).color(col_strong()).truncate())
				.child(muted_text(help).color(col_muted()).truncate()),
		);
	let choices = [(-1, "×"), (0, "/"), (1, "✓")];
	for (index, (choice, glyph)) in choices.iter().enumerate() {
		let choice = *choice;
		let glyph = (*glyph).to_owned();
		let selected = value == choice;
		let fill = if selected {
			match choice {
				-1 => Color::srgb(0xef5561),
				1 => crate::azure(),
				_ => col_selected(),
			}
		} else {
			col_input()
		};
		let button = el()
			.key(format!("{key}-choice-{index}"))
			.w(34.0)
			.h(28.0)
			.radius(4.0)
			.fill(fill)
			.center()
			.child(
				text(glyph)
					.font(TextStyle::new(14.0, 600.0))
					.color(if selected {
						Color::srgb(0xffffff)
					} else {
						col_muted()
					}),
			);
		let button = if enabled {
			button.on_press({
				let on_change = on_change.clone();
				move |a: &mut App| {
					on_change(a, choice);
					a.core.revision += 1;
				}
			})
		} else {
			button
		};
		row = row.child(button);
	}
	row
}

fn option_chips(
	key_prefix: &str,
	options: &[(&str, bool)],
	on_pick: impl Fn(&mut App, usize) + Clone + 'static,
) -> El {
	let mut rows = col().key(format!("{key_prefix}-options")).w_full().gap(4.0);
	for (index, (label, selected)) in options.iter().enumerate() {
		let selected = *selected;
		rows = rows.child(
			row()
				.key(format!("{key_prefix}-option-{index}"))
				.w_full()
				.h(32.0)
				.radius(6.0)
				.fill(if selected {
					col_selected()
				} else {
					col_input()
				})
				.px(10.0)
				.center_y()
				.on_press({
					let on_pick = on_pick.clone();
					move |a: &mut App| {
						on_pick(a, index);
						a.core.revision += 1;
					}
				})
				.child(body_text(label.to_owned()).color(if selected {
					col_strong()
				} else {
					col_strong()
				})),
		);
	}
	rows
}

fn overview_body(a: &App, dialog: &Dialog, channel: &model::Channel) -> El {
	let mut body = col().key("channel-dialog-overview").w_full().gap(10.0);
	if matches!(dialog.kind, Kind::Create | Kind::CreateCategory) {
		let mut types = col().key("channel-dialog-types").w_full().gap(2.0);
		for (kind, label, note) in [
			(
				CreateKind::Text,
				"Text",
				"Send messages, images, and files.",
			),
			(CreateKind::Voice, "Voice", "Hang out and talk together."),
			(
				CreateKind::Announcement,
				"Announcement",
				"Share updates. Requires a Community server.",
			),
			(
				CreateKind::Forum,
				"Forum",
				"Organize discussions into separate posts.",
			),
		] {
			let selected = dialog.create_kind == kind;
			types = types.child(
				row()
					.key(format!("channel-dialog-type-{}", kind.wire_kind()))
					.w_full()
					.h(40.0)
					.gap(8.0)
					.center_y()
					.fill(if selected {
						col_selected()
					} else {
						col_input()
					})
					.radius(6.0)
					.px(10.0)
					.on_press(move |a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							dialog.create_kind = kind;
						}
						a.core.revision += 1;
					})
					.child(
						col()
							.grow(1.0)
							.child(body_text(label.to_owned()).color(col_strong()))
							.child(muted_text(note.to_owned()).color(col_muted()).truncate()),
					)
					.child(text(if selected { "✓" } else { "" })),
			);
		}
		body = body.child(types);
	}
	let name_label = if dialog.kind == Kind::CreateCategory
		|| (channel.kind == 4 && dialog.kind != Kind::Create)
	{
		"channel-menu-overview-category-name"
	} else {
		"channel-menu-overview-channel-name"
	};
	let placeholder = if dialog.kind == Kind::CreateCategory {
		"channel-menu-overview-new-category"
	} else {
		"channel-menu-overview-new-channel"
	};
	body = body.child(field(
		"channel-dialog-name",
		t(name_label),
		text_field(
			"channel-dialog-name-input",
			&dialog.name_edit,
			&t(placeholder),
			100,
		),
		None,
	));
	if dialog.kind == Kind::Edit && matches!(channel.kind, 0 | 5) {
		body = body.child(field(
			"channel-dialog-topic",
			t("channel-menu-overview-topic"),
			text_field(
				"channel-dialog-topic-input",
				&dialog.topic_edit,
				"channel-menu-overview-let-everyone-know-how-to-use-this-channel",
				4096,
			),
			Some(t(
				"channel-menu-overview-members-will-be-restricted-to-one-message-in-this-interval",
			)),
		));
		let options = slowmode_options();
		let mut grid = col()
			.key("channel-dialog-slowmode-options")
			.w_full()
			.gap(2.0);
		for chunk in options.chunks(4) {
			let mut line = row().w_full().gap(4.0);
			for (seconds, label) in chunk {
				let seconds = *seconds;
				let label = label.clone();
				let selected = seconds == dialog.draft.slowmode;
				line = line.child(
					el().key(format!("channel-dialog-slowmode-{}", seconds))
						.h(28.0)
						.fill(if selected {
							col_selected()
						} else {
							col_input()
						})
						.radius(4.0)
						.px(8.0)
						.center()
						.on_press(move |a: &mut App| {
							if let Some(dialog) = a.channel_dialog.as_mut() {
								dialog.draft.slowmode = seconds;
							}
							a.core.revision += 1;
						})
						.child(body_text(label).color(if selected {
							col_strong()
						} else {
							col_strong()
						})),
				);
			}
			grid = grid.child(line);
		}
		body = body.child(field(
			"channel-dialog-slowmode",
			t("channel-menu-overview-slowmode"),
			grid,
			Some(t(
				"channel-menu-overview-members-will-be-restricted-to-one-message-in-this-interval",
			)),
		));
		let nsfw = dialog.draft.nsfw;
		body = body.child(
			row()
				.key("channel-dialog-nsfw")
				.w_full()
				.h(40.0)
				.gap(8.0)
				.center_y()
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						dialog.draft.nsfw = !dialog.draft.nsfw;
					}
					a.core.revision += 1;
				})
				.child(
					col()
						.grow(1.0)
						.child(
							body_text(t("channel-menu-overview-age-restricted-channel"))
								.color(col_strong()),
						)
						.child(
							muted_text(t(
								"channel-menu-overview-members-must-confirm-they-are-of-age-before-viewing",
							))
							.color(col_muted())
							.truncate(),
						),
				)
				.child(
					el().w(36.0)
						.h(20.0)
						.radius(10.0)
						.fill(if nsfw { crate::azure() } else { col_selected() })
						.center_y()
						.px(2.0)
						.justify_end()
						.child(el().w(16.0).h(16.0).radius(8.0).fill(col_strong())),
				),
		);
	}
	if dialog.kind == Kind::Edit && matches!(channel.kind, 15 | 16) {
		body = body.child(forum_body(a, dialog, channel));
	}
	if dialog.kind == Kind::Delete {
		let confirm_key = if channel.kind == 4 {
			"channel-menu-delete-category-confirm"
		} else {
			"channel-menu-delete-channel-confirm"
		};
		body = body.child(
			col()
				.key("channel-dialog-delete-confirm")
				.w_full()
				.gap(6.0)
				.radius(8.0)
				.fill(Color::srgb(0x3a1f22))
				.border(1.0, Color::srgb(0xef5561))
				.px(12.0)
				.py(10.0)
				.child(
					muted_text(t_args(confirm_key, &[("name", channel.name.as_str())]))
						.color(Color::srgb(0xf0a0a5)),
				),
		);
	}
	if matches!(dialog.kind, Kind::Create | Kind::CreateCategory) {
		let hint = if channel.kind == 4 {
			t_args(
				"channel-menu-dialog-in-category",
				&[("category", channel.name.as_str())],
			)
		} else if channel.parent_id.is_some() {
			t("channel-menu-show-in-this-channels-category-inherits-category-permissions")
		} else {
			t("channel-menu-show-at-the-top-of-this-server-uses-server-permissions")
		};
		body = body.child(muted_text(hint).key("channel-dialog-create-hint"));
	}
	body
}

fn forum_body(_a: &App, dialog: &Dialog, _channel: &model::Channel) -> El {
	let Some(forum) = dialog.draft.forum.as_ref() else {
		return el().key("channel-dialog-for-missing").w(0.0).h(0.0);
	};
	let mut body = col()
		.key("channel-dialog-forum")
		.w_full()
		.gap(8.0)
		.child(section_text("Forum settings").color(col_muted()));
	let require_tag = forum.require_tag;
	body = body.child(
		row()
			.key("channel-dialog-forum-require-tag")
			.w_full()
			.h(36.0)
			.gap(8.0)
			.center_y()
			.on_press(move |a: &mut App| {
				if let Some(dialog) = a.channel_dialog.as_mut() {
					if let Some(forum) = dialog.draft.forum.as_mut() {
						forum.require_tag = !forum.require_tag;
					}
				}
				a.core.revision += 1;
			})
			.child(body_text("Require a tag").color(col_strong()).grow(1.0))
			.child(
				el().w(36.0)
					.h(20.0)
					.radius(10.0)
					.fill(if require_tag {
						crate::azure()
					} else {
						col_selected()
					})
					.center_y()
					.px(2.0)
					.justify_end()
					.child(el().w(16.0).h(16.0).radius(8.0).fill(col_strong())),
			),
	);
	let hide_after = forum.hide_after;
	let mut hide_row = row()
		.key("channel-dialog-forum-hide-after")
		.w_full()
		.gap(6.0)
		.center_y();
	for minutes in [60, 1440, 4320, 10080] {
		let selected = minutes == hide_after;
		let minutes = minutes;
		let label = match minutes {
			60 => "1 hour",
			1440 => "24 hours",
			4320 => "3 days",
			10080 => "1 week",
			_ => "",
		};
		hide_row = hide_row.child(
			el().key(format!("channel-dialog-forum-hide-after-{}", minutes))
				.h(28.0)
				.fill(if selected {
					col_selected()
				} else {
					col_input()
				})
				.radius(4.0)
				.px(8.0)
				.center()
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						if let Some(forum) = dialog.draft.forum.as_mut() {
							forum.hide_after = minutes;
						}
					}
					a.core.revision += 1;
				})
				.child(body_text(label.to_owned()).color(if selected {
					col_strong()
				} else {
					col_strong()
				})),
		);
	}
	body = body.child(
		row()
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text("Hide after inactivity").color(col_muted()))
			.child(hide_row),
	);
	let slowmode = forum.message_slowmode;
	let mut slowmode_row = row()
		.key("channel-dialog-forum-slowmode")
		.w_full()
		.gap(6.0)
		.center_y();
	for seconds in [0, 5, 10, 30, 60, 300, 600, 3600, 21600] {
		let selected = seconds == slowmode;
		let seconds = seconds;
		slowmode_row = slowmode_row.child(
			el().key(format!("channel-dialog-forum-slowmode-{}", seconds))
				.h(28.0)
				.fill(if selected {
					col_selected()
				} else {
					col_input()
				})
				.radius(4.0)
				.px(8.0)
				.center()
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						if let Some(forum) = dialog.draft.forum.as_mut() {
							forum.message_slowmode = seconds;
						}
					}
					a.core.revision += 1;
				})
				.child(body_text(slowmode_label(seconds)).color(if selected {
					col_strong()
				} else {
					col_strong()
				})),
		);
	}
	body = body.child(
		row()
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text("Message slowmode").color(col_muted()))
			.child(slowmode_row),
	);
	let layout = forum.layout;
	body = body.child(
		row()
			.key("channel-dialog-forum-layout")
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text("Layout").color(col_muted()))
			.child(option_chips(
				"channel-dialog-forum-layout",
				&[
					("List", layout == Layout::List),
					("Gallery", layout == Layout::Gallery),
				],
				move |a, index| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						if let Some(forum) = dialog.draft.forum.as_mut() {
							forum.layout = if index == 0 {
								Layout::List
							} else {
								Layout::Gallery
							};
						}
					}
					a.core.revision += 1;
				},
			)),
	);
	let sort = forum.sort;
	body = body.child(
		row()
			.key("channel-dialog-forum-sort")
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text("Sort").color(col_muted()))
			.child(option_chips(
				"channel-dialog-forum-sort",
				&[
					("Activity", sort == Sort::Activity),
					("Created", sort == Sort::Created),
				],
				move |a, index| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						if let Some(forum) = dialog.draft.forum.as_mut() {
							forum.sort = if index == 0 {
								Sort::Activity
							} else {
								Sort::Created
							};
						}
					}
					a.core.revision += 1;
				},
			)),
	);
	let match_all = forum.match_all;
	body = body.child(
		row()
			.key("channel-dialog-forum-match-all")
			.w_full()
			.h(36.0)
			.gap(8.0)
			.center_y()
			.on_press(move |a: &mut App| {
				if let Some(dialog) = a.channel_dialog.as_mut() {
					if let Some(forum) = dialog.draft.forum.as_mut() {
						forum.match_all = !forum.match_all;
					}
				}
				a.core.revision += 1;
			})
			.child(
				body_text("Match all selected tags")
					.color(col_strong())
					.grow(1.0),
			)
			.child(
				el().w(36.0)
					.h(20.0)
					.radius(10.0)
					.fill(if match_all {
						crate::azure()
					} else {
						col_selected()
					})
					.center_y()
					.px(2.0)
					.justify_end()
					.child(el().w(16.0).h(16.0).radius(8.0).fill(col_strong())),
			),
	);
	let tags = forum.tags.clone();
	body = body.child(section_text("Tags").color(col_muted()));
	let selected = dialog
		.tag_selected
		.unwrap_or(0)
		.min(tags.len().saturating_sub(1));
	for (index, tag) in tags.iter().enumerate() {
		let tag_name = tag.name.clone();
		let edit_name = tag_name.clone();
		let is_selected = index == selected;
		body = body.child(
			row()
				.key(format!("channel-dialog-forum-tag-{index}"))
				.w_full()
				.h(32.0)
				.gap(6.0)
				.center_y()
				.fill(if is_selected {
					col_selected()
				} else {
					col_input()
				})
				.radius(6.0)
				.px(8.0)
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						dialog.tag_selected = Some(index);
						dialog.tag_edit = TextEdit::new(edit_name.clone());
					}
					a.core.revision += 1;
				})
				.child(
					body_text(tag_name.clone())
						.color(if is_selected {
							col_strong()
						} else {
							col_strong()
						})
						.grow(1.0)
						.truncate(),
				)
				.child(if tag.moderated {
					muted_text("locked")
				} else {
					el().w(16.0).h(16.0)
				}),
		);
	}
	if tags.is_empty() {
		body = body.child(muted_text("No tags yet"));
	}
	if selected < tags.len() {
		let tag_id = tags[selected].id;
		body = body.child(
			row()
				.key("channel-dialog-forum-tag-name-row")
				.w_full()
				.gap(6.0)
				.center_y()
				.child(text_field(
					"channel-dialog-forum-tag-name",
					&dialog.tag_edit,
					"Tag name",
					20,
				))
				.child(dialog_button(
					"channel-dialog-forum-tag-rename",
					"Rename",
					!dialog.tag_edit.text.trim().is_empty()
						&& dialog.tag_edit.text != tags[selected].name,
					false,
					false,
					move |a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							if let Some(forum) = dialog.draft.forum.as_mut() {
								if let Some(tag) = forum.tags.get_mut(selected) {
									tag.name = dialog.tag_edit.text.trim().to_owned();
								}
							}
						}
						a.core.revision += 1;
					},
				))
				.child(dialog_button(
					"channel-dialog-forum-tag-remove",
					"Remove",
					tag_id.0 != 0,
					false,
					true,
					move |a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							if let Some(forum) = dialog.draft.forum.as_mut() {
								forum.tags.retain(|tag| tag.id != tag_id);
								dialog.tag_selected = None;
							}
						}
						a.core.revision += 1;
					},
				)),
		);
		body = body.child(
			row()
				.key("channel-dialog-forum-tag-add")
				.w_full()
				.gap(6.0)
				.center_y()
				.child(text_field(
					"channel-dialog-forum-tag-new-name",
					&dialog.tag_new_edit,
					"New tag name (uncreated)",
					20,
				))
				.child(dialog_button(
					"channel-dialog-forum-tag-add-btn",
					"Add",
					!dialog.tag_new_edit.text.trim().is_empty(),
					false,
					false,
					move |a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							if let Some(forum) = dialog.draft.forum.as_mut() {
								let name = dialog.tag_new_edit.text.trim().to_owned();
								if forum.tags.len() < 20
									&& !forum
										.tags
										.iter()
										.any(|tag| tag.name.eq_ignore_ascii_case(&name))
								{
									forum.tags.push(model::forum::Tag {
										id: Id(0),
										name,
										moderated: false,
										emoji_id: None,
										emoji_name: None,
									});
								}
							}
						}
						a.core.revision += 1;
					},
				)),
		);
	}
	body
}

fn permissions_body(a: &App, dialog: &Dialog, channel: &model::Channel) -> El {
	let guild = dialog.guild;
	let selected = dialog
		.perm_selected
		.unwrap_or(Target { kind: 0, id: guild });
	let mut body = col().key("channel-dialog-permissions").w_full().gap(8.0);
	let private = dialog
		.draft
		.overwrites
		.iter()
		.any(|row| row.kind == 0 && row.id == guild && row.deny & p::VIEW_CHANNEL != 0);
	let can_manage_perms = a.core.can_manage_channel_permissions(channel.id);
	body = body.child(
		row()
			.key("channel-dialog-private-channel")
			.w_full()
			.h(40.0)
			.gap(8.0)
			.center_y()
			.on_press(move |a: &mut App| {
				let guild = a.channel_dialog.as_ref().map_or(guild, |d| d.guild);
				let private = a
					.channel_dialog
					.as_ref()
					.map(|dialog| {
						dialog.draft.overwrites.iter().any(|row| {
							row.kind == 0 && row.id == guild && row.deny & p::VIEW_CHANNEL != 0
						})
					})
					.unwrap_or(false);
				if let Some(dialog) = a.channel_dialog.as_mut() {
					if let Some(row) = dialog
						.draft
						.overwrites
						.iter_mut()
						.find(|row| row.kind == 0 && row.id == guild)
					{
						row.deny = if private {
							row.deny & !p::VIEW_CHANNEL
						} else {
							row.deny | p::VIEW_CHANNEL
						};
					} else {
						dialog.draft.overwrites.push(p::Overwrite {
							id: guild,
							kind: 0,
							allow: 0,
							deny: if private { 0 } else { p::VIEW_CHANNEL },
						});
					}
				}
				a.core.revision += 1;
			})
			.child(
				col()
					.grow(1.0)
					.child(body_text(if channel.kind == 4 {
						"channel-permissions-show-private-category"
					} else {
						"channel-permissions-show-private-channel"
					})
					.color(col_strong()))
					.child(muted_text(if channel.kind == 4 {
						"channel-permissions-show-only-selected-members-and-roles-can-view-this-category-synced"
					} else {
						"channel-permissions-show-only-selected-members-and-roles-can-view-this-channel-administrators"
					})
					.color(col_muted())
					.truncate()),
			)
			.child(el().w(36.0).h(20.0).radius(10.0).fill(if private { crate::azure() } else { col_selected() }).center_y().px(2.0).justify_end().child(el().w(16.0).h(16.0).radius(8.0).fill(col_strong()))),
	);
	if !can_manage_perms {
		body = body.child(muted_text(
			"channel-permissions-show-you-need-manage-channels-and-manage-permissions-to-change-these",
		));
	}
	body = body.child(hairline_h());
	body =
		body.child(section_text(t("channel-permissions-targets-roles-members")).color(col_muted()));
	let mut targets_col = col().key("channel-dialog-targets").w_full().gap(2.0);
	let choices: Vec<(Target, String)> = target_choices(&a.core, guild);
	for (target, label) in choices {
		let is_selected = selected == target;
		let exists = dialog
			.draft
			.overwrites
			.iter()
			.any(|row| row.kind == target.kind && row.id == target.id);
		targets_col = targets_col.child(
			row()
				.key(format!(
					"channel-dialog-target-{}-{}",
					target.kind, target.id.0
				))
				.w_full()
				.h(32.0)
				.gap(6.0)
				.center_y()
				.fill(if is_selected {
					col_selected()
				} else {
					col_input()
				})
				.radius(6.0)
				.px(8.0)
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						dialog.perm_selected = Some(target);
					}
					a.core.revision += 1;
				})
				.child(
					body_text(label.clone())
						.color(if is_selected {
							col_strong()
						} else {
							col_strong()
						})
						.grow(1.0)
						.truncate(),
				)
				.child(if exists {
					el().key("channel-dialog-target-remove")
						.w(24.0)
						.h(24.0)
						.radius(6.0)
						.fill(col_input())
						.center()
						.on_press(move |a: &mut App| {
							if let Some(dialog) = a.channel_dialog.as_mut() {
								dialog
									.draft
									.overwrites
									.retain(|row| row.kind != target.kind || row.id != target.id);
								if dialog.perm_selected == Some(target) {
									dialog.perm_selected = Some(Target { kind: 0, id: guild });
								}
							}
							a.core.revision += 1;
						})
						.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 11.0))
				} else {
					el().w(24.0).h(24.0)
				}),
		);
	}
	body = body.child(targets_col);
	body = body.child(
		el().key("channel-dialog-add-target")
			.h(32.0)
			.radius(6.0)
			.fill(
				if can_manage_perms && dialog.draft.overwrites.len() < p::MAX_OVERWRITES {
					col_input()
				} else {
					col_selected()
				},
			)
			.center()
			.on_press(move |a: &mut App| {
				if let Some(dialog) = a.channel_dialog.as_mut() {
					dialog.perm_add_open = !dialog.perm_add_open;
				}
				a.core.revision += 1;
			})
			.child(
				body_text(t("channel-permissions-targets-add-role-or-member")).color(col_strong()),
			),
	);
	if dialog.perm_add_open {
		let mut add_col = col()
			.key("channel-dialog-add-target-panel")
			.w_full()
			.gap(6.0)
			.radius(6.0)
			.fill(col_input())
			.px(8.0)
			.py(6.0);
		let query = dialog.perm_search.text.to_lowercase();
		add_col = add_col.child(
			rune::text_input(&dialog.perm_search, TextStyle::new(13.0, 400.0))
				.key("channel-dialog-target-search")
				.w_full()
				.placeholder("Search roles or members", col_faint()),
		);
		let mut list = col()
			.key("channel-dialog-target-list")
			.w_full()
			.gap(1.0)
			.scroll(ScrollSpec {
				stick_bottom: false,
			});
		for (target, label) in target_choices(&a.core, guild) {
			if dialog
				.draft
				.overwrites
				.iter()
				.any(|row| row.kind == target.kind && row.id == target.id)
			{
				continue;
			}
			if !label.to_lowercase().contains(&query) {
				continue;
			}
			list = list.child(
				row()
					.key(format!(
						"channel-dialog-add-target-{}-{}",
						target.kind, target.id.0
					))
					.w_full()
					.h(30.0)
					.center_y()
					.on_press(move |a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							add_overwrite_target(dialog, target);
							dialog.perm_add_open = false;
							dialog.perm_search = TextEdit::new("");
						}
						a.core.revision += 1;
					})
					.child(body_text(label.clone()).truncate()),
			);
		}
		add_col = add_col.child(list);
		add_col = add_col.child(
			row()
				.w_full()
				.gap(6.0)
				.child(
					rune::text_input(&dialog.perm_member_id, TextStyle::new(13.0, 400.0))
						.key("channel-dialog-target-member-id")
						.grow(1.0)
						.max_len(20)
						.placeholder("Member ID", col_faint()),
				)
				.child(
					el().key("channel-dialog-add-member-id")
						.h(28.0)
						.fill(col_input())
						.center()
						.on_press(move |a: &mut App| {
							let id = a.channel_dialog.as_ref().and_then(|dialog| {
								dialog
									.perm_member_id
									.text
									.trim()
									.parse::<u64>()
									.ok()
									.filter(|id| *id != 0)
							});
							if let Some(id) = id {
								if let Some(dialog) = a.channel_dialog.as_mut() {
									add_overwrite_target(
										dialog,
										Target {
											kind: 1,
											id: Id(id),
										},
									);
									dialog.perm_member_id = TextEdit::new("");
									dialog.perm_add_open = false;
								}
							}
							a.core.revision += 1;
						})
						.child(body_text("Add member")),
				),
		);
		body = body.child(add_col);
	}
	body = body.child(hairline_h());
	let target_exists = dialog
		.draft
		.overwrites
		.iter()
		.any(|row| row.kind == selected.kind && row.id == selected.id);
	let can_edit_target = can_manage_perms && (selected.kind == 0 || target_exists);
	for (group_index, (_group_key, group_label, values)) in
		permission_groups(channel).iter().enumerate()
	{
		body = body.child(section_text(t(group_label)).color(col_muted()));
		for (bit, label, help) in values.iter().copied() {
			let value = dialog
				.draft
				.overwrites
				.iter()
				.find(|row| row.kind == selected.kind && row.id == selected.id)
				.map_or(0, |row| perm_value(row, bit));
			let enabled =
				can_edit_target && a.core.can_edit_channel_permission(dialog.channel, bit);
			let selected_target = selected;
			let rendered = perm_row(
				&format!(
					"channel-dialog-perm-{group_index}-{}-{}-{}",
					selected_target.kind, selected_target.id.0, bit
				),
				t(label),
				t(help),
				value,
				enabled,
				move |a: &mut App, value: i8| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						set_bit(&mut dialog.draft.overwrites, selected_target, bit, value);
					}
				},
			);
			body = body.child(rendered);
		}
	}
	if selected.kind != 0 && target_exists {
		body = body.child(
			el().key("channel-dialog-remove-target")
				.h(32.0)
				.center()
				.on_press(move |a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						dialog
							.draft
							.overwrites
							.retain(|row| row.kind != selected.kind || row.id != selected.id);
						dialog.perm_selected = Some(Target { kind: 0, id: guild });
					}
					a.core.revision += 1;
				})
				.child(
					body_text(t("channel-permissions-permissions-remove-role-member"))
						.color(Color::srgb(0xef5561)),
				),
		);
	}
	body
}

fn integrations_body(a: &App, dialog: &Dialog, channel: &model::Channel) -> El {
	let guild = dialog.guild;
	let channel_id = dialog.channel;
	let reload_channel = dialog.channel;
	let mut body = col().key("channel-dialog-integrations").w_full().gap(8.0);
	let snapshot = a.core.server_admin.integrations.as_ref().filter(|page| {
		page.channel == Some(dialog.channel) || a.core.server_admin.guild == Some(guild)
	});
	if a.core.server_admin.pending || a.core.server_admin.saving {
		body = body
			.child(muted_text("Saving integrations…").key("channel-dialog-integrations-saving"));
	}
	if let Some(error) = a.core.server_admin.error {
		body = body.child(
			muted_text(error.to_string())
				.color(Color::srgb(0xef5561))
				.key("channel-dialog-integrations-error"),
		);
	}
	let Some(snapshot) = snapshot else {
		body = body.child(
			col()
				.w_full()
				.gap(6.0)
				.child(
					muted_text("Loading integrations for this channel…")
						.key("channel-dialog-integrations-loading"),
				)
				.child(dialog_button(
					"channel-dialog-integrations-reload",
					t("server-settings-page-body-reload-server-settings"),
					true,
					false,
					false,
					move |a: &mut App| reload_integrations(a, reload_channel),
				)),
		);
		return body;
	};
	let webhooks: Vec<model::server_integrations::Webhook> = snapshot
		.webhooks
		.as_ref()
		.map(|items| {
			items
				.iter()
				.filter(|hook| hook.channel == Some(dialog.channel))
				.cloned()
				.collect()
		})
		.unwrap_or_default();
	if let Some(items) = snapshot.integrations.as_ref() {
		body = body.child(section_text("Apps").color(col_muted()));
		if items.is_empty() {
			body = body.child(muted_text("No applications"));
		} else {
			for item in items.iter().take(32) {
				body = body.child(
					row()
						.key(format!("channel-dialog-integration-{}", item.id.0))
						.w_full()
						.h(30.0)
						.center_y()
						.child(body_text(item.name.clone()).truncate().grow(1.0))
						.child(muted_text(item.kind.clone())),
				);
			}
		}
	}
	body = body.child(section_text("Webhooks").color(col_muted()));
	if webhooks.is_empty() {
		body = body.child(
			muted_text("No webhooks in this channel").key("channel-dialog-integrations-empty"),
		);
	}
	for hook in webhooks.iter().take(64) {
		let name = hook
			.name
			.clone()
			.unwrap_or_else(|| format!("Webhook {}", hook.id.0));
		let hook_id = hook.id;
		body = body.child(
			row()
				.key(format!("channel-dialog-webhook-{}", hook.id.0))
				.w_full()
				.h(32.0)
				.gap(6.0)
				.center_y()
				.child(body_text(name).truncate().grow(1.0))
				.child(
					el().key("channel-dialog-webhook-copy")
						.h(28.0)
						.fill(col_input())
						.center()
						.on_press(move |a: &mut App| {
							let action = model::server_integrations::Action::CopyWebhookUrl {
								scope: Some(channel_id),
								webhook: hook_id,
								channel: channel_id,
							};
							if let Some(cmd) = a.core.request_server_admin(
								guild,
								model::server_admin::Action::Integrations(action),
							) {
								a.drain(Some(cmd));
							}
							a.core.revision += 1;
						})
						.child(body_text("Copy URL")),
				)
				.child(
					el().key("channel-dialog-webhook-delete")
						.h(28.0)
						.fill(col_input())
						.center()
						.on_press(move |a: &mut App| {
							if let Some(dialog) = a.channel_dialog.as_mut() {
								dialog.integrations.delete = Some(hook_id);
							}
							a.core.revision += 1;
						})
						.child(body_text("Delete")),
				),
		);
	}
	if let Some(hook_id) = dialog.integrations.delete {
		body = body.child(
			col()
				.key("channel-dialog-integrations-delete-confirm")
				.w_full()
				.gap(6.0)
				.radius(8.0)
				.fill(Color::srgb(0x3a1f22))
				.border(1.0, Color::srgb(0xef5561))
				.px(12.0)
				.py(10.0)
				.child(
					muted_text("Delete this webhook? This cannot be undone.")
						.color(Color::srgb(0xf0a0a5)),
				)
				.child(
					row()
						.w_full()
						.justify_end()
						.gap(8.0)
						.child(dialog_button(
							"channel-dialog-integrations-delete-cancel",
							"Cancel",
							true,
							false,
							false,
							|a: &mut App| {
								if let Some(dialog) = a.channel_dialog.as_mut() {
									dialog.integrations.delete = None;
								}
								a.core.revision += 1;
							},
						))
						.child(dialog_button(
							"channel-dialog-integrations-delete-confirm",
							"Delete",
							true,
							false,
							true,
							move |a: &mut App| {
								if let Some(dialog) = a.channel_dialog.as_mut() {
									dialog.integrations.submitting = true;
									dialog.integrations.delete = None;
								}
								let action = model::server_integrations::Action::DeleteWebhook {
									scope: Some(channel_id),
									webhook: hook_id,
								};
								if let Some(cmd) = a.core.request_server_admin(
									guild,
									model::server_admin::Action::Integrations(action),
								) {
									a.drain(Some(cmd));
								} else {
									a.notify(a.core.status.to_owned());
								}
								a.core.revision += 1;
							},
						)),
				),
		);
	}
	body = body.child(hairline_h());
	body = body.child(section_text("Create webhook").color(col_muted()));
	let name = dialog.integrations.name.text.clone();
	body = body.child(
		row()
			.w_full()
			.gap(8.0)
			.center_y()
			.child(
				rune::text_input(&dialog.integrations.name, TextStyle::new(14.0, 400.0))
					.key("channel-dialog-webhook-name")
					.grow(1.0)
					.max_len(80)
					.placeholder("Webhook name", col_faint()),
			)
			.child(dialog_button(
				"channel-dialog-webhook-create",
				"Create",
				!name.trim().is_empty()
					&& !a.core.server_admin.pending
					&& !a.core.server_admin.saving,
				true,
				false,
				move |a: &mut App| create_webhook(a, channel_id),
			)),
	);
	let _ = channel;
	body
}

fn reload_integrations(a: &mut App, channel: Id) {
	let guild = a
		.channel_dialog
		.as_ref()
		.map_or(Id(0), |dialog| dialog.guild);
	let action = model::server_integrations::Action::Load {
		channel: Some(channel),
		integrations: false,
		webhooks: true,
	};
	if let Some(cmd) = a
		.core
		.request_server_admin(guild, model::server_admin::Action::Integrations(action))
	{
		a.drain(Some(cmd));
	}
	a.core.revision += 1;
}

fn create_webhook(a: &mut App, channel: Id) {
	let (guild, name) = match a.channel_dialog.as_mut() {
		Some(dialog) => (
			dialog.guild,
			dialog.integrations.name.text.trim().to_owned(),
		),
		None => return,
	};
	if name.is_empty() {
		return;
	}
	let action = model::server_integrations::Action::CreateWebhook {
		scope: Some(channel),
		channel,
		name,
	};
	match a
		.core
		.request_server_admin(guild, model::server_admin::Action::Integrations(action))
	{
		Some(cmd) => {
			a.drain(Some(cmd));
			if let Some(dialog) = a.channel_dialog.as_mut() {
				dialog.integrations.submitting = true;
				dialog.integrations.name = TextEdit::new("");
			}
		}
		None => a.notify(a.core.status.to_owned()),
	}
	a.core.revision += 1;
}

fn submit(a: &mut App) {
	let Some(dialog) = a.channel_dialog.as_mut() else {
		return;
	};
	let channel = dialog.channel;
	let allowed = dialog.allowed(&a.core);
	let pending = a.core.channel_action_pending();
	let connected = a.core.demo || a.core.gateway_connected;
	if !allowed || pending || !connected {
		a.notify(a.core.status.to_owned());
		return;
	}
	let current = dialog.loaded
		&& (dialog.kind != Kind::Edit || a.core.channel_details(channel).is_some() || a.core.demo);
	if !current || !dialog.valid() {
		a.notify(a.core.status.to_owned());
		return;
	}
	// The text buffers are the source of truth for name/topic.
	dialog.draft = dialog.effective();
	let action = match dialog.kind {
		Kind::Edit => Action::Edit {
			before: dialog.before.clone(),
			after: dialog.draft.clone(),
		},
		Kind::Duplicate => Action::Duplicate {
			name: dialog.draft.name.clone(),
		},
		Kind::Create => Action::Create {
			name: dialog.draft.name.clone(),
			kind: dialog.create_kind,
		},
		Kind::CreateCategory => Action::CreateCategory {
			name: dialog.draft.name.clone(),
		},
		Kind::Delete => Action::Delete,
	};
	let command = a.core.request_channel_action(channel, action);
	if let Some(command) = command {
		let request = match &command {
			client_core::Command::ChannelAction { request, .. } => *request,
			_ => 0,
		};
		a.drain(Some(command));
		if let Some(dialog) = a.channel_dialog.as_mut() {
			dialog.pending_request = Some(request);
			dialog.submitted = true;
		}
	} else {
		a.notify(a.core.status.to_owned());
	}
	a.core.revision += 1;
}

fn render(s: &App) -> El {
	let Some(dialog) = s.channel_dialog.as_ref() else {
		return el().key("channel-dialog-missing").w(0.0).h(0.0);
	};
	let Some(channel) = s.core.channel(dialog.channel) else {
		return el().key("channel-dialog-missing").w(0.0).h(0.0);
	};
	let Some(guild) = channel.guild else {
		return el().key("channel-dialog-missing").w(0.0).h(0.0);
	};
	let allowed = dialog.allowed(&s.core);
	let pending = s.core.channel_action_pending();
	let connected = s.core.demo || s.core.gateway_connected;
	let can_integrate = s.core.can_manage_webhook_channel(guild, dialog.channel)
		|| s.core.can_open_integration_settings(guild);
	let page = if dialog.page == Page::Integrations && !can_integrate {
		Page::Overview
	} else {
		dialog.page
	};
	let title = match dialog.kind {
		Kind::Edit if channel.kind == 4 => "channel-menu-dialog-category-settings",
		Kind::Edit => "channel-menu-dialog-channel-settings",
		Kind::Duplicate if channel.kind == 4 => "channel-menu-report-capacity-duplicate-category",
		Kind::Duplicate => "channel-menu-report-capacity-duplicate-channel",
		Kind::Create => "channel-menu-report-capacity-create-channel",
		Kind::CreateCategory => "channel-menu-context-create-category",
		Kind::Delete if channel.kind == 4 => "channel-menu-dialog-delete-category-title",
		Kind::Delete => "dialog-module-delete-channel",
	};
	let subtitle = match dialog.kind {
		Kind::Edit => "channel-menu-dialog-settings-subtitle",
		Kind::Duplicate => "channel-menu-dialog-duplicate-subtitle",
		Kind::Create | Kind::CreateCategory => "channel-menu-dialog-create-channel-subtitle",
		Kind::Delete => {
			if channel.kind == 4 {
				"channel-menu-dialog-delete-category-subtitle"
			} else {
				"channel-menu-dialog-delete-channel-subtitle"
			}
		}
	};
	let dirty = dialog.dirty();
	let integrations_dirty = dialog.integrations_dirty(&s.core);
	let can_save = allowed
		&& dialog.loaded
		&& (dialog.kind != Kind::Edit
			|| s.core.channel_details(dialog.channel).is_some()
			|| s.core.demo)
		&& dialog.valid()
		&& !pending
		&& connected
		&& (dialog.kind != Kind::Edit || dirty)
		&& !integrations_dirty;
	let save_label = if pending {
		"theme-editor-toolbar-working"
	} else {
		match dialog.kind {
			Kind::Edit => "design-save-bar-save-changes",
			Kind::Duplicate => {
				if channel.kind == 4 {
					"channel-menu-report-capacity-duplicate-category"
				} else {
					"channel-menu-report-capacity-duplicate-channel"
				}
			}
			Kind::Create => "channel-menu-report-capacity-create-channel",
			Kind::CreateCategory => "channel-menu-context-create-category",
			Kind::Delete => {
				if channel.kind == 4 {
					"channel-menu-report-capacity-delete-category"
				} else {
					"channel-menu-report-capacity-delete-channel"
				}
			}
		}
	};
	let mut card = col()
		.key("channel-dialog-card")
		.w(760.0)
		.max_w(900.0)
		.max_h(680.0)
		.radius(12.0)
		.fill(col_sidebar())
		.px(20.0)
		.py(16.0)
		.gap(12.0);
	card = card.child(
		row()
			.key("channel-dialog-header")
			.w_full()
			.center_y()
			.gap(8.0)
			.child(
				col()
					.grow(1.0)
					.child(
						text(t(title))
							.font(TextStyle::new(18.0, 600.0))
							.color(col_strong())
							.key("channel-dialog-title"),
					)
					.child(
						muted_text(t(subtitle))
							.color(col_muted())
							.truncate()
							.key("channel-dialog-subtitle"),
					),
			)
			.child(
				el().key("channel-dialog-close")
					.w(28.0)
					.h(28.0)
					.radius(14.0)
					.fill(col_input())
					.center()
					.on_press(|a: &mut App| request_close(a))
					.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 14.0)),
			),
	);
	if dialog.discard {
		card = card.child(
			col()
				.key("channel-dialog-discard")
				.w_full()
				.gap(8.0)
				.radius(8.0)
				.fill(Color::srgb(0x3a1f22))
				.border(1.0, Color::srgb(0xef5561))
				.px(12.0)
				.py(10.0)
				.child(muted_text(t("channel-menu-discard-message")).color(Color::srgb(0xf0a0a5)))
				.child(
					row()
						.w_full()
						.justify_end()
						.gap(8.0)
						.child(dialog_button(
							"channel-dialog-discard-keep",
							t("channel-menu-discard-keep"),
							true,
							false,
							false,
							keep_discard,
						))
						.child(dialog_button(
							"channel-dialog-discard-confirm",
							t("channel-menu-discard-confirm"),
							true,
							false,
							true,
							confirm_discard,
						)),
				),
		);
	} else if let Some(status) = s.core.channel_action_status(dialog.channel) {
		if !s.core.channel_action_succeeded(dialog.channel) {
			card = card.child(
				muted_text(status.to_owned())
					.color(Color::srgb(0xef5561))
					.key("channel-dialog-error"),
			);
		}
	}
	if !allowed {
		card = card.child(
			muted_text("channel-menu-show-you-no-longer-have-permission-to-manage-this-channel")
				.color(Color::srgb(0xf0a0a5)),
		);
	}
	let mut nav = row().key("channel-dialog-nav").w_full().gap(4.0).child(
		el().key("channel-dialog-nav-overview")
			.h(32.0)
			.fill(if page == Page::Overview {
				col_selected()
			} else {
				col_input()
			})
			.center()
			.on_press(|a: &mut App| {
				if let Some(dialog) = a.channel_dialog.as_mut() {
					dialog.page = Page::Overview;
				}
				a.core.revision += 1;
			})
			.child(
				body_text(t("channel-menu-editor-overview")).color(if page == Page::Overview {
					col_strong()
				} else {
					col_strong()
				}),
			),
	);
	if dialog.kind == Kind::Edit {
		nav = nav.child(
			el().key("channel-dialog-nav-permissions")
				.h(32.0)
				.fill(if page == Page::Permissions {
					col_selected()
				} else {
					col_input()
				})
				.center()
				.on_press(|a: &mut App| {
					if let Some(dialog) = a.channel_dialog.as_mut() {
						dialog.page = Page::Permissions;
					}
					a.core.revision += 1;
				})
				.child(body_text(t("server-roles-editor-permissions")).color(
					if page == Page::Permissions {
						col_strong()
					} else {
						col_strong()
					},
				)),
		);
		if can_integrate {
			nav = nav.child(
				el().key("channel-dialog-nav-integrations")
					.h(32.0)
					.fill(if page == Page::Integrations {
						col_selected()
					} else {
						col_input()
					})
					.center()
					.on_press(|a: &mut App| {
						if let Some(dialog) = a.channel_dialog.as_mut() {
							dialog.page = Page::Integrations;
						}
						a.core.revision += 1;
					})
					.child(body_text(t("server-settings-page-integrations")).color(
						if page == Page::Integrations {
							col_strong()
						} else {
							col_strong()
						},
					)),
			);
		}
	}
	card = card.child(nav);
	let body: El = match page {
		Page::Overview => overview_body(s, dialog, channel),
		Page::Permissions if dialog.kind == Kind::Edit => permissions_body(s, dialog, channel),
		Page::Integrations if dialog.kind == Kind::Edit => integrations_body(s, dialog, channel),
		_ => overview_body(s, dialog, channel),
	};
	let mut body_col = col()
		.key("channel-dialog-body")
		.w_full()
		.grow(1.0)
		.min_h(0.0)
		.gap(10.0)
		.scroll(ScrollSpec {
			stick_bottom: false,
		})
		.child(body);
	if s.core.demo {
		body_col = body_col.child(muted_text(
			"channel-menu-show-offline-preview-no-server-changes",
		));
	}
	card = card.child(body_col);
	let footer = row()
		.key("channel-dialog-footer")
		.w_full()
		.gap(8.0)
		.child(
			col()
				.grow(1.0)
				.child(if dirty && dialog.kind == Kind::Edit && !pending {
					el().key("channel-dialog-reset")
						.h(32.0)
						.center()
						.on_press(|a: &mut App| reset_draft(a))
						.child(body_text(t("design-save-bar-reset")).color(col_muted()))
				} else {
					el().w(0.0).h(0.0)
				}),
		)
		.child(dialog_button(
			"channel-dialog-cancel",
			if pending {
				"channel-menu-show-close"
			} else {
				"channel-menu-show-cancel"
			},
			!pending,
			false,
			false,
			request_close,
		))
		.child(dialog_button(
			&format!(
				"channel-dialog-{}",
				match dialog.kind {
					Kind::Edit => "save",
					Kind::Duplicate => "duplicate",
					Kind::Create => "create",
					Kind::CreateCategory => "create-category",
					Kind::Delete => "delete",
				}
			),
			save_label.to_owned(),
			can_save,
			dialog.kind != Kind::Delete,
			dialog.kind == Kind::Delete,
			move |a: &mut App| submit(a),
		));
	card = card.child(footer);
	if dialog.discard {
		col()
			.key("channel-dialog-discard-modal")
			.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
			.fill(Color::srgb(0x000000).alpha(0.55))
			.items_center()
			.justify_center()
			.transition(rune::Transition::none())
			.child(card)
	} else {
		col()
			.key("channel-dialog-modal")
			.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
			.fill(Color::srgb(0x000000).alpha(0.55))
			.items_center()
			.justify_center()
			.transition(rune::Transition::none())
			.child(card)
	}
}

pub fn draw(s: &App) -> El {
	render(s)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[cfg(test)]
	fn slowmode_from_label(label: &str, options: &[(u32, String)]) -> u32 {
		options
			.iter()
			.find(|(_, value)| value == label)
			.map(|(seconds, _)| *seconds)
			.unwrap_or(0)
	}

	#[test]
	fn slowmode_labels_round_trip() {
		let options = slowmode_options();
		for (seconds, label) in &options {
			assert_eq!(slowmode_from_label(label, &options), *seconds);
		}
	}

	#[test]
	fn effective_uses_text_buffers() {
		let channel = model::Channel {
			icon: None,
			last_message: None,
			id: Id(7),
			guild: Some(Id(9)),
			parent_id: None,
			position: 0,
			name: "original".into(),
			kind: 0,
			recipients: vec![],
			owner: None,
			member_list_id: None,
			message_count: None,
			user_limit: None,
			bitrate: None,
			slowmode: 0,
			tags: None,
		};
		let dialog = Dialog::new(&channel, Kind::Edit, 1);
		assert_eq!(dialog.effective().name, "original");
		assert!(dialog.valid());
		assert!(!dialog.dirty());
	}
}
