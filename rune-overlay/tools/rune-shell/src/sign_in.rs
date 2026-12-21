//! Sign-in screen and session lifecycle glue (J52).
//!
//! Mirrors the egui app's session-end flow (`apps/desktop/src/sign_in.rs`):
//! when the headless host ends the session (terminal failure, expiry
//! forget) or an explicit logout runs, the shell lands here instead of
//! sitting on a dead chat UI. The form accepts an owner-supplied user
//! token — the same credential the egui app's token entry accepts
//! (`SessionSecret::from_owner_input`) — persists it via the local
//! credential store, and connects through the headless host. The
//! native web-login/QR flow is a follow-up (it needs a platform login
//! view); token entry is the recovery path that keeps a logged-in
//! user's shell usable after expiry.

use crate::{App, body_text, col_input, col_main, col_muted, col_strong, muted_text};
use rune::{Color, El, TextEdit, TextStyle, col, el, row, text, text_input};

/// Session-local sign-in draft + credential status line.
#[derive(Default)]
pub struct State {
	/// Owner-supplied token draft (never logged, never persisted
	/// anywhere but the credential store on submit).
	pub token: TextEdit,
	/// Credential status (`failure.label()` on terminal, save errors,
	/// "Signed out." after logout). Empty when nothing to show.
	pub status: String,
}

impl State {
	/// Whether the sign-in screen should gate the shell: real mode
	/// (not the demo fixture) and the core is not authenticated and
	/// not mid-connect. Demo mode never gates (it has no session).
	pub fn gates(app: &App) -> bool {
		!app.core.demo
			&& !matches!(
				app.core.auth,
				client_core::auth::AuthState::Authenticated
					| client_core::auth::AuthState::Authenticating
			)
	}
}

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

/// Shared submit path for the button and Enter in the token field:
/// validate through the same owner-input path, then sign in. The
/// draft clears either way so the token never lingers in UI state.
pub(crate) fn submit_token(a: &mut App) {
	if a.core.auth == client_core::auth::AuthState::Authenticating {
		return;
	}
	let raw = a.sign_in_ui.token.text.trim().to_owned();
	a.sign_in_ui.token = TextEdit::new("");
	match client_core::auth::SessionSecret::from_owner_input(raw) {
		Ok(secret) => a.sign_in(secret),
		Err(failure) => {
			a.core.auth = client_core::auth::AuthState::Failed;
			a.core.status = failure.label();
			a.sign_in_ui.status = failure.label().to_owned();
			a.notify(failure.label());
		}
	}
	a.core.revision += 1;
}

/// Centered sign-in card: title, token field, status line, Sign In /
/// Continue with demo actions. The field clears on submit and the
/// value never leaves the credential store.
pub fn screen(s: &App) -> El {
	let waiting = s.core.auth == client_core::auth::AuthState::Authenticating;
	let status = if s.sign_in_ui.status.is_empty() {
		s.core.status.to_owned()
	} else {
		s.sign_in_ui.status.clone()
	};
	let card = col()
		.key("sign-in-card")
		.w(420.0)
		.radius(16.0)
		.fill(col_input())
		.px(32.0)
		.py(28.0)
		.gap(14.0)
		.child(
			text(t("main-sign-in-screen-serein"))
				.font(TextStyle::new(20.0, 600.0))
				.color(col_strong())
				.key("sign-in-title"),
		)
		.child(
			body_text(t("main-restoring-screen-welcome-back"))
				.color(col_muted())
				.key("sign-in-subtitle"),
		)
		.child(
			text_input(&s.sign_in_ui.token, TextStyle::new(14.0, 400.0))
				.key("sign-in-token")
				.w_full()
				.h(40.0)
				.radius(8.0)
				.fill(col_main())
				.placeholder("Token", col_muted())
				.on_edit(|a: &mut App| &mut a.sign_in_ui.token)
				.on_submit(|a: &mut App, _tx: &mut rune::Tx| submit_token(a)),
		)
		.child(if status.is_empty() {
			el().key("sign-in-status-empty").h(0.0)
		} else {
			text(status.clone())
				.font(TextStyle::new(13.0, 400.0))
				.color(Color::srgb(0xef5561))
				.key("sign-in-status")
		})
		.child(
			row()
				.key("sign-in-actions")
				.gap(10.0)
				.child(
					el()
						.key("sign-in-submit")
						.grow(1.0)
						.h(40.0)
						.radius(8.0)
						.fill(if waiting {
							col_muted()
						} else {
							Color::srgb(0x5865f2)
						})
						.center()
						.on_press(|a: &mut App| submit_token(a))
						.child(
							body_text(if waiting {
								"Connecting…"
							} else {
								"Log In"
							})
							.color(col_strong())
							.key("sign-in-submit-label"),
						),
				)
				.child(
					el()
						.key("sign-in-demo")
						.h(40.0)
						.radius(8.0)
						.px(16.0)
						.center()
						.on_press(|a: &mut App| {
							a.host = None;
							a.login_entry = None;
							a.core = test_support::chat_demo_state();
							a.sign_in_ui.token = TextEdit::new("");
							a.sign_in_ui.status.clear();
							a.core.revision += 1;
						})
						.child(
							muted_text("Preview demo")
								.key("sign-in-demo-label"),
						),
				),
		)
		.child(
			muted_text(t(
				"main-sign-in-screen-independent-and-open-source-not-affiliated-with-discord",
			))
			.font(TextStyle::new(12.0, 400.0))
			.key("sign-in-independence"),
		);
	col()
		.key("sign-in-screen")
		.w_full()
		.h_full()
		.fill(col_main())
		.center()
		.child(card)
}
