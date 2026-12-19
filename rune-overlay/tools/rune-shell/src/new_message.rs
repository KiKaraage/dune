//! New Message / group-recipient picker (egui `new_message.rs` parity).
//!
//! A bounded friend picker for starting a 1:1 DM or a group DM, and for adding
//! one recipient to an existing group DM. It reads the shipped
//! `client_core::State` seam and drains the same `OpenDm`/`CreateGroup`/
//! `AddRecipient` commands the egui shell issues; this binary never opens a
//! connection, so commands are recorded by `App::drain` like the composer.

use crate::{
	App, avatar_tile, body_text, col_input, col_muted, col_selected, col_sidebar, col_strong,
	muted_text,
};
use client_core::user_actions::MAX_GROUP_RECIPIENTS;
use rune::{TextEdit, TextStyle, col, el, row, text};

const FRIENDS: usize = 16;

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

fn initials(name: &str) -> String {
	let letters: String = name
		.split_whitespace()
		.filter_map(|word| word.chars().next())
		.take(2)
		.collect();
	if letters.is_empty() {
		"?".to_owned()
	} else {
		letters.to_uppercase()
	}
}

fn dialog_button(
	key: &str,
	label: String,
	enabled: bool,
	primary: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> rune::El {
	let mut button = el()
		.key(key.to_owned())
		.radius(6.0)
		.fill(if primary { crate::azure() } else { col_input() })
		.px(14.0)
		.py(8.0)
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

fn friend_row(app: &App, user: &model::User, selected: bool, enabled: bool) -> rune::El {
	let id = user.id;
	let name = app.core.user_display_name(user).to_owned();
	let handle = app.core.friend_username(id).unwrap_or_default().to_owned();
	let fill = if selected {
		col_selected()
	} else {
		col_input()
	};
	let row_el = row()
		.key(format!("new-message-row-{id}"))
		.w_full()
		.h(42.0)
		.gap(10.0)
		.center_y()
		.radius(6.0)
		.px(10.0)
		.fill(fill);
	let row_el = if enabled {
		row_el.on_press(move |a: &mut App| {
			a.toggle_new_message_selection(id);
		})
	} else {
		row_el
	};
	row_el
		.child(avatar_tile(
			format!("new-message-avatar-{id}"),
			&initials(&name),
			32.0,
			col_sidebar(),
		))
		.child(
			col()
				.grow(1.0)
				.gap(1.0)
				.child(body_text(name).truncate().key("new-message-name"))
				.child(
					muted_text(if handle.is_empty() {
						"@unknown".into()
					} else {
						format!("@{handle}")
					})
					.truncate(),
				),
		)
		.child(
			body_text(if selected { "✓" } else { "+" }).color(if selected {
				col_strong()
			} else {
				col_muted()
			}),
		)
}

pub fn dialog(s: &App) -> rune::El {
	let group = s.new_message_group;
	if s.new_message_generation != s.core.generation {
		return el().key("new-message-stale").w(0.0).h(0.0);
	}
	let query = s.new_message_query.text.trim().to_lowercase();
	let words: Vec<&str> = query.split_whitespace().collect();
	let mut matches: Vec<(String, model::User)> = Vec::new();
	for friend in s.core.friends() {
		if let Some(group) = group
			&& !s.core.group_recipient_eligible(group, friend.id)
		{
			continue;
		}
		let name = s.core.user_display_name(friend).to_lowercase();
		let handle = s
			.core
			.friend_username(friend.id)
			.unwrap_or_default()
			.to_lowercase();
		if words
			.iter()
			.all(|word| name.contains(word) || handle.contains(word))
		{
			matches.push((name, friend.clone()));
		}
	}
	matches.sort_by(|(left, left_id), (right, right_id)| {
		left.cmp(right)
			.then_with(|| left_id.id.0.cmp(&right_id.id.0))
	});
	matches.truncate(FRIENDS);

	let full_group = group.is_some_and(|channel| matches!(s.core.group_dm_slots(channel), Some(0)));
	let pending = if s.new_message_group.is_some() {
		s.core.group_action_pending()
	} else {
		s.core.user_action_pending()
	};
	let selected_one = s.new_message_selected.len() == 1;
	let selected_count = s.new_message_selected.len();
	let ready = if s.new_message_group.is_some() {
		selected_one && !full_group && !pending && (s.core.demo || s.core.gateway_connected)
	} else {
		(1..=MAX_GROUP_RECIPIENTS).contains(&selected_count)
			&& !full_group
			&& !pending
			&& (s.core.demo || s.core.gateway_connected)
	};
	let title = if s.new_message_group.is_some() {
		"group-add-title"
	} else {
		"new-message-title"
	};
	let subtitle = if s.new_message_group.is_some() {
		"group-add-subtitle"
	} else {
		"new-message-subtitle"
	};
	let action = if s.new_message_group.is_some() {
		"group-add-confirm"
	} else {
		"new-message-create"
	};

	let mut card = col()
		.key("new-message-card")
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
							text(t(title))
								.font(TextStyle::new(18.0, 600.0))
								.color(col_strong())
								.key("new-message-title"),
						)
						.child(muted_text(t(subtitle)).key("new-message-subtitle")),
				)
				.child(
					el().key("new-message-close")
						.w(28.0)
						.h(28.0)
						.radius(14.0)
						.fill(col_input())
						.center()
						.on_press(|a: &mut App| a.close_new_message())
						.child(body_text("✕").color(col_muted())),
				),
		)
		.child(
			row()
				.w_full()
				.h(40.0)
				.gap(8.0)
				.center_y()
				.radius(6.0)
				.fill(col_input())
				.px(10.0)
				.child(
					rune::text_input(&s.new_message_query, TextStyle::new(14.0, 400.0))
						.key("new-message-search")
						.grow(1.0)
						.placeholder(t("new-message-search"), col_muted()),
				),
		);
	if s.new_message_group.is_some() {
		card = card.child(muted_text(t("new-message-hint")).key("new-message-hint-text"));
	}
	if full_group {
		card = card.child(
			muted_text(t("group-add-full"))
				.color(col_muted())
				.key("group-add-full-text"),
		);
	}
	if let Some(error) = s.new_message_error.as_deref() {
		card = card.child(
			muted_text(error)
				.color(rune::Color::srgb(0xef5561))
				.key("new-message-error"),
		);
	}

	let mut list = col().key("new-message-list").w_full().gap(2.0);
	if matches.is_empty() {
		list = list.child(muted_text(t("new-message-no-people-found")).key("new-message-empty"));
	}
	for (_, user) in &matches {
		let selected = s.new_message_selected.contains(&user.id);
		let enabled =
			!pending && !full_group && (selected || selected_count < MAX_GROUP_RECIPIENTS);
		list = list.child(friend_row(s, user, selected, enabled));
	}
	card = card.child(list);
	card = card.child(
		row()
			.w_full()
			.justify_end()
			.gap(8.0)
			.child(dialog_button(
				"new-message-cancel",
				t("new-message-cancel"),
				s.new_message_submitted.is_none(),
				false,
				|a| a.close_new_message(),
			))
			.child(dialog_button(
				"new-message-create",
				t(action),
				ready,
				true,
				|a| a.submit_new_message(),
			)),
	);
	crate::overlays::modal_layer("new-message-modal", 460.0, card)
}

impl App {
	pub fn open_new_message(&mut self, group: Option<model::Id>) {
		if self.core.user.is_none() && !self.core.demo {
			self.notify("Sign in to start a message.");
			return;
		}
		self.new_message_open = true;
		self.new_message_group = group;
		self.new_message_selected.clear();
		self.new_message_query = TextEdit::new("");
		self.new_message_error = None;
		self.new_message_submitted = None;
		self.new_message_generation = self.core.generation;
		self.core.revision += 1;
	}

	pub fn close_new_message(&mut self) {
		self.new_message_open = false;
		self.new_message_group = None;
		self.new_message_selected.clear();
		self.new_message_query = TextEdit::new("");
		self.new_message_error = None;
		self.new_message_submitted = None;
		self.core.revision += 1;
	}

	pub fn toggle_new_message_selection(&mut self, user: model::Id) {
		if self.new_message_group.is_some() {
			if self.new_message_selected.contains(&user) {
				self.new_message_selected.clear();
			} else {
				self.new_message_selected.clear();
				self.new_message_selected.push(user);
			}
		} else if let Some(index) = self.new_message_selected.iter().position(|id| *id == user) {
			self.new_message_selected.remove(index);
		} else if self.new_message_selected.len() < MAX_GROUP_RECIPIENTS {
			self.new_message_selected.push(user);
		} else {
			self.new_message_error = Some(t("group-add-full"));
		}
		self.new_message_error = None;
		self.core.revision += 1;
	}

	pub fn submit_new_message(&mut self) {
		let Some(group) = self.new_message_group else {
			if self.new_message_selected.is_empty() {
				return;
			}
			let cmd = if self.new_message_selected.len() == 1 {
				let user = self.new_message_selected[0];
				match self.core.friend(user) {
					Some(friend) => {
						let friend = friend.clone();
						self.core.open_user_dm(&friend)
					}
					None => None,
				}
			} else {
				self.core.create_group_dm(&self.new_message_selected)
			};
			match cmd {
				Some(cmd) => {
					self.drain(Some(cmd));
					self.close_new_message();
				}
				None => self.new_message_error = Some(self.core.status.to_owned()),
			}
			return;
		};

		if self.new_message_selected.len() != 1 {
			self.new_message_error = Some(t("new-message-hint"));
			return;
		}
		let user = self.new_message_selected[0];
		match self.core.add_group_recipient(group, user) {
			Some(cmd) => {
				self.drain(Some(cmd));
				self.close_new_message();
			}
			None => self.new_message_error = Some(self.core.status.to_owned()),
		}
	}
}
