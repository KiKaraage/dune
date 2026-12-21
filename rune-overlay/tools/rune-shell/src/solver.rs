//! Solver sync (upstream `apps/desktop/src/captcha.rs` parity, J50):
//! opens the ephemeral platform view once the panel's widget bounds are
//! recorded, polls it, and resumes the pending write with the solution.
//! The view is tied to `(generation, verification)`; any scope change,
//! demo mode, or loss of bounds closes it. On non-Linux targets there is
//! no embedded view yet, so activation surfaces the load error instead
//! of hanging (Open Discord remains the fallback).

use crate::App;
use client_core::captcha::Verification;

/// Owned solver view (Linux only for now).
pub struct Solver {
	#[cfg(target_os = "linux")]
	view: Option<(u64, Verification, crate::captcha_view::CaptchaView)>,
	#[cfg(not(target_os = "linux"))]
	view: Option<(u64, Verification)>,
}

impl Default for Solver {
	fn default() -> Self {
		Self { view: None }
	}
}

impl Solver {
	pub fn close(&mut self) {
		self.view = None;
	}

	/// Whether a solver view is open (J53 idle wake: the poll hook
	/// self-schedules while the view polls for a solution).
	pub fn has_view(&self) -> bool {
		self.view.is_some()
	}

	/// Advance the active challenge. Returns a resume command to drain
	/// when the user solved it. Mirrors upstream `Captcha::sync` minus
	/// the egui/winit bounds plumbing (the Linux view is a standalone
	/// window; bounds are recorded for parity but not needed to open).
	pub fn sync(&mut self, a: &mut App) -> bool {
		let allowed = !a.core.demo;
		let scope = a
			.core
			.verification()
			.map(|(flow, _)| (a.core.generation, flow));
		if !allowed {
			if !a.core.demo {
				a.verification_ui.active = false;
			}
			a.verification_ui.start_requested = false;
		}
		if !allowed
			|| !a.verification_ui.active
			|| self.view.as_ref().is_some_and(|slot| {
				let (generation, flow) = match slot {
					#[cfg(target_os = "linux")]
					(generation, flow, _) => (*generation, *flow),
					#[cfg(not(target_os = "linux"))]
					(generation, flow) => (*generation, *flow),
				};
				scope != Some((generation, flow))
			}) {
			self.close();
		}
		let start = a.verification_ui.bounds.is_some()
			&& std::mem::take(&mut a.verification_ui.start_requested);
		if start
			&& allowed
			&& let Some((flow, challenge)) = a.core.verification()
			&& a.verification_ui.verification == Some(flow)
		{
			self.close();
			#[cfg(target_os = "linux")]
			{
				let challenge = challenge.clone();
				match webview_proxy().and_then(|proxy| {
					crate::captcha_view::CaptchaView::open(
						(),
						&challenge,
						true,
						proxy.as_ref(),
						|| {},
					)
				}) {
					Ok(view) => {
						self.view = Some((a.core.generation, flow, view));
					}
					Err(error) => {
						a.verification_ui.active = false;
						a.verification_ui.error = Some(error);
						return true;
					}
				}
			}
			#[cfg(not(target_os = "linux"))]
			{
				a.verification_ui.active = false;
				a.verification_ui.error = Some("The native verification window could not open.");
				return true;
			}
		}
		#[cfg(target_os = "linux")]
		{
			let Some((_, flow, view)) = self.view.as_ref() else {
				return false;
			};
			let flow = *flow;
			let result = if view.expired() {
				Some(Err("Verification expired. Start the check again."))
			} else {
				view.poll()
			};
			if let Some(result) = result {
				self.close();
				a.verification_ui.active = false;
				match result {
					Ok(solution) => {
						let command = a.core.resume_verification(flow, solution);
						match command {
							Some(command) => {
								a.drain(Some(command));
								return true;
							}
							None => {
								a.verification_ui.error =
									Some("Verification expired. Start the check again.");
								return true;
							}
						}
					}
					Err(error) => {
						a.verification_ui.error = Some(error);
						return true;
					}
				}
			}
		}
		false
	}
}

/// Plain-HTTP proxy for the webview, mirroring upstream `webview_proxy`:
/// only unauthenticated HTTP proxies are usable; unavailable routes fail
/// closed with a Fluent-id-style error the panel shows verbatim upstream.
#[cfg(target_os = "linux")]
fn webview_proxy() -> Result<Option<crate::captcha::Proxy>, &'static str> {
	let snapshot = client_core::network_bypass::current();
	let url = match &snapshot.route {
		client_core::network_bypass::Route::Unavailable => {
			return Err("network-captcha-unavailable");
		}
		client_core::network_bypass::Route::Proxy {
			url,
			credentials: None,
		} => url,
		_ => return Ok(None),
	};
	let Some(url) = url::Url::parse(url)
		.ok()
		.filter(|url| url.scheme() == "http")
	else {
		return Ok(None);
	};
	Ok(url
		.host_str()
		.zip(url.port_or_known_default())
		.map(|(host, port)| crate::captcha::Proxy {
			host: host.to_owned(),
			port,
		}))
}
