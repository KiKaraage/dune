//! Server invite picker and link settings (egui `server_invite.rs` parity).
//!
//! Uses the shipped `client_core::State` server-action seam: creates invite
//! links, renders friend rows with send status, and edits expiry/uses/temporary
//! options. Offline/demo data only; no network is opened here.

use crate::{
	App, body_text, chrome_icon, col_border, col_faint, col_input, col_muted, col_selected,
	col_sidebar, col_strong, muted_text,
};
use rune::{Color, El, TextStyle, Tx, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

pub const EXPIRY_SECONDS: [u32; 8] = [1800, 3600, 21600, 43200, 86400, 604800, 2592000, 0];
pub const USES: [u16; 7] = [0, 1, 5, 10, 25, 50, 100];

fn expiry_label(seconds: u32) -> String {
	let key = match seconds {
		1800 => "server-invite-expiry-label-30-minutes",
		3600 => "server-invite-expiry-label-1-hour",
		21600 => "server-invite-expiry-label-6-hours",
		43200 => "server-invite-expiry-label-12-hours",
		86400 => "server-invite-expiry-label-1-day",
		604800 => "server-invite-expiry-label-7-days",
		2592000 => "server-invite-expiry-label-30-days",
		_ => "server-invite-expiry-label-never",
	};
	t(key)
}

fn uses_label(uses: u16) -> String {
	if uses == 0 {
		t("server-invite-uses-label-no-limit")
	} else {
		uses.to_string()
	}
}

fn button(
	key: &str,
	label: String,
	enabled: bool,
	primary: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> El {
	let mut button = el()
		.key(key.to_owned())
		.radius(6.0)
		.fill(if !enabled {
			col_input()
		} else if primary {
			crate::azure()
		} else {
			col_input()
		})
		.px(12.0)
		.py(7.0)
		.center()
		.child(body_text(label).color(if enabled { col_strong() } else { col_muted() }));
	if enabled {
		button = button.on_press(move |a: &mut App| {
			on_press(a);
			a.core.revision += 1;
		});
	}
	button
}

fn close_button(a: &mut App) {
	a.server_invite_for = None;
	a.server_invite_settings = false;
	a.server_invite_search = rune::TextEdit::new("");
	a.core.revision += 1;
}

pub fn dialog(s: &App) -> El {
	let Some(guild) = s.server_invite_for else {
		return el().key("server-invite-missing").w(0.0).h(0.0);
	};
	let name = s
		.core
		.guild(guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| format!("Server {}", guild.0));
	if s.server_invite_settings {
		return settings_dialog(s, guild, name);
	}
	let mut card = col().key("server-invite-dialog").w_full().gap(8.0).child(
		row()
			.w_full()
			.center_y()
			.gap(8.0)
			.child(
				col()
					.grow(1.0)
					.child(
						text(format!("Invite friends to {name}"))
							.font(TextStyle::new(18.0, 600.0))
							.color(col_strong())
							.key("server-invite-title"),
					)
					.child(
						muted_text(t(
							"server-invite-show-share-a-link-so-friends-can-join-this-server",
						))
						.key("server-invite-subtitle"),
					),
			)
			.child(
				el().key("server-invite-close")
					.w(28.0)
					.h(28.0)
					.radius(14.0)
					.fill(col_input())
					.center()
					.on_press(|a: &mut App| close_button(a))
					.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
			),
	);

	// Channel picker: restricted to channels where the account may create invites.
	let mut eligible = s
		.core
		.channels
		.iter()
		.filter(|channel| s.core.can_create_server_invite(guild, channel.id))
		.map(|channel| (channel.id, channel.name.clone()))
		.collect::<Vec<_>>();
	eligible.truncate(64);
	let selected_channel = s
		.server_invite_channel
		.filter(|id| s.core.can_create_server_invite(guild, *id))
		.or_else(|| s.core.invite_channel(guild));
	let mut channel_row = col().key("server-invite-channel-picker").w_full().gap(4.0);
	channel_row = channel_row.child(muted_text(t(
		"server-invite-picker-recipients-will-land-in",
	)));
	if eligible.is_empty() {
		channel_row = channel_row.child(
			muted_text(t("server-invite-picker-no-eligible-channel"))
				.key("server-invite-no-channel"),
		);
	} else {
		let mut choices = row().w_full().gap(4.0).flex_wrap();
		for (index, (channel_id, channel_name)) in eligible.iter().enumerate() {
			let selected = selected_channel == Some(*channel_id);
			let channel_id = *channel_id;
			let channel_name = channel_name.clone();
			choices = choices.child(
				el().key(format!("server-invite-channel-{index}"))
					.radius(6.0)
					.fill(if selected {
						col_selected()
					} else {
						col_input()
					})
					.border(
						if selected { 2.0 } else { 1.0 },
						if selected {
							crate::azure()
						} else {
							col_border()
						},
					)
					.px(10.0)
					.py(6.0)
					.center()
					.on_press(move |a: &mut App| {
						a.server_invite_channel = Some(channel_id);
						a.core.clear_server_action_result(guild);
						let options = a.server_invite_options;
						let cmd = a
							.core
							.create_server_invite_with_options(guild, channel_id, options);
						a.drain(cmd);
						a.core.revision += 1;
					})
					.child(
						body_text(format!("# {channel_name}"))
							.truncate()
							.color(if selected { col_strong() } else { col_muted() }),
					),
			);
		}
		channel_row = channel_row.child(choices);
	}
	card = card.child(channel_row);

	// Friend search and invite rows.
	card = card.child(
		row()
			.w_full()
			.h(38.0)
			.radius(6.0)
			.fill(col_input())
			.px(10.0)
			.center_y()
			.child(
				rune::text_input(&s.server_invite_search, TextStyle::new(14.0, 400.0))
					.key("server-invite-search")
					.grow(1.0)
					.placeholder(t("server-invite-picker-search-for-friends"), col_faint())
					.on_edit(|a: &mut App| &mut a.server_invite_search),
			),
	);
	let query = s.server_invite_search.text.trim().to_lowercase();
	let mut friends = s
		.core
		.friends()
		.filter(|user| {
			query.is_empty()
				|| user.name.to_lowercase().contains(&query)
				|| s.core
					.friend_username(user.id)
					.is_some_and(|name| name.to_lowercase().contains(&query))
		})
		.take(48)
		.map(|user| (user.id, user.name.clone()))
		.collect::<Vec<_>>();
	friends.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
	let link_ready = s.core.created_invite(guild).is_some()
		&& !s.core.server_invite_pending()
		&& !s.core.server_action_pending();
	let mut friend_list = col().key("server-invite-friends").w_full().gap(2.0);
	for (index, (user_id, user_name)) in friends.iter().enumerate() {
		let status = s.core.server_invite_status(guild, *user_id);
		let (label, enabled) = match status {
			Some(client_core::server_actions::InviteStatus::Sending) => {
				(t("server-invite-picker-sending"), false)
			}
			Some(client_core::server_actions::InviteStatus::Sent) => {
				(t("server-invite-picker-sent"), false)
			}
			Some(client_core::server_actions::InviteStatus::Failed(
				client_core::auth::Failure::Ambiguous,
			)) => (t("server-invite-picker-uncertain"), false),
			Some(client_core::server_actions::InviteStatus::Failed(_)) => {
				(t("server-invite-picker-retry"), link_ready)
			}
			None => (t("server-invite-picker-invite"), link_ready),
		};
		let user_id = *user_id;
		let subtitle = match status {
			Some(client_core::server_actions::InviteStatus::Failed(failure)) => {
				failure.label().to_owned()
			}
			_ => s
				.core
				.friend_username(user_id)
				.unwrap_or_default()
				.to_owned(),
		};
		friend_list = friend_list.child(
			row()
				.key(format!("server-invite-friend-{index}"))
				.w_full()
				.min_h(46.0)
				.gap(8.0)
				.center_y()
				.px(6.0)
				.child(
					col()
						.grow(1.0)
						.child(body_text(user_name.clone()).truncate().color(col_strong()))
						.child(muted_text(subtitle).truncate()),
				)
				.child(button(
					&format!("server-invite-send-{index}"),
					label,
					enabled,
					false,
					move |a: &mut App| {
						let cmd = a.core.send_server_invite(guild, user_id);
						if cmd.is_none() {
							a.notify(a.core.status.to_owned());
						}
						a.drain(cmd);
					},
				)),
		);
	}
	if friends.is_empty() {
		let key = if !s.core.friends_known() {
			"server-invite-picker-friends-are-not-available-yet"
		} else if query.is_empty() {
			"server-invite-picker-no-friends-to-invite-yet-share-the-link-below"
		} else {
			"server-invite-picker-no-friends-match-your-search"
		};
		friend_list = friend_list.child(muted_text(t(key)).key("server-invite-friends-empty"));
	}
	card = card.child(friend_list);

	card = card.child(
		el().key("server-invite-divider")
			.w_full()
			.h(1.0)
			.fill(col_border()),
	);
	card = card.child(
		muted_text(t(
			"server-invite-picker-or-send-a-server-invite-link-to-a-friend",
		))
		.color(col_muted())
		.key("server-invite-link-heading"),
	);
	let link = s.core.created_invite(guild).map(str::to_owned);
	let pending = s.core.server_action_pending();
	let link_text = link.clone().unwrap_or_else(|| {
		if pending {
			"Creating invite link…".to_owned()
		} else {
			"Create a link to share".to_owned()
		}
	});
	let action_label = if link.is_some() {
		"Copy".to_owned()
	} else if pending {
		"Creating…".to_owned()
	} else {
		"Create link".to_owned()
	};
	let action_enabled = !pending && selected_channel.is_some();
	let mut link_row = row()
		.key("server-invite-link-row")
		.w_full()
		.min_h(40.0)
		.radius(8.0)
		.fill(col_sidebar())
		.border(1.0, col_border())
		.px(10.0)
		.gap(8.0)
		.center_y()
		.child(el().key("server-invite-link-text").grow(1.0).child(
			body_text(link_text).truncate().color(if link.is_some() {
				col_strong()
			} else {
				col_muted()
			}),
		));
	if let Some(link) = link.clone() {
		link_row = link_row.child(
			el().key("server-invite-copy")
				.radius(6.0)
				.fill(crate::azure())
				.px(12.0)
				.py(7.0)
				.center()
				.on_press(move |a: &mut App, tx: &mut Tx| {
					tx.copy(link.clone());
					a.notify("Copied");
					a.core.revision += 1;
				})
				.child(body_text(action_label).color(col_strong())),
		);
	} else if action_enabled {
		let channel = selected_channel.unwrap_or(model::Id(0));
		link_row = link_row.child(button(
			"server-invite-create-link",
			action_label,
			true,
			true,
			move |a: &mut App| {
				a.server_invite_channel = Some(channel);
				a.create_server_invite_link();
			},
		));
	} else {
		link_row = link_row.child(
			el().key("server-invite-create-link-disabled")
				.radius(6.0)
				.fill(col_input())
				.px(12.0)
				.py(7.0)
				.center()
				.child(body_text(action_label).color(col_muted())),
		);
	}
	card = card.child(link_row);

	let options = s
		.core
		.created_invite_options(guild)
		.unwrap_or(s.server_invite_options);
	let expiry_text = if options.max_age == 0 {
		t("server-invite-picker-your-invite-link-never-expires")
	} else {
		format!(
			"{} {}.",
			t("server-invite-picker-your-invite-link-expires-in"),
			expiry_label(options.max_age)
		)
	};
	card = card.child(
		row()
			.w_full()
			.gap(8.0)
			.center_y()
			.child(muted_text(expiry_text).key("server-invite-expiry"))
			.child(
				el().key("server-invite-edit-link")
					.px(4.0)
					.py(2.0)
					.center()
					.on_press(|a: &mut App| {
						if !a.core.server_action_pending() && !a.core.server_invite_pending() {
							a.server_invite_options = a
								.core
								.created_invite_options(a.server_invite_for.unwrap_or(model::Id(0)))
								.unwrap_or(a.server_invite_options);
							a.server_invite_settings = true;
							a.core.revision += 1;
						}
					})
					.child(muted_text(t("server-invite-picker-edit-link")).color(crate::azure())),
			),
	);
	if let Some(status) = s.core.server_action_status(guild)
		&& link.is_none()
	{
		card = card.child(
			muted_text(status.to_owned())
				.color(Color::srgb(0xefb34d))
				.key("server-invite-status"),
		);
	}
	if selected_channel.is_none() {
		card = card.child(
			muted_text(t(
				"server-invite-picker-you-need-create-invite-permission-in-a-channel-to-create",
			))
			.color(Color::srgb(0xefb34d))
			.key("server-invite-permission-warning"),
		);
	}
	if s.core.demo {
		card = card.child(
			muted_text(t("server-menu-show-offline-preview-no-server-changes"))
				.key("server-invite-demo"),
		);
	}
	crate::overlays::modal_layer("server-invite-modal", 540.0, card)
}

fn settings_dialog(s: &App, guild: model::Id, name: String) -> El {
	let options = s.server_invite_options;
	let pending = s.core.server_action_pending() || s.core.server_invite_pending();
	let mut card = col()
		.key("server-invite-settings-dialog")
		.w_full()
		.gap(10.0)
		.child(
			row()
				.w_full()
				.center_y()
				.gap(8.0)
				.child(
					col()
						.grow(1.0)
						.child(
							text("Invite Link Settings")
								.font(TextStyle::new(18.0, 600.0))
								.color(col_strong())
								.key("server-invite-settings-title"),
						)
						.child(muted_text(name).key("server-invite-settings-subtitle")),
				)
				.child(
					el().key("server-invite-settings-close")
						.w(28.0)
						.h(28.0)
						.radius(14.0)
						.fill(col_input())
						.center()
						.on_press(|a: &mut App| {
							a.server_invite_settings = false;
							a.core.revision += 1;
						})
						.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
				),
		)
		.child(
			muted_text(t(
				"server-invite-show-control-how-long-this-link-lasts-and-how-many-people",
			))
			.key("server-invite-settings-help"),
		);

	card = card.child(
		text(t("server-invite-settings-expire-after"))
			.font(TextStyle::new(14.0, 600.0))
			.color(col_strong()),
	);
	let mut expiry_row = row().w_full().gap(4.0).flex_wrap();
	for (index, seconds) in EXPIRY_SECONDS.iter().enumerate() {
		let selected = options.max_age == *seconds;
		let seconds = *seconds;
		expiry_row = expiry_row.child(
			el().key(format!("server-invite-expiry-{index}"))
				.radius(6.0)
				.fill(if selected {
					col_selected()
				} else {
					col_input()
				})
				.border(
					if selected { 2.0 } else { 1.0 },
					if selected {
						crate::azure()
					} else {
						col_border()
					},
				)
				.px(8.0)
				.py(6.0)
				.center()
				.on_press(move |a: &mut App| {
					a.server_invite_options.max_age = seconds;
					a.core.revision += 1;
				})
				.child(body_text(expiry_label(seconds)).color(if selected {
					col_strong()
				} else {
					col_muted()
				})),
		);
	}
	card = card.child(expiry_row);

	card = card.child(
		text(t("server-invite-settings-max-number-of-uses"))
			.font(TextStyle::new(14.0, 600.0))
			.color(col_strong()),
	);
	let mut uses_row = row().w_full().gap(4.0).flex_wrap();
	for (index, uses) in USES.iter().enumerate() {
		let selected = options.max_uses == *uses;
		let uses = *uses;
		uses_row = uses_row.child(
			el().key(format!("server-invite-uses-{index}"))
				.radius(6.0)
				.fill(if selected {
					col_selected()
				} else {
					col_input()
				})
				.border(
					if selected { 2.0 } else { 1.0 },
					if selected {
						crate::azure()
					} else {
						col_border()
					},
				)
				.px(8.0)
				.py(6.0)
				.center()
				.on_press(move |a: &mut App| {
					a.server_invite_options.max_uses = uses;
					a.core.revision += 1;
				})
				.child(body_text(uses_label(uses)).color(if selected {
					col_strong()
				} else {
					col_muted()
				})),
		);
	}
	card = card.child(uses_row);

	let temporary = options.temporary;
	card = card.child(crate::pages::switch_row(
        "server-invite-temporary",
        t("server-invite-settings-grant-temporary-membership"),
        Some(t("server-invite-settings-temporary-members-are-automatically-kicked-when-they-disconnect-unless-a")),
        temporary,
        move |a: &mut App| a.server_invite_options.temporary = !temporary,
    ));
	let channel = s
		.server_invite_channel
		.filter(|id| s.core.can_create_server_invite(guild, *id))
		.or_else(|| s.core.invite_channel(guild));
	card = card.child(
		row()
			.w_full()
			.justify_end()
			.gap(8.0)
			.child(button(
				"server-invite-settings-cancel",
				t("server-invite-settings-cancel"),
				true,
				false,
				|a| {
					a.server_invite_settings = false;
				},
			))
			.child(button(
				"server-invite-settings-generate",
				t(if pending {
					"server-invite-settings-generating"
				} else {
					"server-invite-settings-generate-a-new-link"
				}),
				!pending && channel.is_some(),
				true,
				move |a| {
					if let Some(channel) = channel {
						a.server_invite_channel = Some(channel);
						a.create_server_invite_link();
					}
					a.server_invite_settings = false;
				},
			)),
	);
	crate::overlays::modal_layer("server-invite-settings-modal", 520.0, card)
}
