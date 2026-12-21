//! Composer attachment staging (J55).
//!
//! Mirrors the egui app's `apps/desktop/src/uploads.rs` selection core
//! without the egui decode/preview worker: chosen paths are inspected
//! into `discord_api::upload::Source`s on a bounded worker (path
//! length, regular-file, size and filename fences live in `Source`),
//! admitted under the same count/total caps upstream enforces, and
//! held session-locally per composer scope `(generation, channel)`.
//! The tray renders filenames + human sizes; thumbnails/previews are
//! the media lane (follow-up). Spoiler state travels in `Source`
//! (`SPOILER_` prefix) — toggling renames via `set_spoiler`.

use discord_api::upload::{MAX_FILES, MAX_TOTAL_BYTES, Source};
use std::path::PathBuf;
use std::sync::mpsc;

/// One staged file: its inspected source plus the spoiler override the
/// tray toggles. `spoilering` mirrors upstream's per-file toggle.
pub struct Chosen {
	pub source: Source,
	pub spoiler: bool,
}

impl Chosen {
	pub fn filename(&self) -> &str {
		self.source.filename()
	}
	pub fn size(&self) -> u64 {
		self.source.size()
	}
}

/// Bounded result of one picker/drop admission round.
pub struct Pending {
	pub key: (u64, Option<model::Id>),
	pub receiver: mpsc::Receiver<Result<Vec<Chosen>, &'static str>>,
}

/// Session-local staging state owned by `App`.
#[derive(Default)]
pub struct Staging {
	pub chosen: Vec<Chosen>,
	pub scope: Option<(u64, model::Id)>,
	pending: Vec<Pending>,
	next_key: u64,
	/// Last admission error (shown in the tray), cleared on success.
	pub error: Option<&'static str>,
	/// Upload in flight for the pending row: `(nonce, progress, cancel)`.
	pub uploading: Option<(
		String,
		tokio::sync::watch::Receiver<discord_api::upload::Status>,
		tokio::sync::watch::Sender<bool>,
	)>,
}

pub fn human_size(bytes: u64) -> String {
	const KIB: u64 = 1024;
	const MIB: u64 = KIB * 1024;
	const GIB: u64 = MIB * 1024;
	if bytes >= GIB {
		format!("{:.1} GiB", bytes as f64 / GIB as f64)
	} else if bytes >= MIB {
		format!("{:.1} MiB", bytes as f64 / MIB as f64)
	} else if bytes >= KIB {
		format!("{:.1} KiB", bytes as f64 / KIB as f64)
	} else {
		format!("{bytes} B")
	}
}

impl Staging {
	/// Drop staging whenever the composer scope moved (channel switch,
	/// generation bump, logout). Upload-in-flight state survives a
	/// channel switch only for its own pending row (upstream scope
	/// parity: the tray belongs to the composer it was sent from).
	pub fn sync_scope(&mut self, generation: u64, selected: Option<model::Id>) {
		let scope = selected.map(|channel| (generation, channel));
		if self.scope != scope {
			self.chosen.clear();
			self.error = None;
			self.scope = scope;
		}
	}

	pub fn is_empty(&self) -> bool {
		self.chosen.is_empty()
	}

	pub fn busy(&self) -> bool {
		self.uploading.is_some() || !self.pending.is_empty()
	}

	/// (filename, size) pairs for `prepare_send_with_attachments`.
	pub fn files(&self) -> Vec<(String, u64)> {
		self.chosen
			.iter()
			.map(|c| (c.filename().to_owned(), c.size()))
			.collect()
	}

	/// Total staged bytes (tier gate + tray display).
	pub fn total(&self) -> u64 {
		self.chosen.iter().map(Chosen::size).sum()
	}

	/// Admit freshly picked/dropped paths on a bounded worker. The
	/// worker inspects each path (upstream `Source::inspect` fences)
	/// and applies the count/total caps against the current selection
	/// before anything enters the tray.
	pub fn admit_paths(&mut self, generation: u64, channel: model::Id, paths: Vec<PathBuf>) {
		if paths.is_empty() {
			return;
		}
		self.scope = Some((generation, channel));
		let (tx, rx) = mpsc::channel();
		let existing: Vec<u64> = self.chosen.iter().map(Chosen::size).collect();
		let existing_count = self.chosen.len();
		std::thread::spawn(move || {
			let result = (|| -> Result<Vec<Chosen>, &'static str> {
				if existing_count + paths.len() > MAX_FILES {
					return Err("Attach up to 10 files per message");
				}
				let mut chosen = Vec::with_capacity(paths.len());
				let mut total: u64 = existing.iter().sum();
				for path in paths {
					let source = Source::inspect_blocking(path)?;
					total += source.size();
					if total > MAX_TOTAL_BYTES {
						return Err(
							"Attachments must total at most 1 GB; account limits may be lower",
						);
					}
					chosen.push(Chosen { source, spoiler: false });
				}
				Ok(chosen)
			})();
			let _ = tx.send(result);
		});
		self.next_key += 1;
		self.pending.push(Pending {
			key: (self.next_key, Some(channel)),
			receiver: rx,
		});
	}

	/// Poll admission results (called from the poll hook).
	pub fn poll_pending(&mut self, generation: u64, selected: Option<model::Id>) -> bool {
		let scope = selected.map(|channel| (generation, channel));
		let mut changed = false;
		self.pending.retain(|pending| {
			match pending.receiver.try_recv() {
				Ok(Ok(chosen)) => {
					if scope == pending.key.1.map(|c| (generation, c))
						&& self.scope == scope
					{
						self.chosen.extend(chosen);
						self.error = None;
					}
					changed = true;
					false
				}
				Ok(Err(error)) => {
					self.error = Some(error);
					changed = true;
					false
				}
				Err(mpsc::TryRecvError::Empty) => true,
				Err(mpsc::TryRecvError::Disconnected) => {
					changed = true;
					false
				}
			}
		});
		changed
	}

	pub fn remove_at(&mut self, index: usize) {
		if !self.busy() && index < self.chosen.len() {
			self.chosen.remove(index);
			self.error = None;
		}
	}

	/// Flip one file's spoiler state (tray toggle). Renames through
	/// `Source::set_spoiler` so the wire filename gains/loses the
	/// `SPOILER_` prefix exactly like upstream.
	pub fn toggle_spoiler(&mut self, index: usize) {
		if self.busy() {
			return;
		}
		if let Some(chosen) = self.chosen.get_mut(index) {
			chosen.spoiler = !chosen.spoiler;
			chosen.source.set_spoiler(chosen.spoiler);
		}
	}

	/// Take the staged sources for a send from `channel` (upstream
	/// `take_source` parity). `None` when the scope moved or an upload
	/// is already running — the caller then returns the send unsent.
	pub fn take_source(
		&mut self,
		generation: u64,
		channel: model::Id,
	) -> Option<Vec<Source>> {
		if self.scope != Some((generation, channel)) || self.busy() {
			return None;
		}
		(!self.chosen.is_empty()).then(|| {
			std::mem::take(&mut self.chosen)
				.into_iter()
				.map(|c| c.source)
				.collect()
		})
	}

	/// Begin tracking an upload's progress watch (upstream
	/// `begin_upload` parity): returns the cancel sender the tray
	/// flips on Cancel, or `None` when a slot is already taken.
	pub fn begin_upload(
		&mut self,
		nonce: String,
		progress: tokio::sync::watch::Receiver<discord_api::upload::Status>,
		cancel: tokio::sync::watch::Sender<bool>,
	) -> Option<tokio::sync::watch::Sender<bool>> {
		if self.uploading.is_some() {
			let _ = cancel.send_replace(true);
			return None;
		}
		self.uploading = Some((nonce, progress, cancel.clone()));
		Some(cancel)
	}

	/// Name the uploading nonce (upstream `sends` parity).
	pub fn sends(&mut self, nonce: &str) {
		if let Some((active, _, _)) = &mut self.uploading {
			if active.is_empty() {
				*active = nonce.to_owned();
			}
		}
	}

	/// Cancel the in-flight upload, keeping the pending row (Discord
	/// reports the cancellation; files are not resent).
	pub fn cancel_transfer(&mut self) {
		if let Some((_, _, cancel)) = &self.uploading {
			let _ = cancel.send_replace(true);
		}
	}

	/// Progress line for the pending row strip, mirroring upstream
	/// `pending.rs` upload strip copy.
	pub fn progress_line(&self, nonce: &str) -> Option<String> {
		let (active, progress, _) = self.uploading.as_ref()?;
		if active != nonce {
			return None;
		}
		Some(match &*progress.borrow() {
			discord_api::upload::Status::Preparing => "Preparing upload…".to_owned(),
			discord_api::upload::Status::Uploading { sent, total } => {
				format!("Uploading {} of {}", human_size(*sent), human_size(*total))
			}
			discord_api::upload::Status::Verifying => "Waiting for verification…".to_owned(),
			discord_api::upload::Status::Sending => "Sending…".to_owned(),
			discord_api::upload::Status::Finished => "Sent".to_owned(),
			discord_api::upload::Status::Cancelled => "Cancelled".to_owned(),
			discord_api::upload::Status::Failed(error) => (*error).to_owned(),
		})
	}

	/// Clear upload tracking once the pending row resolved (confirmed,
	/// rejected, ambiguous, discarded).
	pub fn finish_upload(&mut self, nonce: &str) {
		if self
			.uploading
			.as_ref()
			.is_some_and(|(active, _, _)| active == nonce)
		{
			self.uploading = None;
		}
	}

	/// Whether an upload is in flight for `nonce`.
	pub fn uploading_nonce(&self, nonce: &str) -> bool {
		self.uploading
			.as_ref()
			.is_some_and(|(active, _, _)| active == nonce)
	}
}

/// `Source::inspect` is async; the admission worker bridges it with a
/// minimal block-on here instead of pulling a runtime into the UI
/// thread. Kept tiny on purpose: one file at a time, bounded count.
trait InspectBlock {
	fn inspect_blocking(path: PathBuf) -> Result<Source, &'static str>;
}

impl InspectBlock for Source {
	fn inspect_blocking(path: PathBuf) -> Result<Source, &'static str> {
		// `Source::inspect` only stats the path (no network, no loop
		// io beyond metadata), so a current-thread runtime per file is
		// safe and bounded (<=10 files per admission).
		let runtime = tokio::runtime::Builder::new_current_thread()
			.enable_all()
			.build()
			.map_err(|_| "Could not inspect the selected file")?;
		runtime.block_on(Source::inspect(path))
	}
}
