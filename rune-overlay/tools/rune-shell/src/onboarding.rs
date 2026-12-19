//! Rules screening and onboarding questions as a Rune modal (egui parity).
//!
//! Mirrors `crates/ui/src/onboarding.rs` against the shipped
//! `client_core::onboarding::Flow`: loads the form through `State::load_onboarding`,
//! renders prompts and verification fields from a session-local draft, and
//! submits through `State::submit_onboarding`. Offline/demo only, like the
//! rest of the shell; no network is opened here.

use crate::{
	App, body_text, col_border, col_faint, col_input, col_muted, col_selected, col_sidebar,
	col_strong, col_text, muted_text,
};
use rune::{Color, El, TextEdit, TextStyle, col, el, row, text};

/// Session-local answers for one onboarding flow.
pub struct State {
	pub key: Option<(model::Id, u64)>,
	seeded: bool,
	pub(crate) chosen: Vec<model::Id>,
	answers: Vec<model::onboarding::Answer>,
	texts: Vec<TextEdit>,
}

impl Default for State {
	fn default() -> Self {
		Self {
			key: None,
			seeded: false,
			chosen: Vec::new(),
			answers: Vec::new(),
			texts: Vec::new(),
		}
	}
}

fn t(key: &str) -> String {
	crate::i18n::translate(key)
}

fn seed(state: &mut State, form: &model::onboarding::Form) {
	state.chosen = form
		.onboarding
		.as_ref()
		.map(|o| o.responses.clone())
		.unwrap_or_default();
	state.answers = form
		.verification
		.as_ref()
		.map(|v| {
			v.fields
				.iter()
				.map(|field| match &field.kind {
					model::onboarding::FieldKind::Terms => model::onboarding::Answer::Terms(false),
					model::onboarding::FieldKind::MultipleChoice => {
						model::onboarding::Answer::Choice(None)
					}
					_ => model::onboarding::Answer::Text(String::new()),
				})
				.collect()
		})
		.unwrap_or_default();
	state.texts = form
		.verification
		.as_ref()
		.map(|v| v.fields.iter().map(|_| TextEdit::new("")).collect())
		.unwrap_or_default();
	state.seeded = true;
}

fn verification_answers(
	state: &State,
	form: &model::onboarding::Form,
) -> Option<Vec<model::onboarding::Answer>> {
	let verification = form.verification.as_ref()?;
	Some(
		verification
			.fields
			.iter()
			.enumerate()
			.map(|(index, field)| match &field.kind {
				model::onboarding::FieldKind::Terms => model::onboarding::Answer::Terms(matches!(
					state.answers.get(index),
					Some(model::onboarding::Answer::Terms(true))
				)),
				model::onboarding::FieldKind::MultipleChoice => state
					.answers
					.get(index)
					.cloned()
					.unwrap_or(model::onboarding::Answer::Choice(None)),
				model::onboarding::FieldKind::TextInput
				| model::onboarding::FieldKind::Paragraph => model::onboarding::Answer::Text(
					state
						.texts
						.get(index)
						.map(|edit| edit.text.clone())
						.unwrap_or_default(),
				),
				model::onboarding::FieldKind::Unknown => {
					model::onboarding::Answer::Text(String::new())
				}
			})
			.collect(),
	)
}

fn complete(state: &State, form: &model::onboarding::Form) -> bool {
	form.onboarding
		.as_ref()
		.is_none_or(|o| o.complete(&state.chosen))
		&& form.verification.as_ref().is_none_or(|v| {
			verification_answers(state, form).is_some_and(|answers| v.complete(&answers))
		})
}

pub fn seed_demo(core: &mut client_core::State) {
	let guild = core.guilds.first().map(|g| g.id).unwrap_or(model::Id(10));
	core.open_onboarding(guild);
	let Some(client_core::Command::Onboarding { guild, request, .. }) = core.load_onboarding()
	else {
		return;
	};
	let form = model::onboarding::Form {
		onboarding: Some(model::onboarding::Onboarding {
			prompts: vec![model::onboarding::Prompt {
				id: model::Id(70),
				title: "What brings you here?".into(),
				single_select: false,
				required: true,
				options: vec![
					model::onboarding::PromptOption {
						id: model::Id(71),
						title: "Chat".into(),
						description: Some("Say hello in the channels".into()),
						emoji: Some("💬".into()),
					},
					model::onboarding::PromptOption {
						id: model::Id(72),
						title: "Voice".into(),
						description: Some("Join a call".into()),
						emoji: Some("🎧".into()),
					},
				],
			}],
			responses: vec![],
		}),
		verification: Some(model::onboarding::Verification {
			version: Some("1".into()),
			description: Some("Read the rules before chatting.".into()),
			fields: vec![
				model::onboarding::Field {
					kind: model::onboarding::FieldKind::Terms,
					wire_kind: "TERMS".into(),
					label: "Server rules".into(),
					description: Some("Be kind and keep it civil.".into()),
					placeholder: None,
					rules: vec!["Be kind.".into(), "No spam.".into()],
					choices: vec![],
					required: true,
				},
				model::onboarding::Field {
					kind: model::onboarding::FieldKind::MultipleChoice,
					wire_kind: "MULTIPLE_CHOICE".into(),
					label: "How did you find us?".into(),
					description: None,
					placeholder: None,
					rules: vec![],
					choices: vec!["A friend".into(), "Search".into()],
					required: false,
				},
				model::onboarding::Field {
					kind: model::onboarding::FieldKind::TextInput,
					wire_kind: "TEXT_INPUT".into(),
					label: "Anything else?".into(),
					description: None,
					placeholder: Some("Optional note".into()),
					rules: vec![],
					choices: vec![],
					required: false,
				},
			],
		}),
	};
	let _ = core.apply(client_core::Envelope {
		generation: core.generation,
		event: client_core::Event::Onboarding(client_core::onboarding::Event::Loaded {
			guild,
			request,
			result: Ok(Box::new(form)),
		}),
	});
}

/// Keep the draft in sync with the shipped flow. Returns true when it changed
/// something the view should repaint.
pub fn sync(a: &mut App) -> bool {
	let Some((guild, generation)) = a
		.core
		.onboarding
		.flow
		.as_ref()
		.map(|f| (f.guild, a.core.generation))
	else {
		if a.onboarding_ui.key.is_some() {
			a.onboarding_ui = State::default();
			return true;
		}
		return false;
	};
	let mut changed = false;
	if a.onboarding_ui.key != Some((guild, generation)) {
		a.onboarding_ui = State {
			key: Some((guild, generation)),
			..State::default()
		};
		changed = true;
	}
	let form = a.core.onboarding.flow.as_ref().and_then(|f| f.form.clone());
	if !a.onboarding_ui.seeded
		&& let Some(form) = form.as_ref()
	{
		seed(&mut a.onboarding_ui, form);
		changed = true;
	}
	let cmd = a.core.load_onboarding();
	if cmd.is_some() {
		a.drain(cmd);
		changed = true;
	}
	changed
}

pub fn close(a: &mut App) {
	a.core.close_onboarding();
	if a.core.onboarding.flow.is_none() {
		a.onboarding_ui = State::default();
	}
	a.core.revision += 1;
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

fn prompt_view(s: &App, prompt: &model::onboarding::Prompt) -> El {
	let mut card = col()
		.key(format!("onboarding-prompt-{}", prompt.id.0))
		.w_full()
		.gap(6.0);
	let title = if prompt.required {
		format!("{} *", prompt.title)
	} else {
		prompt.title.clone()
	};
	card = card
		.child(
			text(title)
				.font(TextStyle::new(16.0, 600.0))
				.color(col_strong()),
		)
		.child(
			muted_text(t(if prompt.single_select {
				"onboarding-prompt-pick-one"
			} else {
				"onboarding-prompt-pick-any"
			}))
			.key("onboarding-prompt-hint"),
		);
	let sibling_ids: Vec<model::Id> = prompt.options.iter().map(|o| o.id).collect();
	for (index, option) in prompt
		.options
		.iter()
		.take(model::onboarding::MAX_OPTIONS)
		.enumerate()
	{
		let id = option.id;
		let selected = s.onboarding_ui.chosen.contains(&id);
		let siblings = sibling_ids.clone();
		let single = prompt.single_select;
		let mut body = col().grow(1.0).child(
			body_text(option.title.clone())
				.truncate()
				.color(if selected { col_strong() } else { col_text() }),
		);
		if let Some(description) = option.description.as_ref().filter(|d| !d.is_empty()) {
			body = body.child(muted_text(description.clone()).truncate());
		}
		let emoji = option.emoji.clone().unwrap_or_default();
		let mut option_row = row()
			.key(format!("onboarding-option-{}-{index}", prompt.id.0))
			.w_full()
			.min_h(44.0)
			.radius(8.0)
			.gap(10.0)
			.center_y()
			.px(10.0)
			.fill(if selected {
				col_selected()
			} else {
				col_sidebar()
			})
			.border(
				if selected { 2.0 } else { 1.0 },
				if selected {
					crate::azure()
				} else {
					col_border()
				},
			)
			.on_press(move |a: &mut App| {
				let draft = &mut a.onboarding_ui;
				if draft.chosen.contains(&id) {
					draft.chosen.retain(|chosen| *chosen != id);
				} else {
					if single {
						draft.chosen.retain(|chosen| !siblings.contains(chosen));
					}
					draft.chosen.push(id);
				}
				a.core.revision += 1;
			});
		if !emoji.is_empty() {
			option_row = option_row.child(
				el().key("onboarding-option-emoji")
					.w(28.0)
					.center_y()
					.child(text(emoji)),
			);
		}
		option_row = option_row.child(body);
		card = card.child(option_row);
	}
	card
}

fn field_view(s: &App, index: usize, field: &model::onboarding::Field) -> El {
	let mut body = col()
		.key(format!("onboarding-field-{index}"))
		.w_full()
		.gap(4.0)
		.child(
			body_text(if field.required {
				format!("{} *", field.label)
			} else {
				field.label.clone()
			})
			.color(col_strong()),
		);
	if let Some(description) = field.description.as_ref().filter(|d| !d.is_empty()) {
		body = body.child(muted_text(description.clone()).key("onboarding-field-description"));
	}
	for rule in field.rules.iter().take(model::onboarding::MAX_RULES) {
		body = body.child(muted_text(format!("• {rule}")).key("onboarding-field-rule"));
	}
	match &field.kind {
		model::onboarding::FieldKind::Terms => {
			let agreed = matches!(
				s.onboarding_ui.answers.get(index),
				Some(model::onboarding::Answer::Terms(true))
			);
			body = body.child(
				row()
					.key(format!("onboarding-field-{index}-terms"))
					.w_full()
					.min_h(36.0)
					.gap(8.0)
					.center_y()
					.on_press(move |a: &mut App| {
						if let Some(answer) = a.onboarding_ui.answers.get_mut(index) {
							let next = match answer {
								model::onboarding::Answer::Terms(true) => false,
								_ => true,
							};
							*answer = model::onboarding::Answer::Terms(next);
						}
						a.core.revision += 1;
					})
					.child(
						el().key("onboarding-check")
							.w(18.0)
							.h(18.0)
							.radius(4.0)
							.fill(if agreed { crate::azure() } else { col_input() })
							.border(1.0, col_border()),
					)
					.child(body_text(t("onboarding-field-agree")).truncate().grow(1.0)),
			);
		}
		model::onboarding::FieldKind::MultipleChoice => {
			let selected = match s.onboarding_ui.answers.get(index) {
				Some(model::onboarding::Answer::Choice(choice)) => *choice,
				_ => None,
			};
			for (choice_index, choice) in field
				.choices
				.iter()
				.take(model::onboarding::MAX_CHOICES)
				.enumerate()
			{
				let is_selected = selected == Some(choice_index);
				body = body.child(
					row()
						.key(format!("onboarding-choice-{index}-{choice_index}"))
						.w_full()
						.min_h(32.0)
						.gap(8.0)
						.center_y()
						.on_press(move |a: &mut App| {
							if let Some(answer) = a.onboarding_ui.answers.get_mut(index) {
								*answer = model::onboarding::Answer::Choice(Some(choice_index));
							}
							a.core.revision += 1;
						})
						.child(
							el().key("onboarding-radio")
								.w(16.0)
								.h(16.0)
								.radius(8.0)
								.fill(if is_selected {
									crate::azure()
								} else {
									col_border()
								}),
						)
						.child(body_text(choice.clone()).truncate().grow(1.0)),
				);
			}
		}
		model::onboarding::FieldKind::TextInput | model::onboarding::FieldKind::Paragraph => {
			let placeholder = field.placeholder.clone().unwrap_or_default();
			// A view can run before the poll hook seeds the draft on a newly
			// loaded form; render an empty editor for that one frame.
			let empty = TextEdit::new("");
			let edit = s.onboarding_ui.texts.get(index).unwrap_or(&empty);
			body = body.child(
				row()
					.w_full()
					.min_h(38.0)
					.radius(6.0)
					.fill(col_input())
					.px(10.0)
					.center_y()
					.child(
						rune::text_input(edit, TextStyle::new(14.0, 400.0))
							.key(format!("onboarding-field-{index}-input"))
							.grow(1.0)
							.max_len(field.max_chars())
							.placeholder(placeholder, col_faint())
							.on_edit(move |a: &mut App| {
								if index >= a.onboarding_ui.texts.len() {
									a.onboarding_ui
										.texts
										.resize_with(index + 1, || TextEdit::new(""));
								}
								&mut a.onboarding_ui.texts[index]
							}),
					),
			);
		}
		model::onboarding::FieldKind::Unknown => {
			body = body.child(
				muted_text(t("onboarding-field-unsupported"))
					.color(Color::srgb(0xef5561))
					.key("onboarding-unsupported"),
			);
		}
	}
	body
}

pub fn dialog(s: &App) -> El {
	let Some(flow) = s.core.onboarding.flow.as_ref() else {
		return el().key("onboarding-missing").w(0.0).h(0.0);
	};
	let guild_name = s
		.core
		.guild(flow.guild)
		.map(|g| g.name.clone())
		.unwrap_or_else(|| t("onboarding-show-this-server"));
	let title = crate::i18n::translate_args("onboarding-show-title", &[("server", &guild_name)]);
	let finished = flow.outcome.is_some()
		|| flow
			.form
			.as_ref()
			.is_some_and(model::onboarding::Form::is_empty);
	let ready = !flow.loading
		&& !flow.submitting
		&& flow
			.form
			.as_ref()
			.is_some_and(|f| complete(&s.onboarding_ui, f));
	let busy = flow.loading || flow.submitting;

	let mut card = col().key("server-onboarding").w_full().gap(10.0);
	card = card.child(
		row()
			.w_full()
			.center_y()
			.gap(8.0)
			.child(
				text(title)
					.font(TextStyle::new(18.0, 600.0))
					.color(col_strong())
					.grow(1.0)
					.key("onboarding-title"),
			)
			.child(
				el().key("onboarding-close-x")
					.w(28.0)
					.h(28.0)
					.radius(14.0)
					.fill(col_input())
					.center()
					.on_press(|a: &mut App| close(a))
					.child(crate::chrome_icon(&rune_kit_core::glyphs::CLOSE, 15.0)),
			),
	);
	card = card.child(muted_text(t("onboarding-show-subtitle")).key("onboarding-subtitle"));
	let mut body = col().key("onboarding-body").w_full().gap(8.0);
	if let Some(error) = flow.error {
		body = body.child(
			muted_text(error.to_owned())
				.color(Color::srgb(0xef5561))
				.key("onboarding-error"),
		);
	} else if let Some(outcome) = flow.outcome {
		let key = match outcome {
			model::onboarding::Outcome::Submitted => "onboarding-body-submitted",
			model::onboarding::Outcome::Rejected => "onboarding-body-rejected",
			model::onboarding::Outcome::Approved => "onboarding-body-all-set",
		};
		body = body.child(muted_text(t(key)).key("onboarding-outcome"));
	} else if flow.loading {
		body = body.child(muted_text(t("onboarding-body-loading")).key("onboarding-loading"));
	} else if let Some(form) = flow.form.as_ref() {
		if form.is_empty() {
			body = body.child(muted_text(t("onboarding-body-all-set")).key("onboarding-all-set"));
		} else {
			if let Some(onboarding) = form.onboarding.as_ref() {
				for prompt in onboarding
					.prompts
					.iter()
					.take(model::onboarding::MAX_PROMPTS)
				{
					body = body.child(prompt_view(s, prompt));
				}
			}
			if let Some(verification) = form.verification.as_ref() {
				body = body.child(
					text(t("onboarding-rules-heading"))
						.font(TextStyle::new(16.0, 600.0))
						.color(col_strong())
						.key("onboarding-rules-heading"),
				);
				if let Some(description) =
					verification.description.as_ref().filter(|d| !d.is_empty())
				{
					body = body
						.child(muted_text(description.clone()).key("onboarding-rules-description"));
				}
				if verification.needs_review() {
					body = body.child(
						muted_text(t("onboarding-rules-review")).key("onboarding-rules-review"),
					);
				}
				for (index, field) in verification
					.fields
					.iter()
					.take(model::onboarding::MAX_FIELDS)
					.enumerate()
				{
					body = body.child(field_view(s, index, field));
				}
			}
		}
	} else {
		body = body.child(muted_text(t("onboarding-body-loading")).key("onboarding-loading"));
	}
	card = card.child(body);

	let mut footer = row().w_full().justify_end().gap(8.0);
	if flow.error.is_some() {
		footer = footer.child(secondary_button(
			"onboarding-not-now",
			t("onboarding-show-not-now"),
			close,
		));
		footer = footer.child(action_button(
			"onboarding-retry",
			t("onboarding-show-try-again"),
			!busy,
			|a: &mut App| {
				a.core.retry_onboarding();
				a.core.revision += 1;
			},
		));
	} else if finished {
		footer = footer.child(action_button(
			"onboarding-finish",
			t("onboarding-show-close"),
			true,
			close,
		));
	} else {
		footer = footer.child(secondary_button(
			"onboarding-not-now",
			t("onboarding-show-not-now"),
			close,
		));
		footer = footer.child(action_button(
			"onboarding-finish",
			t(if busy {
				"onboarding-show-please-wait"
			} else {
				"onboarding-show-finish"
			}),
			ready,
			|a: &mut App| {
				let Some(form) = a.core.onboarding.flow.as_ref().and_then(|f| f.form.clone())
				else {
					return;
				};
				let submission = model::onboarding::Submission {
					onboarding: form
						.onboarding
						.as_ref()
						.map(|_| a.onboarding_ui.chosen.clone()),
					verification: verification_answers(&a.onboarding_ui, &form),
				};
				if let Some(cmd) = a.core.submit_onboarding(submission) {
					a.drain(Some(cmd));
				} else {
					a.notify(a.core.status.to_owned());
				}
				a.core.revision += 1;
			},
		));
	}
	card = card.child(footer);

	crate::overlays::modal_layer("server-onboarding-modal", 560.0, card)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn demo_form_completes_after_required_answers() {
		let mut core = test_support::demo_state();
		seed_demo(&mut core);
		let form = core
			.onboarding
			.flow
			.as_ref()
			.and_then(|f| f.form.clone())
			.expect("demo form");
		let mut state = State::default();
		seed(&mut state, &form);
		assert!(
			!complete(&state, &form),
			"required prompt/rules are unanswered"
		);
		state.chosen.push(model::Id(71));
		if let Some(answer) = state.answers.first_mut() {
			*answer = model::onboarding::Answer::Terms(true);
		}
		assert!(
			complete(&state, &form),
			"required answers complete the form"
		);
	}
}
