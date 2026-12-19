//! Start-a-thread modal (egui `thread_create.rs` parity).
//!
//! Opens from a message's Create Thread action or the channel header, prefills
//! a bounded name suggestion from the starter message, and submits through
//! `client_core::State::request_channel_action` with `Action::CreateThread`.

use crate::{App, body_text, chrome_icon, col_faint, col_input, col_muted, col_strong, muted_text};
use rune::{El, TextStyle, col, el, row, text};

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

/// First non-empty line, collapsed, cut at a word boundary near 60 chars.
pub fn suggested_name(text: &str) -> String {
	let line = text
		.lines()
		.map(str::trim)
		.find(|line| !line.is_empty())
		.unwrap_or_default();
	let words: Vec<&str> = line.split_whitespace().collect();
	let mut out = String::new();
	for word in words {
		let next = out.chars().count() + word.chars().count() + usize::from(!out.is_empty());
		if next > 60 {
			break;
		}
		if !out.is_empty() {
			out.push(' ');
		}
		out.push_str(word);
	}
	if out.is_empty() {
		line.chars().take(60).collect()
	} else {
		out
	}
}

fn dialog_button(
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

pub fn dialog(s: &App) -> El {
	let Some(channel) = s.thread_create_channel else {
		return el().key("thread-create-missing").w(0.0).h(0.0);
	};
	let from_message = s.thread_for.is_some();
	let pending = s.core.channel_action_pending();
	let name = s.thread_name_edit.text.trim();
	let valid = client_core::channel_actions::valid_name(name);
	let can_submit = valid && !pending && (s.core.demo || s.core.gateway_connected);
	let mut card = col()
		.key("thread-create-dialog")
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
							text(t("thread-create-show-create-thread"))
								.font(TextStyle::new(18.0, 600.0))
								.color(col_strong())
								.key("thread-create-title"),
						)
						.child(
							muted_text(t(if from_message {
								"thread-create-show-the-selected-message-starts-the-thread-everyone-who-can-see"
							} else {
								"thread-create-show-everyone-who-can-see-this-channel-can-see-the-thread"
							}))
							.key("thread-create-subtitle"),
						),
				)
				.child(
					el().key("thread-create-close")
						.w(28.0)
						.h(28.0)
						.radius(14.0)
						.fill(col_input())
						.center()
						.on_press(|a: &mut App| a.close_thread_create())
						.child(chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
				),
		)
		.child(
			muted_text(t("thread-create-show-thread-name"))
				.color(col_strong())
				.key("thread-create-name-label"),
		)
		.child(
			row()
				.w_full()
				.h(40.0)
				.radius(6.0)
				.fill(col_input())
				.px(10.0)
				.center_y()
				.child(
					rune::text_input(&s.thread_name_edit, TextStyle::new(14.0, 400.0))
						.key("thread-create-name")
						.grow(1.0)
						.max_len(100)
						.placeholder(t("thread-create-show-thread-name"), col_faint())
						.on_edit(|a: &mut App| &mut a.thread_name_edit),
				),
		);
	if let Some(status) = s
		.core
		.channel_action_status(channel)
		.filter(|_| !s.core.channel_action_succeeded(channel))
	{
		card = card.child(
			muted_text(status.to_owned())
				.color(rune::Color::srgb(0xef5561))
				.key("thread-create-error"),
		);
	}
	card = card.child(
		row()
			.w_full()
			.justify_end()
			.gap(8.0)
			.child(dialog_button(
				"thread-create-cancel",
				t("thread-create-show-cancel"),
				true,
				false,
				|a| a.close_thread_create(),
			))
			.child(dialog_button(
				"thread-create-create",
				t("thread-create-show-create"),
				can_submit,
				true,
				|a| a.submit_thread_create(),
			)),
	);
	crate::overlays::modal_layer("thread-create-modal", 420.0, card)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn suggested_name_bounds_length_and_cuts_words() {
		let text = "This is a very long first line of a message that will exceed sixty characters easily when words are counted";
		let suggested = suggested_name(text);
		assert!(suggested.len() <= 60);
		assert_eq!(
			suggested,
			"This is a very long first line of a message that will exceed"
		);
	}

	#[test]
	fn suggested_name_handles_short_and_empty_text() {
		assert_eq!(
			suggested_name("   Hello world!  \nSecond line"),
			"Hello world!"
		);
		assert_eq!(suggested_name(""), "");
	}
}
