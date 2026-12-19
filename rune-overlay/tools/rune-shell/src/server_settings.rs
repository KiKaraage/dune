//! Server context menu and server settings shell (egui parity).
//!
//! Mirrors `crates/ui/src/server_menu.rs` and the 10-page
//! `crates/ui/src/server_settings.rs` shell against the shipped
//! `client_core::State` seam. Profile/Engagement/Safety edit a session-local
//! draft and drain `State::save_server_settings`; admin pages read the scoped
//! `server_admin` views and drain the same load commands as egui. No network:
//! this is the offline/demo seam the rest of the shell uses.

use crate::{
	App, body_text, chrome_icon, col_border, col_faint, col_input, col_main, col_muted,
	col_selected, col_sidebar, col_strong, guild_initials, muted_text,
};
use rune::{Color, El, ScrollSpec, TextStyle, Tx, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

/// (id, label key) in egui `server_settings::Page` narrative order.
pub const SERVER_SETTINGS_PAGES: &[(&str, &str)] = &[
	("profile", "server-settings-page-profile"),
	("engagement", "server-settings-page-engagement"),
	("safety", "server-settings-page-safety"),
	("emoji", "server-settings-page-emoji"),
	("stickers", "server-settings-page-stickers"),
	("members", "server-settings-page-members"),
	("roles", "server-settings-page-roles"),
	("invites", "server-settings-page-invites"),
	("integrations", "server-settings-page-integrations"),
	("audit-log", "server-settings-page-audit-log"),
];

const SYSTEM_MESSAGES: [(u64, &str); 4] = [
	(0, "server-settings-engagement-system-welcome"),
	(3, "server-settings-engagement-system-welcome-sticker"),
	(1, "server-settings-engagement-system-boost"),
	(2, "server-settings-engagement-system-tips"),
];

const VERIFICATION_LEVELS: [(&str, &str); 5] = [
	(
		"server-settings-safety-verification-none",
		"server-settings-safety-verification-none-detail",
	),
	(
		"server-settings-safety-verification-low",
		"server-settings-safety-verification-low-detail",
	),
	(
		"server-settings-safety-verification-medium",
		"server-settings-safety-verification-medium-detail",
	),
	(
		"server-settings-safety-verification-high",
		"server-settings-safety-verification-high-detail",
	),
	(
		"server-settings-safety-verification-highest",
		"server-settings-safety-verification-highest-detail",
	),
];

const CONTENT_FILTERS: [&str; 3] = [
	"server-settings-safety-filter-disabled",
	"server-settings-safety-filter-no-roles",
	"server-settings-safety-filter-all",
];

const BANNER_SWATCHES: [u32; 10] = [
	0x2153dc, 0xf916a0, 0xed171a, 0xef7912, 0xf1cd29, 0x763a94, 0x04adf1, 0x46dcca, 0x496b00,
	0x282828,
];

fn action_row(key: &str, label: String, on_press: impl Fn(&mut App) + 'static) -> El {
	row()
		.key(key.to_owned())
		.w_full()
		.h(34.0)
		.radius(6.0)
		.px(10.0)
		.center_y()
		.on_press(move |a: &mut App| {
			on_press(a);
			a.core.revision += 1;
		})
		.child(body_text(label).truncate())
}

fn section_label(key: &str) -> El {
	el().key(format!("server-settings-section-{key}"))
		.w_full()
		.px(10.0)
		.py(6.0)
		.child(
			text(t(key))
				.font(TextStyle::new(11.0, 600.0))
				.color(col_faint()),
		)
}

fn field_row(key: &str, label_key: &str, input: El) -> El {
	col()
		.key(key.to_owned())
		.w_full()
		.gap(4.0)
		.child(muted_text(t(label_key)).key("settings-field-label"))
		.child(input)
}

fn radio_row(
	key: &str,
	label: String,
	hint: Option<String>,
	selected: bool,
	on_pick: impl Fn(&mut App) + 'static,
) -> El {
	let mut body = col().grow(1.0).child(body_text(label).truncate());
	if let Some(hint) = hint {
		body = body.child(muted_text(hint).truncate());
	}
	row()
		.key(key.to_owned())
		.w_full()
		.min_h(40.0)
		.gap(10.0)
		.center_y()
		.px(4.0)
		.on_press(move |a: &mut App| {
			on_pick(a);
			a.core.revision += 1;
		})
		.child(
			el().key("radio-dot")
				.w(18.0)
				.h(18.0)
				.radius(9.0)
				.fill(if selected {
					crate::azure()
				} else {
					col_border()
				}),
		)
		.child(body)
}

fn card(key: &str, body: El) -> El {
	card_box(key, body)
}

fn card_box(key: &str, body: El) -> El {
	col()
		.key(key.to_owned())
		.w_full()
		.radius(8.0)
		.fill(col_input())
		.px(14.0)
		.py(10.0)
		.gap(4.0)
		.child(body)
}

fn page_header(page_key: &str, title_key: &str, subtitle_key: Option<&str>) -> El {
	let mut header = col()
		.key(format!("server-settings-page-{page_key}"))
		.w_full()
		.gap(10.0);
	header = header.child(
		text(t(title_key))
			.font(TextStyle::new(20.0, 600.0))
			.color(col_strong())
			.key("server-settings-page-title"),
	);
	if let Some(subtitle) = subtitle_key {
		header = header.child(muted_text(t(subtitle)).key("server-settings-page-subtitle"));
	}
	header
}

fn load_row(key: &str, guild: model::Id, page: u8) -> El {
	let label = t("server-settings-page-body-load-server-settings");
	row()
		.key(key.to_owned())
		.w_full()
		.h(38.0)
		.radius(6.0)
		.fill(col_input())
		.center()
		.on_press(move |a: &mut App| {
			let action = match page {
				3 => model::server_admin::Action::LoadEmojis,
				4 => model::server_admin::Action::LoadStickers,
				5 => {
					model::server_admin::Action::LoadMembers(model::server_admin::Query::default())
				}
				6 => model::server_admin::Action::Roles(model::server_roles::Action::Load),
				7 => model::server_admin::Action::Invites(model::server_invites::Action::Load),
				8 => model::server_admin::Action::Integrations(
					model::server_integrations::Action::Load {
						channel: None,
						integrations: true,
						webhooks: true,
					},
				),
				9 => {
					model::server_admin::Action::AuditLog(model::server_audit_log::Query::default())
				}
				_ => return,
			};
			let cmd = a.core.request_server_admin(guild, action);
			if cmd.is_none() {
				a.notify(a.core.status.to_owned());
			}
			a.drain(cmd);
			a.core.revision += 1;
		})
		.child(body_text(label).color(col_strong()))
}

fn empty_state(key: &str, label_key: &str) -> El {
	muted_text(t(label_key))
		.key(key.to_owned())
		.color(col_muted())
}

// ---------- Server context menu ----------

pub fn server_menu(s: &App) -> El {
	let Some(guild) = s.server_menu_for else {
		return el().key("server-menu-missing").w(0.0).h(0.0);
	};
	let Some(known) = s.core.guild(guild) else {
		return el().key("server-menu-missing").w(0.0).h(0.0);
	};
	let name = known.name.clone();
	let mut menu = col()
		.key("server-menu")
		.w(230.0)
		.radius(8.0)
		.fill(col_sidebar())
		.border(1.0, col_border())
		.px(6.0)
		.py(6.0)
		.gap(2.0)
		.anchored(
			format!("guild-{}", guild.0),
			rune::Side::Bottom,
			rune::Align::Start,
			4.0,
		)
		.child(
			text(name)
				.font(TextStyle::new(13.0, 600.0))
				.color(col_muted())
				.key("server-menu-title"),
		);
	menu = menu.child(action_row(
		"server-menu-notifications",
		t("server-notifications-title"),
		move |a| a.open_server_notifications(guild),
	));
	menu = menu.child(action_row(
		"server-menu-privacy",
		t("server-privacy-title"),
		move |a| a.open_server_privacy(guild),
	));
	if s.core.can_mark_guild_read(guild) {
		menu = menu.child(action_row(
			"server-menu-read",
			t("server-menu-read-item-mark-as-read"),
			move |a| {
				let cmd = a.core.prepare_mark_guild_read(guild);
				a.drain(cmd);
			},
		));
	}
	menu = menu.child(action_row(
		"server-menu-settings",
		t("server-menu-settings-item-server-settings"),
		move |a| a.open_server_settings(guild),
	));
	if s.core.invite_channel(guild).is_some() {
		menu = menu.child(action_row(
			"server-menu-invite",
			t("server-menu-header-create-invite"),
			move |a| a.open_server_invite(guild),
		));
	}
	menu = menu.child(action_row(
		"server-menu-browse",
		t("channel-browser-title"),
		move |a| {
			a.server_menu_for = None;
			a.channel_browser_open = true;
		},
	));
	menu = menu.child(
		row()
			.key("server-menu-copy-id")
			.w_full()
			.h(34.0)
			.radius(6.0)
			.px(10.0)
			.center_y()
			.on_press(move |a: &mut App, tx: &mut Tx| {
				tx.copy(guild.0.to_string());
				a.server_menu_for = None;
				a.notify(t("server-menu-copy-id-item-copy-server-id"));
				a.core.revision += 1;
			})
			.child(body_text(t("server-menu-copy-id-item-copy-server-id")).truncate()),
	);
	if s.core.leave_server_reason(guild).is_none() {
		menu = menu.child(action_row(
			"server-menu-leave",
			t("server-menu-leave-item-leave-server"),
			move |a| a.open_server_leave(guild),
		));
	}
	menu = menu.child(action_row(
		"server-menu-close",
		t("forwarding-show-cancel"),
		|a| a.server_menu_for = None,
	));
	menu
}

fn dialog_button(
	key: &str,
	label: String,
	enabled: bool,
	primary: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> El {
	let button = el()
		.key(key.to_owned())
		.radius(6.0)
		.fill(if !enabled {
			col_input()
		} else if primary {
			crate::azure()
		} else {
			col_input()
		})
		.px(14.0)
		.py(8.0)
		.center()
		.child(body_text(label).color(if enabled { col_strong() } else { col_muted() }));
	if enabled {
		button.on_press(move |a: &mut App| {
			on_press(a);
			a.core.revision += 1;
		})
	} else {
		button
	}
}

fn dialog_header(
	title_key: &str,
	subtitle: String,
	close_key: &str,
	on_close: impl Fn(&mut App) + 'static,
) -> El {
	row()
		.w_full()
		.center_y()
		.gap(8.0)
		.child(
			col()
				.grow(1.0)
				.child(
					text(t(title_key))
						.font(TextStyle::new(18.0, 600.0))
						.color(col_strong())
						.key("server-dialog-title"),
				)
				.child(muted_text(subtitle).key("server-dialog-subtitle")),
		)
		.child(
			el().key(close_key.to_owned())
				.w(28.0)
				.h(28.0)
				.radius(14.0)
				.fill(col_input())
				.center()
				.on_press(move |a: &mut App| {
					on_close(a);
					a.core.revision += 1;
				})
				.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
		)
}

pub fn notifications_dialog(s: &App) -> El {
	let Some(guild) = s.server_notifications_for else {
		return el().key("server-notifications-missing").w(0.0).h(0.0);
	};
	let name = s
		.core
		.guild(guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| format!("Server {}", guild.0));
	let current = s.core.server_notification_settings(guild);
	let edits = s.server_notification_edits;
	let pending = s.core.server_action_pending();
	let available = s.core.can_update_server_notifications(guild);
	let mut card = col()
		.key("server-notifications-dialog")
		.w_full()
		.gap(10.0)
		.child(dialog_header(
			"server-notifications-title",
			name,
			"server-notifications-close",
			|a| {
				a.server_notifications_for = None;
				a.server_notification_edits = Default::default();
			},
		));

	let level = edits.level.or(current.level);
	let default_key = match s
		.core
		.guild(guild)
		.and_then(|g| g.default_message_notifications)
	{
		Some(0) => "server-notifications-default-all",
		Some(1) => "server-notifications-default-mentions",
		_ => "server-notifications-default-unknown",
	};
	let mut levels = col().key("server-notification-levels").w_full().gap(2.0);
	for (value, key) in [
		(3, "server-notifications-default"),
		(0, "server-notifications-all"),
		(1, "server-notifications-mentions"),
		(2, "server-notifications-nothing"),
	] {
		let hint = (value == 3).then(|| t(default_key));
		levels = levels.child(radio_row(
			&format!("server-notification-level-{value}"),
			t(key),
			hint,
			level == Some(value),
			move |a: &mut App| {
				a.server_notification_edits.level = Some(value);
			},
		));
	}
	card = card.child(card_box("server-notification-level-card", levels));

	let muted = edits.muted.or(current.muted).unwrap_or(false);
	let everyone = edits
		.suppress_everyone
		.or(current.suppress_everyone)
		.unwrap_or(false);
	let roles = edits
		.suppress_roles
		.or(current.suppress_roles)
		.unwrap_or(false);
	let mut switches = col().key("server-notification-switches").w_full().gap(2.0);
	switches = switches.child(crate::pages::switch_row(
		"server-notification-mute",
		t("server-notifications-mute"),
		None,
		muted,
		move |a: &mut App| a.server_notification_edits.muted = Some(!muted),
	));
	switches = switches.child(crate::pages::switch_row(
		"server-notification-everyone",
		t("server-notifications-everyone"),
		None,
		everyone,
		move |a: &mut App| a.server_notification_edits.suppress_everyone = Some(!everyone),
	));
	switches = switches.child(crate::pages::switch_row(
		"server-notification-roles",
		t("server-notifications-roles"),
		None,
		roles,
		move |a: &mut App| a.server_notification_edits.suppress_roles = Some(!roles),
	));
	card = card.child(card_box("server-notification-switch-card", switches));
	card = card.child(
		muted_text(t("server-notifications-overrides")).key("server-notifications-overrides"),
	);
	if current.level.is_none() || current.muted.is_none() {
		card = card.child(
			muted_text(t("server-notifications-unknown"))
				.color(Color::srgb(0xefb34d))
				.key("server-notifications-unknown"),
		);
	}
	if !available && !pending {
		card = card.child(
			muted_text(t("server-notifications-offline"))
				.color(Color::srgb(0xefb34d))
				.key("server-notifications-offline"),
		);
	}
	if let Some(status) = s.core.server_action_status(guild) {
		card = card.child(muted_text(status.to_owned()).key("server-notification-status"));
	}
	if s.core.demo {
		card = card.child(
			muted_text(t("server-menu-show-offline-preview-no-server-changes"))
				.key("server-notifications-demo"),
		);
	}
	let dirty = edits != client_core::server_actions::NotificationOptions::default();
	card = card.child(
		row()
			.w_full()
			.justify_end()
			.gap(8.0)
			.child(dialog_button(
				"server-notifications-close-footer",
				t("server-menu-show-close"),
				true,
				false,
				|a| {
					a.server_notifications_for = None;
					a.server_notification_edits = Default::default();
				},
			))
			.child(dialog_button(
				"server-notifications-save",
				t(if pending {
					"server-notifications-saving"
				} else {
					"server-notifications-save"
				}),
				available && !pending && dirty,
				true,
				|a| a.save_server_notifications_draft(),
			)),
	);
	crate::overlays::modal_layer("server-notifications-modal", 440.0, card)
}

pub fn privacy_dialog(s: &App) -> El {
	let Some(guild) = s.server_privacy_for else {
		return el().key("server-privacy-missing").w(0.0).h(0.0);
	};
	let name = s
		.core
		.guild(guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| format!("Server {}", guild.0));
	let snapshot = s.core.messaging_permissions.snapshot.as_ref();
	let pending = s.core.messaging_permissions.pending;
	let enabled = snapshot.is_some() && !pending;
	let allow = snapshot.is_none_or(|value| value.allow_dms(Some(guild)));
	let filter = snapshot.is_none_or(|value| value.filter_requests(Some(guild)));
	let share = snapshot.is_none_or(|value| value.share_activity(guild));
	let joining = snapshot.is_none_or(|value| value.activity_joining(guild));
	let mut card = col()
		.key("server-privacy-dialog")
		.w_full()
		.gap(10.0)
		.child(dialog_header(
			"server-privacy-title",
			name,
			"server-privacy-close",
			|a| a.server_privacy_for = None,
		));
	let mut rows = col().key("server-privacy-switches").w_full().gap(2.0);
	rows = rows.child(crate::pages::switch_row(
		"server-privacy-dms",
		t("server-privacy-dms"),
		Some(t("server-privacy-dms-detail")),
		allow,
		move |a: &mut App| {
			if enabled {
				a.update_server_privacy(model::messaging_permissions::Change::AllowGuildDms(
					guild, !allow,
				));
			}
		},
	));
	rows = rows.child(crate::pages::switch_row(
		"server-privacy-requests",
		t("server-privacy-requests"),
		Some(t("server-privacy-requests-detail")),
		filter,
		move |a: &mut App| {
			if enabled && allow {
				a.update_server_privacy(model::messaging_permissions::Change::FilterGuildRequests(
					guild, !filter,
				));
			}
		},
	));
	rows = rows.child(crate::pages::switch_row(
		"server-privacy-activity",
		t("server-privacy-activity"),
		Some(t("server-privacy-activity-detail")),
		share,
		move |a: &mut App| {
			if enabled {
				a.update_server_privacy(model::messaging_permissions::Change::ShareGuildActivity(
					guild, !share,
				));
			}
		},
	));
	rows = rows.child(crate::pages::switch_row(
		"server-privacy-joining",
		t("server-privacy-joining"),
		Some(t("server-privacy-joining-detail")),
		joining,
		move |a: &mut App| {
			if enabled {
				a.update_server_privacy(
					model::messaging_permissions::Change::GuildActivityJoining(guild, !joining),
				);
			}
		},
	));
	card = card.child(card_box("server-privacy-switch-card", rows));
	if pending {
		let key = if snapshot.is_some() {
			"messaging-permissions-messaging-permissions-settings-saving"
		} else {
			"messaging-permissions-messaging-permissions-settings-loading-your-preferences"
		};
		card = card.child(muted_text(t(key)).key("server-privacy-pending"));
	}
	if let Some(error) = s.core.messaging_permissions.error {
		card = card.child(
			muted_text(error.label())
				.color(Color::srgb(0xef5561))
				.key("server-privacy-error"),
		);
		if !pending {
			card = card.child(dialog_button(
				"server-privacy-retry",
				t("messaging-permissions-messaging-permissions-settings-try-again"),
				true,
				false,
				|a| {
					let cmd = a.core.request_messaging_permissions();
					a.drain(cmd);
				},
			));
		}
	}
	if s.core.demo {
		card = card.child(
			muted_text(t("server-menu-show-offline-preview-no-server-changes"))
				.key("server-privacy-demo"),
		);
	}
	card = card.child(row().w_full().justify_end().child(dialog_button(
		"server-privacy-done",
		t("server-privacy-done"),
		true,
		true,
		|a| a.server_privacy_for = None,
	)));
	crate::overlays::modal_layer("server-privacy-modal", 440.0, card)
}

pub fn leave_dialog(s: &App) -> El {
	let Some(guild) = s.server_leave_for else {
		return el().key("server-leave-missing").w(0.0).h(0.0);
	};
	let name = s
		.core
		.guild(guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| format!("Server {}", guild.0));
	let pending = s.core.server_action_pending();
	let reason = s.core.leave_server_reason(guild);
	let mut card = col()
		.key("server-leave-dialog")
		.w_full()
		.gap(10.0)
		.child(dialog_header(
			"server-menu-show-leave-server",
			name.clone(),
			"server-leave-close",
			|a| a.server_leave_for = None,
		))
		.child(body_text(format!(
			"{} {name}? {}",
			t("server-menu-show-are-you-sure-you-want-to-leave"),
			t("server-menu-show-you-will-not-be-able-to-rejoin-this-server-unless")
		)));
	if let Some(reason) = reason {
		card = card.child(
			muted_text(reason.to_owned())
				.color(Color::srgb(0xefb34d))
				.key("server-leave-reason"),
		);
	}
	if let Some(status) = s.core.server_action_status(guild) {
		card = card.child(
			muted_text(status.to_owned())
				.color(Color::srgb(0xef5561))
				.key("server-leave-status"),
		);
	}
	if s.core.demo {
		card = card.child(
			muted_text(t("server-menu-show-offline-preview-no-server-changes"))
				.key("server-leave-demo"),
		);
	}
	card = card.child(
		row()
			.w_full()
			.justify_end()
			.gap(8.0)
			.child(dialog_button(
				"server-leave-cancel",
				t(if pending {
					"server-menu-show-close"
				} else {
					"server-menu-show-cancel"
				}),
				true,
				false,
				|a| a.server_leave_for = None,
			))
			.child(dialog_button(
				"server-leave-confirm",
				t(if pending {
					"server-menu-show-leaving"
				} else {
					"server-menu-show-leave-server-2"
				}),
				!pending && reason.is_none(),
				true,
				|a| a.confirm_leave_server(),
			)),
	);
	crate::overlays::modal_layer("server-leave-modal", 440.0, card)
}

// ---------- Server settings shell ----------

fn nav_button(s: &App, index: usize, id: &str, label_key: &str) -> El {
	let selected = s.server_settings_page == Some(index);
	row()
		.key(format!("server-settings-nav-{id}"))
		.w_full()
		.h(34.0)
		.radius(6.0)
		.px(10.0)
		.center_y()
		.fill(if selected {
			col_selected()
		} else {
			col_sidebar()
		})
		.on_press(move |a: &mut App| a.set_server_settings_page(index))
		.child(body_text(t(label_key)).truncate().color(if selected {
			col_strong()
		} else {
			col_muted()
		}))
}

fn page_body(s: &App, guild: model::Id, page: usize) -> El {
	match page {
		0 => profile_page(s, guild),
		1 => engagement_page(s),
		2 => safety_page(s),
		3 => emojis_page(s, guild),
		4 => stickers_page(s, guild),
		5 => members_page(s, guild),
		6 => roles_page(s, guild),
		7 => invites_page(s, guild),
		8 => integrations_page(s, guild),
		_ => audit_log_page(s, guild),
	}
}

pub fn server_settings_dialog(s: &App) -> El {
	let Some(guild) = s.server_settings_guild else {
		return el().key("server-settings-missing").w(0.0).h(0.0);
	};
	let guild_name = s
		.core
		.guild(guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| format!("Server {}", guild.0));
	let page = s
		.server_settings_page
		.unwrap_or(0)
		.min(SERVER_SETTINGS_PAGES.len() - 1);
	let page_label = SERVER_SETTINGS_PAGES[page].1;

	let mut nav = col()
		.key("server-settings-nav")
		.w(232.0)
		.h_full()
		.fill(col_sidebar())
		.px(12.0)
		.py(16.0)
		.gap(4.0);
	nav = nav.child(
		row()
			.w_full()
			.center_y()
			.gap(8.0)
			.child(
				el().key("server-settings-back")
					.w(28.0)
					.h(28.0)
					.radius(14.0)
					.fill(col_input())
					.center()
					.on_press(|a: &mut App| a.close_server_settings())
					.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 14.0)),
			)
			.child(
				body_text(t("server-menu-settings-item-server-settings"))
					.truncate()
					.color(col_strong())
					.grow(1.0),
			),
	);
	nav = nav.child(
		row()
			.key("server-settings-guild")
			.w_full()
			.center_y()
			.gap(8.0)
			.py(8.0)
			.child(crate::avatar_tile(
				"server-settings-guild-avatar".into(),
				&guild_initials(&guild_name),
				32.0,
				col_input(),
			))
			.child(
				body_text(guild_name)
					.truncate()
					.grow(1.0)
					.color(col_strong()),
			),
	);
	for (index, (id, label_key)) in SERVER_SETTINGS_PAGES.iter().enumerate() {
		match index {
			3 => nav = nav.child(section_label("server-settings-show-expression")),
			5 => nav = nav.child(section_label("server-settings-show-people")),
			8 => nav = nav.child(section_label("server-settings-show-apps")),
			9 => nav = nav.child(section_label("server-settings-show-moderation")),
			_ => {}
		}
		nav = nav.child(nav_button(s, index, id, label_key));
	}

	let mut body = col()
		.key("server-settings-content")
		.grow(1.0)
		.min_w(0.0)
		.h_full()
		.fill(col_main())
		.px(24.0)
		.py(20.0)
		.gap(12.0)
		.scroll(ScrollSpec {
			stick_bottom: false,
		});
	let mut header = row().w_full().center_y().gap(8.0).child(
		text(t(page_label))
			.font(TextStyle::new(20.0, 600.0))
			.color(col_strong())
			.grow(1.0)
			.key("server-settings-heading"),
	);
	if page <= 2 {
		header = header.child(
			el().key("server-settings-save")
				.radius(6.0)
				.fill(crate::azure())
				.px(14.0)
				.py(8.0)
				.center()
				.on_press(|a: &mut App| a.save_server_settings_draft())
				.child(body_text("Save Changes".to_owned()).color(col_strong())),
		);
	}
	body = body.child(header);
	if let Some(error) = s.core.server_settings.error {
		body = body.child(
			muted_text(error.to_owned())
				.color(Color::srgb(0xef5561))
				.key("server-settings-error"),
		);
	}
	if let Some(error) = s.core.server_admin.error {
		body = body.child(
			muted_text(error.to_owned())
				.color(Color::srgb(0xef5561))
				.key("server-admin-error"),
		);
	}
	body = body.child(page_body(s, guild, page));

	row()
		.key("server-settings-modal")
		.w_full()
		.h_full()
		.fill(col_main())
		.child(nav)
		.child(body)
}

fn profile_page(s: &App, guild: model::Id) -> El {
	let draft = s.server_settings_draft.as_ref();
	let mut page = page_header(
		"profile",
		"server-settings-profile-form-server-profile",
		Some(
			"server-settings-profile-form-customize-how-your-server-appears-in-invite-links-and-if",
		),
	);
	let mut form = col().w(460.0).gap(12.0);
	let name_input = row()
		.w_full()
		.h(38.0)
		.radius(6.0)
		.fill(col_input())
		.px(10.0)
		.center_y()
		.child(
			rune::text_input(&s.server_name_edit, TextStyle::new(14.0, 400.0))
				.key("server-name-input")
				.grow(1.0)
				.placeholder(t("server-settings-profile-form-name"), col_faint())
				.on_edit(|a: &mut App| &mut a.server_name_edit),
		);
	form = form.child(field_row(
		"server-settings-profile-name",
		"server-settings-profile-form-name",
		name_input,
	));
	let description_input = row()
		.w_full()
		.h(38.0)
		.radius(6.0)
		.fill(col_input())
		.px(10.0)
		.center_y()
		.child(
			rune::text_input(&s.server_desc_edit, TextStyle::new(14.0, 400.0))
				.key("server-description-input")
				.grow(1.0)
				.placeholder(
					t("server-settings-profile-form-tell-the-world-a-bit-about-this-server"),
					col_faint(),
				)
				.on_edit(|a: &mut App| &mut a.server_desc_edit),
		);
	form = form.child(field_row(
		"server-settings-profile-description",
		"server-settings-profile-form-description",
		description_input,
	));
	let mut swatches = row().w_full().gap(4.0).flex_wrap();
	for color in BANNER_SWATCHES {
		let selected = draft.and_then(|d| d.banner_color) == Some(color);
		swatches = swatches.child(
			el().key(format!("server-banner-swatch-{color:06X}"))
				.w(24.0)
				.h(24.0)
				.radius(6.0)
				.fill(Color::srgb(color))
				.border(
					if selected { 2.0 } else { 1.0 },
					if selected { col_strong() } else { col_border() },
				)
				.on_press(move |a: &mut App| {
					if let Some(d) = a.server_settings_draft.as_mut() {
						d.banner_color = Some(color);
					}
					a.core.revision += 1;
				}),
		);
	}
	form = form.child(field_row(
		"server-settings-profile-banner",
		"server-settings-profile-form-banner",
		swatches,
	));
	if let Some(settings) = draft {
		let mut traits = col().key("server-settings-traits").w_full().gap(2.0);
		if settings.traits.is_empty() {
			traits = traits.child(
				muted_text(t(
					"server-settings-profile-form-add-up-to-5-traits-to-show-off-your-server",
				))
				.key("server-traits-empty"),
			);
		} else {
			for (i, item) in settings.traits.iter().take(5).enumerate() {
				traits = traits.child(
					row()
						.key(format!("server-trait-{i}"))
						.gap(6.0)
						.center_y()
						.child(muted_text(item.emoji.clone().unwrap_or_default()))
						.child(body_text(item.label.clone()).truncate()),
				);
			}
		}
		form = form.child(field_row(
			"server-settings-profile-traits",
			"server-settings-profile-form-traits",
			traits,
		));
	}
	form = form.child(
		row()
			.key("server-settings-profile-id")
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text(format!(
				"{}: {}",
				t("server-settings-profile-server-id"),
				guild.0
			)))
			.child(
				el().key("server-settings-copy-id")
					.radius(6.0)
					.fill(col_input())
					.px(10.0)
					.py(6.0)
					.center()
					.on_press(move |a: &mut App, tx: &mut Tx| {
						tx.copy(guild.0.to_string());
						a.notify(t("server-settings-profile-copy-id"));
						a.core.revision += 1;
					})
					.child(muted_text(t("server-settings-profile-copy-id")).color(col_strong())),
			),
	);
	let name = s.server_name_edit.text.trim();
	let name = if name.is_empty() {
		format!("Server {}", guild.0)
	} else {
		name.to_owned()
	};
	let description = s.server_desc_edit.text.trim().to_owned();
	let mut preview = col()
		.key("server-settings-preview")
		.w(300.0)
		.radius(12.0)
		.fill(col_sidebar())
		.border(1.0, col_border())
		.gap(6.0);
	preview = preview
		.child(
			el().key("server-settings-preview-banner")
				.w_full()
				.h(72.0)
				.radius(10.0)
				.fill(
					draft
						.and_then(|d| d.banner_color)
						.map_or(Color::srgb(0x202023), Color::srgb),
				),
		)
		.child(
			row()
				.px(12.0)
				.gap(8.0)
				.center_y()
				.child(crate::avatar_tile(
					"server-settings-preview-avatar".into(),
					&guild_initials(&name),
					48.0,
					col_input(),
				))
				.child(
					body_text(name)
						.truncate()
						.grow(1.0)
						.color(col_strong())
						.key("server-settings-preview-name"),
				),
		);
	if !description.is_empty() {
		preview = preview.child(muted_text(description).key("server-settings-preview-description"));
	}
	page = page.child(row().w_full().gap(20.0).child(form).child(preview));
	page
}

fn engagement_page(s: &App) -> El {
	let draft = s.server_settings_draft.as_ref();
	let flags = draft.map(|d| d.system_channel_flags).unwrap_or(0);
	let mut page = page_header(
		"engagement",
		"server-settings-engagement-engagement",
		Some("server-settings-engagement-manage-settings-that-help-keep-your-server-active"),
	);
	page = page.child(
		text(t("server-settings-engagement-system-messages"))
			.font(TextStyle::new(15.0, 600.0))
			.color(col_strong()),
	);
	page = page.child(
		muted_text(t(
			"server-settings-engagement-configure-system-event-messages-sent-to-your-server",
		))
		.key("engagement-system-hint"),
	);
	let mut system_card = col().w_full().gap(2.0);
	for (bit, label_key) in SYSTEM_MESSAGES {
		let on = flags & (1u64 << bit) == 0;
		system_card = system_card.child(crate::pages::switch_row(
			&format!("server-system-message-{bit}"),
			t(label_key),
			None,
			on,
			move |a: &mut App| {
				if let Some(d) = a.server_settings_draft.as_mut() {
					d.system_channel_flags ^= 1u64 << bit;
				}
			},
		));
	}
	page = page.child(card("server-engagement-system-card", system_card));

	page = page.child(
		text(t("server-settings-engagement-activity-feed-settings"))
			.font(TextStyle::new(15.0, 600.0))
			.color(col_strong()),
	);
	page = page.child(
		muted_text(t(
			"server-settings-engagement-shows-a-feed-of-activity-from-games-and-connected-apps",
		))
		.key("engagement-activity-hint"),
	);
	let feed_on = draft.and_then(|d| d.activity_feed).unwrap_or(false);
	page = page.child(card(
		"server-engagement-activity-card",
		crate::pages::switch_row(
			"server-activity-feed",
			t("server-settings-engagement-display-activity-feed-in-this-server"),
			None,
			feed_on,
			|a: &mut App| {
				if let Some(d) = a.server_settings_draft.as_mut() {
					let next = !d.activity_feed.unwrap_or(false);
					d.activity_feed = Some(next);
				}
			},
		),
	));

	page = page.child(
		text(t(
			"server-settings-engagement-default-notification-settings",
		))
		.font(TextStyle::new(15.0, 600.0))
		.color(col_strong()),
	);
	page = page.child(
		muted_text(t(
			"server-settings-engagement-this-will-determine-whether-members-who-have-not-explicitly-set",
		))
		.key("engagement-notify-hint"),
	);
	let current_level = draft.map(|d| d.default_message_notifications).unwrap_or(0);
	let mut levels = col().w_full().gap(2.0);
	levels = levels.child(radio_row(
		"server-default-notify-all",
		t("server-settings-engagement-all-messages"),
		None,
		current_level == 0,
		|a: &mut App| {
			if let Some(d) = a.server_settings_draft.as_mut() {
				d.default_message_notifications = 0;
			}
		},
	));
	levels = levels.child(radio_row(
		"server-default-notify-mentions",
		t("server-settings-engagement-only-mentions"),
		Some(t(
			"server-settings-engagement-we-highly-recommend-setting-this-to-only-mentions-for-a",
		)),
		current_level == 1,
		|a: &mut App| {
			if let Some(d) = a.server_settings_draft.as_mut() {
				d.default_message_notifications = 1;
			}
		},
	));
	page = page.child(card("server-engagement-notify-card", levels));

	let afk = draft
		.and_then(|d| d.afk_channel_id)
		.and_then(|id| s.core.channel(id))
		.map(|ch| ch.name.clone())
		.unwrap_or_else(|| t("server-settings-engagement-server-default"));
	let timeout = draft.map(|d| d.afk_timeout).unwrap_or(300);
	page = page.child(
		text(t("server-settings-engagement-inactive-channel"))
			.font(TextStyle::new(15.0, 600.0))
			.color(col_strong()),
	);
	page = page.child(card(
		"server-engagement-afk-card",
		col()
			.w_full()
			.gap(4.0)
			.child(
				row()
					.w_full()
					.center_y()
					.gap(8.0)
					.child(body_text(t("server-settings-engagement-inactive-channel")).grow(1.0))
					.child(muted_text(afk).key("server-afk-channel")),
			)
			.child(
				row()
					.w_full()
					.center_y()
					.gap(8.0)
					.child(body_text(t("server-settings-engagement-inactive-timeout")).grow(1.0))
					.child(muted_text(format!("{}s", timeout)).key("server-afk-timeout")),
			),
	));
	page
}

fn safety_page(s: &App) -> El {
	let draft = s.server_settings_draft.as_ref();
	let verification = draft.map(|d| d.verification_level).unwrap_or(0);
	let filter = draft.map(|d| d.explicit_content_filter).unwrap_or(0);
	let mut page = page_header(
		"safety",
		"server-settings-page-safety",
		Some("server-settings-safety-subtitle"),
	);
	page = page.child(
		text(t("server-settings-safety-verification"))
			.font(TextStyle::new(15.0, 600.0))
			.color(col_strong()),
	);
	page = page.child(
		muted_text(t("server-settings-safety-verification-help")).key("safety-verification-hint"),
	);
	let mut levels = col().w_full().gap(2.0);
	for (value, (label_key, detail_key)) in VERIFICATION_LEVELS.iter().enumerate() {
		let value = value as u8;
		levels = levels.child(radio_row(
			&format!("server-verification-{value}"),
			t(label_key),
			Some(t(detail_key)),
			verification == value,
			move |a: &mut App| {
				if let Some(d) = a.server_settings_draft.as_mut() {
					d.verification_level = value;
				}
			},
		));
	}
	page = page.child(card("server-safety-verification-card", levels));

	page = page.child(
		text(t("server-settings-safety-filter"))
			.font(TextStyle::new(15.0, 600.0))
			.color(col_strong()),
	);
	page =
		page.child(muted_text(t("server-settings-safety-filter-help")).key("safety-filter-hint"));
	let mut filters = col().w_full().gap(2.0);
	for (value, label_key) in CONTENT_FILTERS.iter().enumerate() {
		let value = value as u8;
		filters = filters.child(radio_row(
			&format!("server-content-filter-{value}"),
			t(label_key),
			None,
			filter == value,
			move |a: &mut App| {
				if let Some(d) = a.server_settings_draft.as_mut() {
					d.explicit_content_filter = value;
				}
			},
		));
	}
	page = page.child(card("server-safety-filter-card", filters));
	page
}

fn emojis_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("emoji", "server-settings-page-emoji", None);
	if let Some(view) = s.core.server_admin.emojis.as_ref() {
		let mut list = col().key("server-emoji-list").w_full().gap(2.0);
		for item in view.items.iter().take(64) {
			list = list.child(
				row()
					.key(format!("server-emoji-{}", item.emoji.id.0))
					.w_full()
					.h(32.0)
					.center_y()
					.child(body_text(item.emoji.name.clone()).truncate()),
			);
		}
		if view.items.is_empty() {
			list = list.child(empty_state(
				"server-emoji-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-emoji-load", guild, 3));
	}
	page
}

fn stickers_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("stickers", "server-settings-page-stickers", None);
	if let Some(view) = s.core.server_admin.stickers.as_ref() {
		let mut list = col().key("server-sticker-list").w_full().gap(2.0);
		for item in view.items.iter().take(64) {
			list = list.child(
				row()
					.key(format!("server-sticker-{}", item.sticker.id.0))
					.w_full()
					.h(32.0)
					.center_y()
					.child(body_text(item.sticker.name.clone()).truncate()),
			);
		}
		if view.items.is_empty() {
			list = list.child(empty_state(
				"server-sticker-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-sticker-load", guild, 4));
	}
	page
}

fn members_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("members", "server-settings-page-members", None);
	if let Some(view) = s.core.server_admin.members.as_ref() {
		let mut list = col().key("server-member-list").w_full().gap(2.0);
		for member in view.items.iter().take(64) {
			let name = member
				.nick
				.clone()
				.filter(|n| !n.is_empty())
				.unwrap_or_else(|| member.user.name.clone());
			list = list.child(
				row()
					.key(format!("server-member-{}", member.user.id.0))
					.w_full()
					.h(32.0)
					.center_y()
					.child(body_text(name).truncate().grow(1.0))
					.child(
						muted_text(format!("{}", member.roles.len())).key("server-member-roles"),
					),
			);
		}
		if view.items.is_empty() {
			list = list.child(empty_state(
				"server-member-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-member-load", guild, 5));
	}
	page
}

fn roles_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("roles", "server-settings-page-roles", None);
	if let Some(catalog) = s.core.server_admin.roles.as_ref() {
		let mut list = col().key("server-role-list").w_full().gap(2.0);
		for role in catalog.items.iter().take(64) {
			list = list.child(
				row()
					.key(format!("server-role-{}", role.id.0))
					.w_full()
					.h(32.0)
					.center_y()
					.child(body_text(role.name.clone()).truncate()),
			);
		}
		if catalog.items.is_empty() {
			list = list.child(empty_state(
				"server-role-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-role-load", guild, 6));
	}
	page
}

fn invites_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("invites", "server-settings-page-invites", None);
	if let Some(snapshot) = s.core.server_admin.invites.as_ref() {
		let mut list = col().key("server-invite-list").w_full().gap(2.0);
		for invite in snapshot.items.iter().take(64) {
			list = list.child(
				row()
					.key(format!("server-invite-{}", invite.code))
					.w_full()
					.h(32.0)
					.center_y()
					.child(body_text(invite.code.clone()).truncate().grow(1.0))
					.child(
						muted_text(invite.channel_name.clone().unwrap_or_default())
							.key("server-invite-channel"),
					),
			);
		}
		if snapshot.items.is_empty() {
			list = list.child(empty_state(
				"server-invite-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-invite-load", guild, 7));
	}
	page
}

fn integrations_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("integrations", "server-settings-page-integrations", None);
	if let Some(snapshot) = s.core.server_admin.integrations.as_ref() {
		let mut list = col().key("server-integration-list").w_full().gap(2.0);
		let mut rows = 0usize;
		if let Some(items) = snapshot.integrations.as_ref() {
			for item in items.iter().take(32) {
				rows += 1;
				list = list.child(
					row()
						.key(format!("server-integration-{}", item.id.0))
						.w_full()
						.h(32.0)
						.center_y()
						.child(body_text(item.name.clone()).truncate()),
				);
			}
		}
		if let Some(items) = snapshot.webhooks.as_ref() {
			for item in items.iter().take(32) {
				rows += 1;
				let name = item
					.name
					.clone()
					.unwrap_or_else(|| format!("Webhook {}", item.id.0));
				list = list.child(
					row()
						.key(format!("server-webhook-{}", item.id.0))
						.w_full()
						.h(32.0)
						.center_y()
						.child(body_text(name).truncate()),
				);
			}
		}
		if rows == 0 {
			list = list.child(empty_state(
				"server-integration-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-integration-load", guild, 8));
	}
	page
}

fn audit_log_page(s: &App, guild: model::Id) -> El {
	let mut page = page_header("audit-log", "server-settings-page-audit-log", None);
	if let Some(log) = s.core.server_admin.audit_log.as_ref() {
		let mut list = col().key("server-audit-list").w_full().gap(2.0);
		for entry in log.entries.iter().take(64) {
			list = list.child(
				row()
					.key(format!("server-audit-{}", entry.id.0))
					.w_full()
					.h(32.0)
					.center_y()
					.child(
						body_text(format!("#{} · action {}", entry.id.0, entry.action_type))
							.truncate(),
					),
			);
		}
		if log.entries.is_empty() {
			list = list.child(empty_state(
				"server-audit-empty",
				"server-settings-page-body-reload-server-settings",
			));
		}
		page = page.child(list);
	} else {
		page = page.child(load_row("server-audit-load", guild, 9));
	}
	page
}
