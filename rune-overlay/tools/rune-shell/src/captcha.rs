//! Ephemeral verification widget (upstream `platform::captcha` parity,
//! J50): creates the capability-bound local hCaptcha page, validates the
//! result handoff, and owns the platform helpers the Linux view needs.
//! The token is never present in this page; navigation is limited to the
//! local page and hCaptcha origins, downloads are cancelled, and the
//! session is ephemeral with credential storage disabled.

use client_core::captcha::{Challenge, Solution};

/// The verification page's address. The page is local (a base URL on
/// Linux): no Discord document is fetched and no token is present.
pub const PAGE: &str = "https://discord.com/channels/@me";

/// An HTTP CONNECT proxy shared with REST, so the webview takes the
/// client's network route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proxy {
	pub host: String,
	pub port: u16,
}

pub(super) fn config(challenge: &Challenge, dark: bool, capability: &str) -> serde_json::Value {
	serde_json::json!({
		"capability": capability,
		"sitekey": challenge.sitekey(),
		"rqdata": challenge.rqdata(),
		"invisible": challenge.invisible(),
		"dark": dark,
	})
}

pub(super) fn page(
	challenge: &Challenge,
	dark: bool,
) -> Result<(String, String, String), &'static str> {
	let mut random = [0_u8; 32];
	getrandom::fill(&mut random).map_err(|_| "Verification could not start.")?;
	let capability = random
		.iter()
		.map(|byte| format!("{byte:02x}"))
		.collect::<String>()
		+ ":";
	let cfg = config(challenge, dark, &capability);
	let script = include_str!("captcha_assets/captcha.js")
		.replace("__SEREIN_CAPTCHA_CONFIG__", &cfg.to_string());
	let html = include_str!("captcha_assets/captcha.html")
		.replace("__THEME__", if dark { "dark" } else { "light" })
		.replace("__BACKGROUND__", if dark { "#18191c" } else { "#f7f8fa" })
		.replace("__FOREGROUND__", if dark { "#dbdee1" } else { "#313338" });
	Ok((capability, script, html))
}

pub(super) fn parse_result(body: &str, capability: &str) -> Option<Result<Solution, &'static str>> {
	if body.len() > 8270 {
		return None;
	}
	let payload = body.strip_prefix(capability)?;
	Some(if let Some(value) = payload.strip_prefix("verified:") {
		match Solution::new(value.to_owned()) {
			Some(solution) => Ok(solution),
			None => Err("Verification expired. Please try again."),
		}
	} else {
		Err(match payload {
			"cancelled:" => "Verification cancelled.",
			"expired:" => "Verification expired. Please try again.",
			"error:" => "Verification could not load. Try again or open the invite in Discord.",
			_ => return None,
		})
	})
}

pub(crate) fn hcaptcha_origin(value: &str) -> bool {
	url::Url::parse(value).is_ok_and(|url| {
		url.scheme() == "https"
			&& url.username().is_empty()
			&& url.password().is_none()
			&& url.port_or_known_default() == Some(443)
			&& url
				.host_str()
				.is_some_and(|host| host == "hcaptcha.com" || host.ends_with(".hcaptcha.com"))
	})
}

pub(crate) fn verification_storage_domains(
	expected: &str,
	current: Option<&str>,
	requesting: Option<&str>,
) -> bool {
	current == Some(expected)
		&& requesting
			.is_some_and(|domain| domain == "hcaptcha.com" || domain.ends_with(".hcaptcha.com"))
}

#[cfg(target_os = "linux")]
pub(crate) fn ensure_gtk_application_id() {
	static INIT: std::sync::Once = std::sync::Once::new();
	INIT.call_once(|| {
		use gtk4::gio::prelude::ApplicationExt;
		let app = gtk4::gio::Application::new(
			Some("cz.viceverse.serein"),
			gtk4::gio::ApplicationFlags::empty(),
		);
		if let Err(error) = app.register(gtk4::gio::Cancellable::NONE) {
			eprintln!("Linux verification: GApplication registration failed: {error}");
		}
		std::mem::forget(app);
	});
}

#[cfg(target_os = "linux")]
pub(crate) fn ensure_webkit_locale() -> Result<(), &'static str> {
	let flatpak = std::path::Path::new("/.flatpak-info").is_file()
		|| std::env::var_os("FLATPAK_ID").is_some();
	if flatpak && !gtk4::glib::charset().0 {
		return Err(
			"Serein Flatpak login/verification requires a UTF-8 locale. Repair runtime languages and restart Serein; see Flatpak troubleshooting.",
		);
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn storage_domains_require_expected_page_and_hcaptcha() {
		for page in ["discord.com", "verification.invalid"] {
			for domain in ["hcaptcha.com", "newassets.hcaptcha.com"] {
				assert!(verification_storage_domains(page, Some(page), Some(domain)));
			}
			for domain in [
				None,
				Some("evil.test"),
				Some("hcaptcha.com.evil.test"),
				Some("evilhcaptcha.com"),
			] {
				assert!(!verification_storage_domains(page, Some(page), domain));
			}
		}
	}

	#[test]
	fn parse_result_is_capability_bound() {
		let cap = "abcd:";
		assert!(matches!(
			parse_result("abcd:verified:pass", cap),
			Some(Ok(_))
		));
		assert!(matches!(parse_result("abcd:cancelled:", cap), Some(Err(_))));
		assert!(parse_result("nope:verified:pass", cap).is_none());
		assert!(parse_result(&format!("abcd:verified:{}", "x".repeat(9000)), cap).is_none());
	}
}
