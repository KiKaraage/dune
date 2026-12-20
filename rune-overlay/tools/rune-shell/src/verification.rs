//! Runtime verification/captcha modal (egui `verification.rs` parity,
//! M4/J50): the one pending challenge at a time, idle lock card first,
//! then the active widget placeholder while a solver runs. The modal
//! never touches the token; solving itself lives in `solver` (Linux
//! WebKit window) and resumes through `client_core::resume_verification`
//! with the host write queue handling `VerifiedUpload` natively.
//!
//! Demo/offline: Verify marks active but no provider request is made
//! (`start_requested` stays false), matching upstream demo behavior.

use crate::{
	App, body_text, chrome_icon, col_faint, col_input, col_muted, col_sidebar, col_strong,
	muted_text,
};
use rune::{Color, El, TextStyle, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

/// Session-local verification panel state (upstream `VerificationUi`).
#[derive(Default)]
pub struct State {
	pub verification: Option<client_core::captcha::Verification>,
	pub bounds: Option<[f32; 4]>,
	pub start_requested: bool,
	pub active: bool,
	pub error: Option<&'static str>,
	generation: u64,
}

impl State {
	fn reset(&mut self) {
		*self = Self::default();
	}
}

/// Cancel the pending challenge and reset the panel (upstream cancel
/// path shared by Cancel/close/Escape).
pub fn cancel(a: &mut App) {
	let Some((verification, _)) = a.core.verification() else {
		a.verification_ui.reset();
		return;
	};
	a.verification_ui.reset();
	a.core.cancel_verification(verification);
	a.core.revision += 1;
}

/// Keep the panel in sync with the core (poll hook): a new
/// challenge/generation resets transient state; expiry releases the
/// pending write through the core.
pub fn sync(a: &mut App) -> bool {
	a.core.expire_verification();
	let Some((verification, _)) = a.core.verification() else {
		if a.verification_ui.verification.is_some() {
			a.verification_ui.reset();
			return true;
		}
		return false;
	};
	if a.verification_ui.verification != Some(verification)
		|| a.verification_ui.generation != a.core.generation
	{
		a.verification_ui = State {
			verification: Some(verification),
			generation: a.core.generation,
			..State::default()
		};
		return true;
	}
	false
}

fn action_button(
	key: &str,
	label: String,
	enabled: bool,
	on_press: impl Fn(&mut App) + 'static,
) -> El {
	let mut el = el()
		.key(key.to_owned())
		.radius(6.0)
		.fill(if enabled { crate::azure() } else { col_input() })
		.px(14.0)
		.py(8.0)
		.center()
		.child(body_text(label).color(if enabled { col_strong() } else { col_muted() }));
	if enabled {
		el = el.on_press(move |a: &mut App| {
			on_press(a);
			a.core.revision += 1;
		});
	}
	el
}

fn secondary_button(key: &str, label: String, on_press: impl Fn(&mut App) + 'static) -> El {
	el().key(key.to_owned())
		.radius(6.0)
		.fill(col_input())
		.px(14.0)
		.py(8.0)
		.center()
		.on_press(move |a: &mut App| {
			on_press(a);
			a.core.revision += 1;
		})
		.child(body_text(label).color(col_strong()))
}

pub fn dialog(s: &App) -> El {
	let Some((verification, _)) = s.core.verification() else {
		return el().key("verification-missing").w(0.0).h(0.0);
	};
	use client_core::captcha::Verification;
	let invite = matches!(verification, Verification::Invite { .. });
	let (id, subtitle_key, body_key) = match verification {
		Verification::Invite { .. } => (
			"invite-verification",
			"verification-show-complete-the-check-to-join-this-server",
			"verification-show-discord-requires-a-security-check-before-you-can-join",
		),
		Verification::Friend { .. } => (
			"friend-verification",
			"verification-show-complete-the-check-to-send-this-friend-request",
			"verification-show-discord-requires-a-security-check-before-you-can-add-this",
		),
		Verification::Direct { .. } => (
			"direct-verification",
			"verification-show-complete-the-check-to-open-this-conversation",
			"verification-show-discord-requires-a-security-check-before-you-can-message",
		),
		Verification::Message { .. } => (
			"message-verification",
			"verification-show-complete-the-check-to-send-this-message",
			"verification-show-discord-requires-a-security-check-before-this-message",
		),
	};
	let invite_title = invite
		.then(|| {
			s.core
				.invites
				.get(&s.core.invite_join.code)
				.and_then(|(_, preview)| preview.as_ref())
				.and_then(|preview| preview.as_ref().ok())
				.and_then(|preview| preview.embed.title.as_deref())
		})
		.flatten()
		.map(str::to_owned);
	let official = if invite {
		format!("https://discord.com/invite/{}", s.core.invite_join.code)
	} else {
		"https://discord.com/channels/@me".to_owned()
	};
	let body = if s.core.demo {
		t("verification-show-offline-preview-no-verification-service-is-contacted")
	} else {
		t(body_key)
	};
	let active = s.verification_ui.active;

	let mut card = col().key(id).w_full().gap(12.0);
	card = card.child(
		text(t("verification-show-verification-required"))
			.font(TextStyle::new(18.0, 600.0))
			.color(col_strong())
			.key("verification-title"),
	);
	card = card.child(muted_text(t(subtitle_key)).key("verification-subtitle"));
	if let Some(title) = invite_title {
		card = card.child(
			text(title)
				.font(TextStyle::new(16.0, 600.0))
				.color(col_strong())
				.key("verification-invite-title"),
		);
	}

	if active {
		// The widget is laid over this rectangle; the text shows only
		// while it loads (upstream bounds contract for the solver).
		let placeholder = el()
			.key("verification-widget")
			.w_full()
			.h(320.0)
			.radius(10.0)
			.fill(col_input())
			.center()
			.child(
				col()
					.key("verification-loading")
					.gap(6.0)
					.items_center()
					.child(
						text(t("verification-show-loading-verification"))
							.font(TextStyle::new(16.0, 600.0))
							.color(col_strong()),
					)
					.child(muted_text(body.clone()).w(360.0)),
			);
		card = card.child(placeholder);
	} else {
		let quick = col()
			.key("verification-quick-check")
			.w_full()
			.radius(10.0)
			.fill(col_input())
			.px(16.0)
			.py(16.0)
			.gap(4.0)
			.child(
				row()
					.w_full()
					.gap(12.0)
					.child(
						el().key("verification-lock-badge")
							.w(36.0)
							.h(36.0)
							.radius(18.0)
							.fill(crate::azure())
							.center()
							.child(chrome_icon(&rune_kit_core::glyphs::LOCK, 18.0)),
					)
					.child(
						col()
							.grow(1.0)
							.gap(4.0)
							.child(
								body_text(t("verification-show-one-quick-check"))
									.color(col_strong()),
							)
							.child(muted_text(body.clone())),
					),
			);
		card = card.child(quick);
		card = card.child(
			muted_text(t("verification-show-safer-in-the-official-discord-app"))
				.color(Color::srgb(0xf0b232))
				.key("verification-safer-note"),
		);
		let official_for_press = official.clone();
		card = card.child(
			el().key("verification-open-discord")
				.radius(6.0)
				.fill(col_input())
				.px(14.0)
				.py(8.0)
				.center()
				// Open the official page, then cancel the pending write
				// (upstream: the step is finished in Discord instead).
				.on_press(move |a: &mut App, tx: &mut rune::Tx| {
					let _ = tx.open_url(&official_for_press);
					cancel(a);
				})
				.child(body_text(t("verification-show-open-discord")).color(col_strong())),
		);
	}

	if let Some(error) = s.verification_ui.error {
		card = card.child(
			muted_text(error.to_owned())
				.color(Color::srgb(0xef5561))
				.key("verification-error"),
		);
	}

	let mut footer = row().w_full().justify_end().gap(8.0);
	if !active {
		footer = footer.child(action_button(
			"verification-verify",
			t("verification-show-verify"),
			true,
			|a: &mut App| {
				a.verification_ui.error = None;
				a.verification_ui.active = true;
				a.verification_ui.start_requested = !a.core.demo;
				a.core.revision += 1;
			},
		));
	}
	footer = footer.child(secondary_button(
		"verification-cancel",
		t("verification-show-cancel"),
		cancel,
	));
	card = card.child(footer);

	let _ = col_sidebar();
	let _ = col_faint();
	crate::overlays::modal_layer(id, 520.0, card)
}

/// Fixture-only: show the native verification flow without contacting a
/// provider (upstream `preview_verification` parity). Demo states only.
pub fn seed_demo(core: &mut client_core::State) {
	if !core.demo {
		return;
	}
	let code = "synthetic-verification".to_owned();
	core.invites.insert(
		code.clone(),
		(
			std::time::Instant::now(),
			Some(Ok(model::InvitePreview {
				guild: Some(model::Id(424242)),
				about: None,
				guild_icon: None,
				voice_channel: None,
				channel: None,
				embed: model::Embed {
					title: Some("Serein community".into()),
					..Default::default()
				},
			})),
		),
	);
	core.invite_join = Default::default();
	core.invite_join.code = code;
	core.invite_join.pending = true;
	core.apply(client_core::Envelope {
		generation: core.generation,
		event: client_core::Event::InviteChallenge {
			request: 0,
			challenge: Box::new(
				client_core::captcha::Challenge::new(
					"synthetic-preview".into(),
					None,
					None,
					None,
					false,
				)
				.expect("valid synthetic challenge"),
			),
		},
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Synthetic invite challenge in live (non-demo) core state, mirroring
	/// upstream `verification.rs` fixture: join request, then the service
	/// challenge envelope.
	fn fixture() -> client_core::State {
		let mut state = client_core::State {
			auth: client_core::auth::AuthState::Authenticated,
			gateway_connected: true,
			..Default::default()
		};
		state.invites.insert(
			"synthetic".into(),
			(
				std::time::Instant::now(),
				Some(Ok(model::InvitePreview {
					guild: Some(model::Id(42)),
					about: None,
					guild_icon: None,
					voice_channel: None,
					channel: None,
					embed: model::Embed {
						title: Some("A synthetic server".into()),
						..Default::default()
					},
				})),
			),
		);
		let Some(client_core::Command::JoinInvite { request, .. }) =
			state.join_invite("synthetic".into())
		else {
			panic!("join");
		};
		state.apply(client_core::Envelope {
			generation: state.generation,
			event: client_core::Event::InviteChallenge {
				request,
				challenge: Box::new(
					client_core::captcha::Challenge::new(
						"synthetic-key".into(),
						None,
						None,
						None,
						false,
					)
					.unwrap(),
				),
			},
		});
		state
	}

	#[test]
	fn seed_demo_opens_pending_challenge() {
		let mut core = test_support::demo_state();
		seed_demo(&mut core);
		assert!(
			core.verification().is_some(),
			"demo seed must surface one pending challenge"
		);
		assert!(
			matches!(
				core.verification().unwrap().0,
				client_core::captcha::Verification::Invite { .. }
			),
			"demo seed is the invite flow"
		);
	}

	#[test]
	fn sync_resets_on_new_challenge_and_cancel_releases() {
		let mut app = App::demo();
		app.core = fixture();
		assert!(sync(&mut app), "new challenge installs panel state");
		assert!(
			app.verification_ui.verification == app.core.verification().map(|(v, _)| v),
			"panel mirrors the pending challenge"
		);
		assert!(!app.verification_ui.active);
		cancel(&mut app);
		assert!(
			app.core.verification().is_none(),
			"cancel releases the write"
		);
		assert!(app.verification_ui.verification.is_none());
		assert!(!sync(&mut app), "steady state reports no change");
	}
}
