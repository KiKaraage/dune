//! Full profile viewer (egui `profiles.rs` parity, M2 shell slice).
//!
//! Centered modal opened from the docked profile card's "View Full
//! Profile" action. Header reuses the card's fields (banner, avatar,
//! name, @username, pronouns, bio, roles); the Board/Activity/Friends/
//! Servers tabs render loading or empty states only — the client-core
//! seam carries no board/activity/mutual data yet, so those bodies stay
//! honest placeholders until upstream grows them. Webhook users never
//! open the full viewer (egui gate); the anchored popover and the
//! message/call/note/nickname actions are follow-up slices.

use crate::{
	App, avatar_tile, body_text, chrome_icon, col_faint, col_input, col_muted, col_selected,
	col_sidebar, col_strong, guild_initials, hairline_h, muted_text,
};
use model::Id;
use rune::{El, TextStyle, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
	Board,
	Activity,
	Friends,
	Servers,
}

impl Tab {
	const ALL: [Tab; 4] = [Tab::Board, Tab::Activity, Tab::Friends, Tab::Servers];

	fn key(self) -> &'static str {
		match self {
			Tab::Board => "profiles-board",
			Tab::Activity => "profiles-show-activity",
			Tab::Friends => "profiles-show-mutual-friends",
			Tab::Servers => "profiles-show-mutual-servers",
		}
	}

	fn id(self) -> &'static str {
		match self {
			Tab::Board => "board",
			Tab::Activity => "activity",
			Tab::Friends => "friends",
			Tab::Servers => "servers",
		}
	}
}

pub struct Dialog {
	pub user: Id,
	pub tab: Tab,
}

/// Open the full viewer for `user`, reusing the profile-request doorway.
/// No-op for webhook users (egui: webhooks never show the full profile)
/// or unknown users.
pub fn open(a: &mut App, user: Id) {
	let Some(found) = crate::user_by_id(a, user) else {
		return;
	};
	if found.webhook {
		return;
	}
	let guild = a
		.core
		.selected
		.and_then(|c| a.core.channel(c))
		.and_then(|c| c.guild);
	if let Some(cmd) = a.core.request_profile(user, guild) {
		a.drain(Some(cmd));
	}
	a.profile_viewer = Some(Dialog {
		user,
		tab: Tab::Board,
	});
	a.core.revision += 1;
}

pub fn close(a: &mut App) {
	a.profile_viewer = None;
	a.core.revision += 1;
}

fn tab_button(s: &App, tab: Tab) -> El {
	let selected = s.profile_viewer.as_ref().is_some_and(|d| d.tab == tab);
	el().key(format!("profile-tab-{}", tab.id()))
		.radius(6.0)
		.fill(if selected {
			col_selected()
		} else {
			col_input()
		})
		.px(12.0)
		.py(6.0)
		.center()
		.on_press(move |a: &mut App| {
			if let Some(d) = a.profile_viewer.as_mut() {
				d.tab = tab;
			}
			a.core.revision += 1;
		})
		.child(body_text(t(tab.key())).color(if selected { col_strong() } else { col_muted() }))
}

pub fn draw(s: &App) -> El {
	let Some(dialog) = s.profile_viewer.as_ref() else {
		return el().key("profile-viewer-missing").w(0.0).h(0.0);
	};
	let Some(user) = crate::user_by_id(s, dialog.user) else {
		return el().key("profile-viewer-missing").w(0.0).h(0.0);
	};
	let profile = s
		.core
		.profile
		.as_ref()
		.filter(|v| v.user == user.id)
		.and_then(|v| v.data.clone());
	let loading = profile.is_none();
	let bio = profile.as_ref().map(|p| p.bio.clone()).unwrap_or_default();
	let pronouns = profile
		.as_ref()
		.map(|p| p.pronouns.clone())
		.unwrap_or_default();
	let guild = s
		.core
		.channel(s.core.selected.unwrap_or(Id(0)))
		.and_then(|c| c.guild);
	let mut roles: Vec<String> = Vec::new();
	if let Some(g) = guild
		&& let Some(members) = &s.core.members
	{
		for slot in members.slots.iter().flatten() {
			if let model::MemberSlot::Person(m) = slot
				&& m.user.id == user.id
				&& let Some(all) = s.core.guild_roles(g)
			{
				for rid in &m.roles {
					if let Some(role) = all.iter().find(|r| r.id == *rid) {
						roles.push(role.name.clone());
					}
				}
			}
		}
	}

	let mut card = col().key("profile-viewer").w_full().gap(10.0);
	card = card.child(
		row()
			.w_full()
			.center_y()
			.gap(8.0)
			.child(
				text(user.name.clone())
					.font(TextStyle::new(20.0, 600.0))
					.color(col_strong())
					.grow(1.0)
					.key("profile-viewer-name"),
			)
			.child(
				el().key("profile-viewer-close")
					.w(28.0)
					.h(28.0)
					.radius(14.0)
					.fill(col_input())
					.center()
					.on_press(|a: &mut App| close(a))
					.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
			),
	);
	card = card.child(
		el().key("profile-viewer-banner")
			.w_full()
			.h(88.0)
			.radius(8.0)
			.fill(crate::azure())
			.center(),
	);
	card = card.child(
		row()
			.w_full()
			.gap(12.0)
			.center_y()
			.child(avatar_tile(
				"profile-viewer-avatar".into(),
				&guild_initials(&user.name),
				80.0,
				col_sidebar(),
			))
			.child(
				col()
					.grow(1.0)
					.gap(2.0)
					.child(
						muted_text(
							user.username
								.as_deref()
								.map(|u| format!("@{u}"))
								.unwrap_or_default(),
						)
						.key("profile-viewer-username"),
					)
					.child(if pronouns.is_empty() {
						el().key("profile-viewer-pronouns-empty").w(0.0).h(0.0)
					} else {
						muted_text(pronouns).key("profile-viewer-pronouns")
					}),
			),
	);
	if !bio.is_empty() {
		card = card.child(muted_text(bio).key("profile-viewer-bio"));
	}
	if !roles.is_empty() {
		card = card.child(muted_text(roles.join(" · ")).key("profile-viewer-roles"));
	}
	if loading {
		card = card.child(
			muted_text(t("profiles-show-loading-profile"))
				.color(col_faint())
				.key("profile-viewer-loading"),
		);
	}
	card = card.child(hairline_h());

	let mut tabs = row().key("profile-viewer-tabs").w_full().gap(8.0);
	for tab in Tab::ALL {
		tabs = tabs.child(tab_button(s, tab));
	}
	card = card.child(tabs);

	let body_key = if loading {
		"profile-viewer-loading-body"
	} else {
		match dialog.tab {
			Tab::Board => "profile-viewer-board-empty",
			Tab::Activity => "profile-viewer-activity-empty",
			Tab::Friends | Tab::Servers => "profile-viewer-mutuals-empty",
		}
	};
	let body_text_key = match dialog.tab {
		Tab::Board if !loading => "profiles-board-empty",
		Tab::Activity if !loading => "profiles-activity-empty",
		Tab::Friends | Tab::Servers if !loading => "profiles-mutuals-empty",
		_ => "profiles-show-loading-profile",
	};
	card = card.child(
		muted_text(t(body_text_key))
			.color(col_muted())
			.key(body_key),
	);

	crate::overlays::modal_layer("profile-viewer-modal", 720.0, card)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn open_sets_board_tab_and_ignores_unknown() {
		let mut app = App::demo();
		let known = app
			.core
			.members
			.as_ref()
			.and_then(|m| {
				m.slots.iter().flatten().find_map(|slot| match slot {
					model::MemberSlot::Person(person) => Some(person.user.id),
					_ => None,
				})
			})
			.expect("demo members");
		open(&mut app, known);
		let dialog = app.profile_viewer.as_ref().expect("viewer open");
		assert_eq!(dialog.user, known);
		assert_eq!(dialog.tab, Tab::Board);
		open(&mut app, Id(u64::MAX));
		assert_eq!(app.profile_viewer.as_ref().unwrap().user, known);
	}
}
