//! Headless host: executes `client_core::Command`s against Discord and
//! feeds `Envelope`s back to the UI thread (egui `connection.rs` parity,
//! minus the egui wakeup). Gateway, write-order, per-kind read routing,
//! presence sync and the attachment upload lane mirror upstream
//! `apps/desktop/src/connection.rs`; voice media and
//! game/spotify/activity loops are follow-ups.
//!
//! A 2-worker tokio runtime runs on a background thread. Commands arrive
//! over mpsc (16 slots, like upstream); events leave over a byte-budgeted
//! reliable queue. The Rune `poll` callback drains events (no wake
//! primitive is assumed).

use client_core::{
	COMMAND_SLOTS, Command, EVENT_SLOTS, Envelope, Event, MAX_EVENT_BYTES,
	auth::{ExpirySlot, Failure, SessionSecret},
};
use discord_api::DiscordApi;
use std::{
	sync::{
		Arc, Mutex,
		atomic::{AtomicBool, AtomicU64, Ordering},
	},
	time::{Duration, Instant},
};
use tokio::{
	runtime::Handle,
	sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch},
	task::JoinHandle,
};

const RELIABLE_ITEMS: usize = 4000 + EVENT_SLOTS;
const RELIABLE_BYTES: usize = EVENT_SLOTS * MAX_EVENT_BYTES;
const PREFETCHES: usize = 4;

struct AbortTask(JoinHandle<()>);
impl Drop for AbortTask {
	fn drop(&mut self) {
		self.0.abort();
	}
}

struct ReliableSender {
	send: mpsc::Sender<(Envelope, OwnedSemaphorePermit)>,
	bytes: Arc<Semaphore>,
	startup: Arc<Semaphore>,
}

pub struct ReliableEvents {
	receive: mpsc::Receiver<(Envelope, OwnedSemaphorePermit)>,
}

impl ReliableEvents {
	pub fn try_recv(&mut self) -> Result<Envelope, mpsc::error::TryRecvError> {
		let (envelope, _permit) = self.receive.try_recv()?;
		Ok(envelope)
	}
}

fn reliable_events() -> (ReliableSender, ReliableEvents) {
	let (send, receive) = mpsc::channel(RELIABLE_ITEMS);
	(
		ReliableSender {
			send,
			bytes: Arc::new(Semaphore::new(RELIABLE_BYTES)),
			startup: Arc::new(Semaphore::new(1)),
		},
		ReliableEvents { receive },
	)
}

fn emit_event(
	reliable: &ReliableSender,
	typing: &mpsc::Sender<Envelope>,
	envelope: Envelope,
) -> Result<(), Failure> {
	if matches!(envelope.event, Event::Typing(_)) {
		// Ephemeral signals may be dropped under pressure (upstream parity).
		let _ = typing.try_send(envelope);
		return Ok(());
	}
	let bytes = envelope.event.bytes();
	let startup = matches!(&envelope.event, Event::Startup(_) | Event::Ready { .. });
	let overhead = size_of::<(Envelope, OwnedSemaphorePermit)>() - size_of::<Event>();
	if startup && bytes.saturating_add(overhead) > model::account::MAX_BYTES {
		return Err(Failure::CapacityAt(
			"Account startup snapshot exceeds 128 MiB; connection stopped",
		));
	}
	if !startup && bytes > MAX_EVENT_BYTES {
		return Err(Failure::CapacityAt(
			"Account synchronization event exceeds 4 MiB; connection stopped",
		));
	}
	let bytes = bytes + overhead;
	let permit = if startup {
		reliable.startup.clone().try_acquire_owned().map_err(|_| {
			Failure::CapacityAt("Account startup snapshot is already queued; connection stopped")
		})?
	} else {
		reliable
			.bytes
			.clone()
			.try_acquire_many_owned(bytes as u32)
			.map_err(|_| {
				Failure::CapacityAt(
					"Account synchronization queue exceeds 32 MiB; connection stopped",
				)
			})?
	};
	reliable
		.send
		.try_send((envelope, permit))
		.map_err(|error| match error {
			mpsc::error::TrySendError::Full(_) => Failure::CapacityAt(
				"Account synchronization event queue is full; connection stopped",
			),
			mpsc::error::TrySendError::Closed(_) => Failure::Network,
		})?;
	Ok(())
}

/// At most eight typing wakeups per two seconds (upstream `TypingGate`),
/// limited to the selected channel (DM-direct gating needs the nav map,
/// a follow-up).
#[derive(Default)]
struct TypingGate {
	users: [Option<(model::Id, model::Id, Instant)>; 8],
}

impl TypingGate {
	fn accept(&mut self, signal: client_core::typing::Signal, active: u64, now: Instant) -> bool {
		if signal.channel.0 == 0 || signal.channel.0 != active || signal.user.0 == 0 {
			return false;
		}
		for slot in &mut self.users {
			if slot.is_some_and(|(_, _, time)| {
				now.saturating_duration_since(time) >= Duration::from_secs(2)
			}) {
				*slot = None;
			}
		}
		if self
			.users
			.iter()
			.flatten()
			.any(|(channel, user, _)| *channel == signal.channel && *user == signal.user)
		{
			return false;
		}
		let Some(slot) = self.users.iter_mut().find(|slot| slot.is_none()) else {
			return false;
		};
		*slot = Some((signal.channel, signal.user, now));
		true
	}
}

/// Typing and message writes share one fence (upstream `WriteOrder`).
#[derive(Default)]
struct WriteOrder {
	typing_revision: AtomicU64,
	in_flight: tokio::sync::Mutex<()>,
}

impl WriteOrder {
	fn invalidate_typing(&self) -> u64 {
		self.typing_revision
			.fetch_add(1, Ordering::Relaxed)
			.wrapping_add(1)
	}
	async fn begin(
		&self,
		typing: Option<(u64, Instant)>,
	) -> Option<tokio::sync::MutexGuard<'_, ()>> {
		let guard = self.in_flight.lock().await;
		if typing.is_some_and(|(revision, queued)| {
			revision != self.typing_revision.load(Ordering::Relaxed)
				|| queued.elapsed() >= Duration::from_secs(2)
		}) {
			return None;
		}
		Some(guard)
	}
}

fn reject_prefetch_at_capacity(tasks: &mut Vec<AbortTask>, command: &Command) -> Option<Event> {
	tasks.retain(|task| !task.0.is_finished());
	if tasks.len() < PREFETCHES {
		return None;
	}
	Some(match command {
		Command::History {
			channel, request, ..
		} => Event::HistoryFailed {
			channel: *channel,
			request: *request,
			failure: Failure::Capacity,
		},
		Command::Profile {
			user,
			guild,
			request,
			..
		} => Event::Profile {
			user: *user,
			guild: *guild,
			request: *request,
			result: Err(Failure::Capacity),
		},
		_ => Event::Failure(Failure::Capacity),
	})
}

fn scope_history_failure(event: Event, channel: model::Id, request: u64) -> Event {
	let failure = match event {
		Event::Failure(failure) if !failure.ends_session() => failure,
		Event::Unavailable(_) => Failure::Forbidden,
		event => return event,
	};
	Event::HistoryFailed {
		channel,
		request,
		failure,
	}
}

fn publish_terminal(terminal: &watch::Sender<Option<Failure>>, failure: Failure) {
	terminal.send_if_modified(|current| {
		if current.is_some() {
			false
		} else {
			*current = Some(failure);
			true
		}
	});
}

type GatewayReportSlot = Arc<Mutex<Option<discord_gateway::Report>>>;

fn record_gateway_report(slot: &GatewayReportSlot, report: discord_gateway::Report) {
	// Latest report only (cause/action); the desktop diagnostics log is a
	// follow-up. No identifiers are kept here.
	if let Ok(mut guard) = slot.lock() {
		*guard = Some(report);
	}
}

/// Runs one read command to completion and emits its event; a session-ending
/// failure stops the api and publishes the terminal slot (upstream pattern).
fn spawn_read(
	runtime: &Handle,
	api: Arc<DiscordApi>,
	emit: Arc<dyn Fn(Event) -> Result<(), Failure> + Send + Sync>,
	finished: watch::Sender<Option<Failure>>,
	command: Command,
	session_failure: fn(&Event) -> Option<Failure>,
) -> AbortTask {
	let task = runtime.spawn(async move {
		let event = api.execute(command).await;
		let failure = session_failure(&event);
		let error = emit(event).err().or(failure);
		if let Some(error) = error {
			api.stop_with(error);
			publish_terminal(&finished, api.stop_reason().unwrap_or(error));
		}
	});
	AbortTask(task)
}

/// One staged attachment batch for the upload lane (upstream
/// `uploads::UploadRequest` parity, J55): the validated `Send` command,
/// its inspected sources, and the progress/cancel watches the UI
/// renders. Paths live only inside `Source`; nothing here is logged.
pub struct UploadRequest {
	pub command: Command,
	pub source: Vec<discord_api::upload::Source>,
	pub progress: tokio::sync::watch::Sender<discord_api::upload::Status>,
	pub cancel: tokio::sync::watch::Sender<bool>,
}

pub struct Host {
	pub commands: mpsc::Sender<Command>,
	/// Attachment upload lane (J55): capacity 1, one upload at a time
	/// (upstream `connection.rs` parity). The UI's `try_send` failure
	/// hands the request back for `return_unsent`.
	pub uploads: mpsc::Sender<UploadRequest>,
	/// Presence edits from the UI (upstream `own_presence` watch sender
	/// next to `presence_edits`): local snapshot first, then the edit
	/// for the account-settings write.
	pub own_presence: watch::Sender<model::OwnPresence>,
	pub presence_edits: watch::Sender<Option<model::OwnPresence>>,
	/// Last status known to match the account (upstream
	/// `account_presence`); the UI adopts remote changes from here.
	pub account_presence: watch::Receiver<Option<model::OwnPresence>>,
	/// Save-error line for the presence UI (upstream `presence_error`).
	pub presence_error: watch::Receiver<Option<&'static str>>,
	pub events: ReliableEvents,
	pub typing: mpsc::Receiver<Envelope>,
	pub terminal: watch::Receiver<Option<Failure>>,
	pub expiry: ExpirySlot,
	pub ready: Arc<AtomicBool>,
	pub gateway_report: GatewayReportSlot,
	task: JoinHandle<()>,
	typing_channel: Arc<AtomicU64>,
}

impl Drop for Host {
	fn drop(&mut self) {
		self.task.abort();
	}
}

impl Host {
	pub fn start(
		runtime: &Handle,
		secret: Arc<SessionSecret>,
		generation: u64,
		expected_user: Option<model::Id>,
	) -> Self {
		let runtime = runtime.clone();
		let (commands, mut receive) = mpsc::channel(COMMAND_SLOTS);
		let (uploads, mut upload_receive) = mpsc::channel::<UploadRequest>(1);
		let (presence_edits, presence_edit_events) = watch::channel(None);
		let (account_presence_send, account_presence) = watch::channel(None::<model::OwnPresence>);
		let (presence_note_send, presence_error) = watch::channel(None::<&'static str>);
		let (send, events) = reliable_events();
		let (typing_send, typing) = mpsc::channel(8);
		let (finished, terminal) = watch::channel(None);
		let expiry = ExpirySlot::default();
		let ready = Arc::new(AtomicBool::new(false));
		let gateway_ready = ready.clone();
		let gateway_report: GatewayReportSlot = Arc::new(Mutex::new(None));
		let report_slot = gateway_report.clone();
		let typing_channel = Arc::new(AtomicU64::new(0));
		let active_typing = typing_channel.clone();
		let typing_gate = Arc::new(Mutex::new(TypingGate::default()));
		let presence_changed = Arc::new(tokio::sync::Notify::new());
		let (presence_send, presence_receive) = watch::channel(model::OwnPresence::default());
		let presence_changed_emit = presence_changed.clone();

		let send = Arc::new(send);
		let typing_send = Arc::new(typing_send);
		let emit: Arc<dyn Fn(Event) -> Result<(), Failure> + Send + Sync> = {
			let gate = typing_gate.clone();
			Arc::new(move |event: Event| -> Result<(), Failure> {
				if matches!(&event, Event::AccountSettings { status: true, .. }) {
					presence_changed_emit.notify_one();
				}
				if let Event::Typing(signal) = &event {
					let active = active_typing.load(Ordering::Relaxed);
					if !gate
						.lock()
						.is_ok_and(|mut g| g.accept(*signal, active, Instant::now()))
					{
						return Ok(());
					}
				}
				emit_event(&send, &typing_send, Envelope { generation, event })
			})
		};
		let expiry_for_task = expiry.clone();
		let presence_send_task = presence_send.clone();
		let task = runtime.clone().spawn(async move {
			let result = async {
				discord_api::ensure_build_number().await;
				let api = Arc::new(
					DiscordApi::new(secret.clone())?.reporting_expiry(expiry_for_task),
				);
				api.ensure_installation().await;
				let (identity_send, identity) = watch::channel(None::<model::User>);

				// Presence before identify: adopt the account status read, else
				// identify invisible (upstream resolve_account_presence cached
				// branch with an empty cache). `presence_send` here is the
				// session-local gateway sender sharing the outer channel.
				let presence_send = presence_send_task;
				let presence_receive = presence_receive;
				let _ = &presence_receive;
				let chosen = tokio::time::timeout(Duration::from_secs(8), api.account_status_before_ready())
					.await
					.ok()
					.and_then(Result::ok)
					.map(|(presence, _idle)| presence);
				match &chosen {
					Some(chosen) => {
						let _ = presence_send.send_if_modified(|slot| {
							slot.clone_from(chosen);
							true
						});
						let _ =
							account_presence_send.send_replace(Some(chosen.clone()));
					}
					None => {
						let _ = presence_send.send_if_modified(|slot| {
							slot.status = model::PresenceStatus::Invisible;
							true
						});
					}
				}
				if let Some(failure) = api.stop_reason() {
					return Err(failure);
				}

				// Presence sync (J49): local edits write through to the
				// account settings one at a time; a remote change (the
				// gateway emit notifies `remote_changed`) is re-read and
				// adopted unless a local edit is unsaved. Mirrors
				// upstream `run_presence_sync` minus the egui repaint.
				// The task handle lives in `_presence_sync` for the whole
				// session scope, aborting with it like upstream's
				// `_presence_edits` binding.
				let _presence_sync = {
					let sync = PresenceSync {
						identity: identity.clone(),
						api: api.clone(),
						edits: presence_edit_events,
						remote_changed: presence_changed.clone(),
						presence: presence_send.clone(),
						account: Arc::new(account_presence_send),
						note: presence_note_send,
						finished: finished.clone(),
					};
					AbortTask(tokio::spawn(run_presence_sync(sync)))
				};

				let (member_send, member_receive) = watch::channel(None);
				let (voice_send, voice_receive) = mpsc::channel::<client_core::voice::Command>(8);
				let (activity_send, activity_receive) = watch::channel(Vec::new());
				let (member_query_send, member_query_receive) = watch::channel([None, None]);
				let (spotify_tx, spotify_rx) = watch::channel(None);
				let (afk_tx, afk_rx) = watch::channel(false);
				let (api_gw, emit_gw, finished_gw, ready_gw) =
					(api.clone(), emit.clone(), finished.clone(), gateway_ready.clone());
				let _ = (activity_send.clone(), spotify_tx.clone(), afk_tx.clone(), voice_send.clone(), presence_send.clone());
				let identity_gw = identity_send.clone();
				let mut gateway_task = AbortTask(tokio::spawn(async move {
					let error = discord_gateway::run_with_activity_recovery(
						secret,
						discord_gateway::GATEWAY_URL.to_owned(),
						member_receive,
						voice_receive,
						Arc::new(tokio::sync::Notify::new()),
						(
							activity_receive,
							presence_receive,
							member_query_receive,
							spotify_rx,
							afk_rx,
						),
						|_observation| Ok(()),
						|report| record_gateway_report(&report_slot, report),
						|event| {
							if let Event::Interaction(client_core::interactions::Event::Session(session)) = event {
								return api_gw.interaction_session(Some(session));
							}
							if matches!(&event, Event::Disconnected | Event::Resync) {
								api_gw.interaction_session(None)?;
							}
							if let Some((ready_user, _, _channels)) = event.ready_navigation() {
								let known = identity_gw.borrow().as_ref().map(|user| user.id).or(expected_user);
								if known.is_some_and(|id| id != ready_user.id) {
									return Err(Failure::InvalidCredential);
								}
								identity_gw.send_if_modified(|slot| {
									if slot.is_none() {
										*slot = Some(ready_user.clone());
										true
									} else {
										false
									}
								});
								ready_gw.store(true, Ordering::Relaxed);
							}
							emit_gw(event)
						},
					)
					.await
					.err()
					.unwrap_or(Failure::Network)
					.protocol_at("Gateway connection: unsupported handshake or event");
					if error == Failure::Expired {
						api_gw.note_expiry("Gateway close 4004", None);
					}
					api_gw.stop_with(error);
					publish_terminal(&finished_gw, api_gw.stop_reason().unwrap_or(error));
				}));

				// Ordered write queue behind the typing fence.
				let (write_send, mut write_receive) =
					mpsc::channel::<(Command, Option<(u64, Instant)>)>(COMMAND_SLOTS);
				let write_order = Arc::new(WriteOrder::default());
				let writer_order = write_order.clone();
				let (api_w, emit_w, finished_w) = (api.clone(), emit.clone(), finished.clone());
				let mut writes = AbortTask(tokio::spawn(async move {
					while let Some((command, typing)) = write_receive.recv().await {
						let Some(_order) = writer_order.begin(typing).await else {
							continue;
						};
						let event = api_w
							.execute_write(command, |nonce| {
								let _ = emit_w(Event::SendThrottled { nonce: nonce.to_owned() });
							})
							.await;
						let failure = match &event {
							Event::TypingSent(Err(f)) if f.ends_session() && *f != Failure::Capacity => Some(*f),
							Event::Interaction(client_core::interactions::Event::Submitted { result: Err(f), .. }) => Some(*f),
							Event::MessagingPermissions { result: Err(f), .. } => Some(*f),
							Event::ChannelAction(client_core::channel_actions::Event::Finished { result: Err(f), .. }) => Some(*f),
							Event::ServerAdmin(client_core::server_admin::Event { result: Err(f), .. }) => Some(*f),
							Event::ServerSettings(client_core::server_settings::Event { result: Err(f), .. }) => Some(*f),
							Event::Onboarding(
								client_core::onboarding::Event::Loaded { result: Err(f), .. }
								| client_core::onboarding::Event::Submitted { result: Err(f), .. },
							) => Some(*f),
							Event::Failure(f) => Some(*f),
							Event::ProfileEdited { result: Err(f), .. }
							| Event::ServerProfileEdited { result: Err(f), .. }
								if *f != Failure::Capacity =>
							{
								Some(*f)
							}
							Event::Edited { result: Err(f), .. } | Event::Pinned { result: Err(f), .. } => Some(*f),
							Event::GuildFolders(Err(f)) => Some(*f),
							Event::JoinInvite { result: Err(f), .. } | Event::GuildCreated { result: Err(f), .. } => Some(*f),
							Event::SendResult { result: Err(f), .. } => Some(*f),
							Event::UserAction(client_core::user_actions::Event::Written { result: Err(f), .. }) => Some(*f),
							Event::UserAction(client_core::user_actions::Event::DmOpened { result: Err(f), .. }) => Some(*f),
							Event::ServerAction(client_core::server_actions::Event::Written { result: Err(f), .. }) => Some(*f),
							Event::ServerAction(client_core::server_actions::Event::InviteSent { result: Err(f), .. }) => Some(*f),
							Event::GroupAction(client_core::group_actions::Event::Written { result: Err(f), .. }) => Some(*f),
							Event::Reactions(client_core::reactions::Event::Written { result: Err(f), .. }) => Some(*f),
							Event::ReadState(client_core::read_state::Event::Result { result: Err(f), .. }) => Some(*f),
							_ => None,
						};
						let error = emit_w(event).err().or(failure.filter(|f| f.ends_session()));
						if let Some(error) = error {
							api_w.stop_with(error);
							publish_terminal(&finished_w, api_w.stop_reason().unwrap_or(error));
							break;
						}
					}
				}));

				// Attachment upload lane (J55, upstream `upload_receive`
				// parity): one upload at a time behind the write fence.
				// A challenged send shows the verification panel and
				// waits here holding its staged files; `show` releases
				// the fence so other writes proceed meanwhile, and
				// `resume` re-acquires it before the replay.
				let upload_lane_order = write_order.clone();
				let upload_lane = {
					let api_u = api.clone();
					let emit_u = emit.clone();
					let finished_u = finished.clone();
					let order_u = write_order.clone();
					async move {
						let mut upload: Option<AbortTask> = None;
						while let Some(request) = upload_receive.recv().await {
							if upload.as_ref().is_some_and(|job| !job.0.is_finished()) {
								match request.command {
									Command::Send { nonce, .. } => {
										let _ = emit_u(Event::SendResult {
											nonce,
											result: Err(Failure::ProtocolAt(
												"Upload unavailable; reselect the file to retry",
											)),
										});
									}
									Command::Interaction(ref interaction) => {
										let _ = emit_u(Event::Interaction(
											client_core::interactions::Event::Submitted {
												nonce: interaction.nonce.clone(),
												result: Err(Failure::ProtocolAt(
													"Upload unavailable; reselect the file to retry",
												)),
											},
										));
									}
									Command::CreatePost { parent, request: req, .. } => {
										let _ = emit_u(Event::PostCreated {
											parent,
											request: req,
											result: Err(Failure::ProtocolAt(
												"Upload unavailable; reselect the file to retry",
											)),
										});
									}
									_ => {}
								}
								request.progress.send_replace(
									discord_api::upload::Status::Failed(
										"Upload unavailable; reselect the file to retry",
									),
								);
								continue;
							}
							upload_lane_order.invalidate_typing();
							let order_task = order_u.clone();
							let api_t = api_u.clone();
							let emit_t = emit_u.clone();
							let finished_t = finished_u.clone();
							upload = Some(AbortTask(tokio::spawn(async move {
								// Acquire the fence and define both closures
								// inside this `'static` task (upstream
								// `connection.rs` shape): the guard and the
								// closures it releases/reacquires all live
								// in this future for the whole upload.
								let order = Arc::new(Mutex::new(order_task.begin(None).await));
								let emit_ch = emit_t.clone();
								let order_c = order.clone();
								let resume_order = order_task.clone();
								let order_r = order.clone();
								let show = move |event: Event| -> bool {
									let shown = emit_ch(event).is_ok();
									if shown && let Ok(mut guard) = order_c.lock() {
										guard.take();
									}
									shown
								};
								// `Fn`, not `FnOnce` (DiscordApi requires
								// it): clone the Arcs into each call's
								// future instead of moving them out of the
								// closure environment.
								let resume = move || -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
									let resume_order = resume_order.clone();
									let order = order_r.clone();
									Box::pin(async move {
										let turn = resume_order.begin(None).await;
										if let Ok(mut guard) = order.lock() {
											*guard = turn;
										}
									})
								};
								let challenged = discord_api::upload::Challenged {
									show: &show,
									resume: &resume,
								};
								let event = api_t
									.upload_messages(
										request.command,
										request.source,
										request.progress,
										request.cancel.subscribe(),
										Some(challenged),
									)
									.await;
								let failure = match &event {
									Event::Interaction(client_core::interactions::Event::Submitted {
										result: Err(f),
										..
									})
									| Event::SendResult { result: Err(f), .. }
										if f.ends_session() =>
									{
										Some(*f)
									}
									_ => None,
								};
								let error = emit_t(event).err().or(failure);
								if let Some(error) = error {
									api_t.stop_with(error);
									publish_terminal(
										&finished_t,
										api_t.stop_reason().unwrap_or(error),
									);
								}
							})));
						}
					}
				};
				let mut upload_lane = AbortTask(tokio::spawn(upload_lane));

				let mut history: Option<AbortTask> = None;
				let mut prefetches: Vec<AbortTask> = Vec::new();
				let mut profile: Option<AbortTask> = None;
				let mut guild_tag: Option<AbortTask> = None;
				let mut profile_note: Option<AbortTask> = None;
				let mut stream_preview: Option<AbortTask> = None;
				let mut invite: Option<AbortTask> = None;
				let mut search: Option<AbortTask> = None;
				let mut gifs: Option<AbortTask> = None;
				let mut gif_favorites: Option<AbortTask> = None;
				let mut emoji_frecency: Option<AbortTask> = None;
				let mut application_commands: Option<AbortTask> = None;
				let mut sticker_packs: Option<AbortTask> = None;
				let mut sticker_detail: Option<AbortTask> = None;
				let mut reaction_read: Option<AbortTask> = None;
				let mut thread_preview: Option<AbortTask> = None;

				loop {
					tokio::select! {
						failure = api.terminal_failure() => { return Err(failure); }
						_ = &mut gateway_task.0 => { break; }
						_ = &mut writes.0 => { break; }
						_ = &mut upload_lane.0 => { break; }
						command = receive.recv() => {
							let Some(command) = command else { break; };
							// A solved attachment challenge belongs to the
							// upload lane holding the staged files; the text
							// writer would post the caption without them
							// (upstream connection.rs parity, J50/J55).
							// `resume_upload` answers with its expired
							// failure event when nobody waits, never a
							// text-only post.
							if let Command::VerifiedUpload { channel, nonce, captcha } = command {
								if let Some(event) = api.resume_upload(channel, nonce, captcha) {
									emit(event)?;
								}
								continue;
							}
							if matches!(command, Command::CancelSearch) { drop(search.take()); continue; }
							if matches!(command, Command::CancelGifs) { drop(gifs.take()); continue; }
							if matches!(command, Command::CancelProfile) { drop(profile.take()); drop(profile_note.take()); continue; }
							if matches!(command, Command::Typing { .. }) {
								let revision = write_order.invalidate_typing();
								let _ = write_send.try_send((command, Some((revision, Instant::now()))));
								continue;
							}
							if matches!(command, Command::GifFavorites { .. }) {
								gif_favorites = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::GifFavorites { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::EmojiFrecency { .. }) {
								emoji_frecency = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::EmojiFrecency { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::ApplicationCommands { .. }) {
								application_commands = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::ApplicationCommands { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::StickerPacks | Command::Sticker(_)) {
								let packs = matches!(command, Command::StickerPacks);
								let task = spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::StickerPacks(Err(f)) | Event::Sticker { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None });
								if packs { sticker_packs = Some(task); } else { sticker_detail = Some(task); }
								continue;
							}
							if matches!(command, Command::Gifs { .. }) {
								gifs = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::Gifs { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::Search { .. } | Command::Pins { .. } | Command::Archives { .. }) {
								search = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::Search { result: Err(f), .. } | Event::Archives { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::Reactions(client_core::reactions::Command::Read { .. })) {
								reaction_read = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::Reactions(client_core::reactions::Event::Read { result: Err(f), .. }) if f.ends_session() => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::ThreadPreview { .. }) {
								thread_preview = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::ThreadPreview { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::Invite { .. }) {
								invite = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::Invite { result: Err(f), .. } if f.ends_session() => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::StreamPreview { .. }) {
								stream_preview = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::StreamPreview { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(&command, Command::UserAction { action: client_core::user_actions::Action::LoadNote(_), .. }) {
								profile_note = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::UserAction(client_core::user_actions::Event::NoteLoaded { result: Err(f), .. }) if f.ends_session() => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::Profile { .. }) {
								profile = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::Profile { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if matches!(command, Command::GuildTagProfile { .. }) {
								guild_tag = Some(spawn_read(&runtime, api.clone(), emit.clone(), finished.clone(), command,
									|event: &Event| match event { Event::GuildTagProfile { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity => Some(*f), _ => None }));
								continue;
							}
							if let Command::MemberSearch(request) = command {
								if request.valid() {
									member_query_send.send_modify(|queries| {
										let slot = request.slot;
										queries[slot] = Some(request);
									});
								}
								continue;
							}
							if let Command::Members { guild, channel, request, list_id, thread, ranges } = command {
								let subscription = match (guild, channel, list_id) {
									(Some(guild), Some(channel), list_id) if thread || list_id.is_some() => {
										Some(discord_gateway::MemberSubscription { guild, channel, request, thread, list_id: list_id.unwrap_or_default(), ranges })
									}
									_ => None,
								};
								member_send.send(subscription).map_err(|_| Failure::Network)?;
								continue;
							}
							if let Command::Prefetch(preload) = command {
								if let Some(event) = reject_prefetch_at_capacity(&mut prefetches, &preload) {
									emit(event)?;
									continue;
								}
								let history_info = match &*preload {
									Command::History { channel, request, .. } => Some((*channel, *request)),
									_ => None,
								};
								let api_r = api.clone();
								let emit_r = emit.clone();
								let finished_r = finished.clone();
								prefetches.push(AbortTask(runtime.spawn(async move {
									let event = api_r.execute(*preload).await;
									let event = match history_info {
										Some((channel, request)) => scope_history_failure(event, channel, request),
										None => event,
									};
									let failure = match &event {
										Event::Failure(f) | Event::Profile { result: Err(f), .. }
											if f.ends_session() && *f != Failure::Capacity => Some(*f),
										_ => None,
									};
									if let Some(error) = emit_r(event).err().or(failure) {
										api_r.stop_with(error);
										publish_terminal(&finished_r, api_r.stop_reason().unwrap_or(error));
									}
								})));
								continue;
							}
							if let Command::History { channel, request, .. } = &command {
								drop(search.take());
								drop(reaction_read.take());
								let (channel, request) = (*channel, *request);
								drop(history.take());
								let api_r = api.clone();
								let emit_r = emit.clone();
								let finished_r = finished.clone();
								history = Some(AbortTask(runtime.spawn(async move {
									let event = scope_history_failure(api_r.execute(command).await, channel, request);
									if let Event::Failure(f) = &event
										&& f.ends_session()
									{
										api_r.stop_with(*f);
										publish_terminal(&finished_r, api_r.stop_reason().unwrap_or(*f));
									}
									if let Err(f) = emit_r(event) {
										api_r.stop_with(f);
										publish_terminal(&finished_r, api_r.stop_reason().unwrap_or(f));
									}
								})));
							} else if matches!(command, Command::Voice(_)) {
								// No voice media transport in this slice: answer with
								// the upstream disconnected failure so the UI never
								// hangs waiting. Stage still rides the write queue.
								let Command::Voice(control) = command else { unreachable!() };
								use client_core::voice::{Command as V, Event as VE};
								let (channel, request) = match control {
									V::AbandonSession { channel, request }
									| V::ConfirmSession { channel, request, .. }
									| V::Join { channel, request, .. }
									| V::Ring { channel, request }
									| V::Leave { channel, request }
									| V::SetMute { channel, request, .. }
									| V::SetCamera { channel, request, .. }
									| V::RingRecipient { channel, request, .. }
									| V::StartStream { channel, request, .. }
									| V::StopStream { channel, request, .. }
									| V::WatchStream { channel, request, .. }
									| V::StopWatching { channel, request, .. } => (channel, request),
									V::Decline { channel } | V::Sync { channel } => (channel, 0),
								};
								emit(Event::Voice(VE::Failed {
									channel,
									request,
									message: "Voice is unavailable in the Rune shell preview",
								}))?;
							} else {
								if matches!(command, Command::Send { .. }) {
									write_order.invalidate_typing();
								}
								match write_send.try_send((command, None)) {
									Ok(()) => {}
									Err(tokio::sync::mpsc::error::TrySendError::Full((command, _))) => {
										let event = match command {
											Command::Send { nonce, .. }
											| Command::VerifiedSend { nonce, .. }
											| Command::Forward { nonce, .. } => Event::SendResult {
												nonce,
												result: Err(client_core::SENDING_TOO_FAST),
											},
											command => Event::Rejected(Box::new(command)),
										};
										emit(event)?;
									}
									Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
										return Err(Failure::Capacity);
									}
								}
							}
						}
					}
				}
				Ok::<(), Failure>(())
			}
			.await;
			if let Err(f) = result {
				publish_terminal(&finished, f);
			}
		});

		Self {
			commands,
			uploads,
			own_presence: presence_send,
			presence_edits,
			account_presence,
			presence_error,
			events,
			typing,
			terminal,
			expiry,
			ready,
			gateway_report,
			task,
			typing_channel,
		}
	}

	pub fn set_typing_channel(&self, channel: Option<model::Id>) {
		self.typing_channel
			.store(channel.map_or(0, |id| id.0), Ordering::Relaxed);
	}
}

struct PresenceSync {
	identity: watch::Receiver<Option<model::User>>,
	api: Arc<DiscordApi>,
	edits: watch::Receiver<Option<model::OwnPresence>>,
	remote_changed: Arc<tokio::sync::Notify>,
	presence: watch::Sender<model::OwnPresence>,
	account: Arc<watch::Sender<Option<model::OwnPresence>>>,
	note: watch::Sender<Option<&'static str>>,
	finished: watch::Sender<Option<Failure>>,
}

async fn identified(mut identity: watch::Receiver<Option<model::User>>) -> Option<model::User> {
	identity.wait_for(|slot| slot.is_some()).await.ok()?.clone()
}

/// Saves local status edits and adopts status changed on other devices,
/// one request at a time so a remote echo never races a newer local
/// edit. Failed writes wait for a new edit (upstream `run_presence_sync`
/// minus the egui repaint).
async fn run_presence_sync(sync: PresenceSync) {
	let PresenceSync {
		identity,
		api,
		mut edits,
		remote_changed,
		presence,
		account,
		note,
		finished,
	} = sync;
	// READY validates expected_user before publishing this identity.
	if identified(identity).await.is_none() {
		return;
	}
	let mut pending: Option<model::OwnPresence> = None;
	let mut unsaved = false;
	let stop = |failure: Failure| {
		api.stop_with(failure);
		publish_terminal(&finished, api.stop_reason().unwrap_or(failure));
	};
	loop {
		let mut refresh = false;
		tokio::select! {
			changed = edits.changed() => {
				if changed.is_err() {
					return;
				}
				if let Some(next) = edits.borrow_and_update().clone().filter(model::OwnPresence::valid) {
					pending = Some(next);
				}
			}
			() = remote_changed.notified() => refresh = pending.is_none() && !unsaved,
		}
		if let Some(next) = pending.clone() {
			match api.set_account_presence(&next).await {
				Ok(()) => {
					unsaved = false;
					pending = None;
					let _ = note.send_replace(None);
				}
				Err(failure) if failure.ends_session() => return stop(failure),
				Err(_) => {
					unsaved = true;
					pending = None;
					let _ = note.send_replace(Some(
						"Could not save status to Discord. It stays on this device; change it again to retry.",
					));
				}
			}
			continue;
		}
		if !refresh {
			continue;
		}
		let remote =
			match tokio::time::timeout(Duration::from_secs(8), api.account_presence()).await {
				Ok(Ok(remote)) if remote.valid() => remote,
				Ok(Err(failure)) if failure.ends_session() => return stop(failure),
				_ => continue,
			};
		// An edit made while reading is newer than what Discord returned.
		if edits.has_changed().unwrap_or(true) {
			continue;
		}
		let modified = presence.send_if_modified(|slot| {
			let modified = *slot != remote;
			if modified {
				slot.clone_from(&remote);
			}
			modified
		});
		let adopted = account.send_if_modified(|slot| {
			let modified = slot.as_ref() != Some(&remote);
			if modified {
				*slot = Some(remote.clone());
			}
			modified
		});
		let _ = (modified, adopted);
		let _ = note.send_replace(None);
	}
}

/// Build the runtime thread and start a connection for `secret`.
/// `None` when the runtime cannot be built (caller falls back to demo).
pub fn start_host(
	secret: Arc<SessionSecret>,
	generation: u64,
	expected_user: Option<model::Id>,
) -> Option<Host> {
	let runtime = tokio::runtime::Builder::new_multi_thread()
		.worker_threads(2)
		.enable_all()
		.build()
		.ok()?;
	// The runtime lives as long as the Host task does (spawned on its
	// handle); dropping the Builder here is fine because the worker
	// threads are owned by the runtime it created, which we leak
	// intentionally for process lifetime (the shell is one session).
	let handle = runtime.handle().clone();
	std::mem::forget(runtime);
	Some(Host::start(&handle, secret, generation, expected_user))
}

/// Restore a saved login (J47). Production flavor first, then the
/// `development-data` flavor, each through the same store order the egui
/// app writes: plaintext fallback file (if the dir exists and no stale
/// marker fences it), then the OS keyring. Implemented locally
/// (`credentials.rs`) instead of linking `platform`, whose winit/webkit
/// graph cannot build headless; semantics mirror
/// `platform::load_login` exactly. The token never leaves the store and
/// is never logged.
pub fn restore_saved_login() -> Option<(Arc<SessionSecret>, Option<model::Id>, &'static str)> {
	for name in ["discord-session", "discord-session.development"] {
		if let Ok(Some(secret)) = crate::credentials::load_login(name) {
			let hint = secret.account_hint();
			return Some((Arc::new(secret), hint, name));
		}
	}
	None
}
