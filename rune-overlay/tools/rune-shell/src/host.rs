//! Headless host: executes `client_core::Command`s against Discord and
//! feeds `Envelope`s back to the UI thread (egui `connection.rs` parity,
//! minus the egui wakeup). Gateway, write-order and per-kind read routing
//! mirror upstream `apps/desktop/src/connection.rs`; presence editing,
//! uploads, voice media and game/spotify/activity loops are follow-ups.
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

macro_rules! session_failure {
	($pat:pat) => {
		|event: &Event| match event {
			$pat => Some(*f),
			_ => None,
		}
	};
}

pub struct Host {
	pub commands: mpsc::Sender<Command>,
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
		let (commands, mut receive) = mpsc::channel(COMMAND_SLOTS);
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

		let send = Arc::new(send);
		let typing_send = Arc::new(typing_send);
		let emit: Arc<dyn Fn(Event) -> Result<(), Failure> + Send + Sync> = {
			let gate = typing_gate.clone();
			Arc::new(move |event: Event| -> Result<(), Failure> {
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
		let emit = Arc::new(emit);

		let task = runtime.spawn(async move {
			let result = async {
				discord_api::ensure_build_number().await;
				let api = Arc::new(DiscordApi::new(secret.clone())?.reporting_expiry(expiry.clone()));
				api.ensure_installation().await;
				let (identity_send, _identity) = watch::channel(None::<model::User>);

				// Presence before identify: adopt the account status read, else
				// identify invisible (upstream resolve_account_presence cached
				// branch with an empty cache). Edits are a follow-up slice.
				let (presence_send, presence_receive) = watch::channel(model::OwnPresence::default());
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

				let (member_send, member_receive) = watch::channel(None);
				let (voice_send, voice_receive) = mpsc::channel::<client_core::voice::Command>(8);
				let (activity_send, activity_receive) = watch::channel(None);
				let (member_query_send, member_query_receive) = watch::channel([None, None]);
				let (spotify_tx, spotify_rx) = watch::channel(None);
				let (afk_tx, afk_rx) = watch::channel(false);
				let (api_gw, emit_gw, finished_gw, ready_gw) =
					(api.clone(), emit.clone(), finished.clone(), gateway_ready.clone());
				let _ = (activity_send.clone(), spotify_tx.clone(), afk_tx.clone(), voice_send.clone(), presence_send.clone());
				let identity_gw = identity_send.clone();
				let gateway_task = AbortTask(tokio::spawn(async move {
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
				let writes = AbortTask(tokio::spawn(async move {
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
						command = receive.recv() => {
							let Some(command) = command else { break; };
							if matches!(command, Command::CancelSearch) { drop(search.take()); continue; }
							if matches!(command, Command::CancelGifs) { drop(gifs.take()); continue; }
							if matches!(command, Command::CancelProfile) { drop(profile.take()); drop(profile_note.take()); continue; }
							if matches!(command, Command::Typing { .. }) {
								let revision = write_order.invalidate_typing();
								let _ = write_send.try_send((command, Some((revision, Instant::now()))));
								continue;
							}
							if matches!(command, Command::GifFavorites { .. }) {
								gif_favorites = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::GifFavorites { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::EmojiFrecency { .. }) {
								emoji_frecency = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::EmojiFrecency { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::ApplicationCommands { .. }) {
								application_commands = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::ApplicationCommands { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::StickerPacks | Command::Sticker(_)) {
								let packs = matches!(command, Command::StickerPacks);
								let task = spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::StickerPacks(Err(f)) | Event::Sticker { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity));
								if packs { sticker_packs = Some(task); } else { sticker_detail = Some(task); }
								continue;
							}
							if matches!(command, Command::Gifs { .. }) {
								gifs = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::Gifs { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::Search { .. } | Command::Pins { .. } | Command::Archives { .. }) {
								search = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::Search { result: Err(f), .. } | Event::Archives { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::Reactions(client_core::reactions::Command::Read { .. })) {
								reaction_read = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::Reactions(client_core::reactions::Event::Read { result: Err(f), .. }) if f.ends_session())));
								continue;
							}
							if matches!(command, Command::ThreadPreview { .. }) {
								thread_preview = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::ThreadPreview { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::Invite { .. }) {
								invite = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::Invite { result: Err(f), .. } if f.ends_session())));
								continue;
							}
							if matches!(command, Command::StreamPreview { .. }) {
								stream_preview = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::StreamPreview { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(&command, Command::UserAction { action: client_core::user_actions::Action::LoadNote(_), .. }) {
								profile_note = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::UserAction(client_core::user_actions::Event::NoteLoaded { result: Err(f), .. }) if f.ends_session())));
								continue;
							}
							if matches!(command, Command::Profile { .. }) {
								profile = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::Profile { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
								continue;
							}
							if matches!(command, Command::GuildTagProfile { .. }) {
								guild_tag = Some(spawn_read(runtime, api.clone(), emit.clone(), finished.clone(), command,
									session_failure!(Event::GuildTagProfile { result: Err(f), .. } if f.ends_session() && *f != Failure::Capacity)));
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

/// Restore a saved login (J47). Configures the plaintext fallback dir
/// before any read (upstream parity) and reads through the platform
/// store; the token never leaves the OS keyring/plaintext file and is
/// never logged. Platform is built without `development-data` here, so
/// this reads the production entry; the development-flavor entry
/// (`discord-session.development` / `serein-development`) needs a
/// per-name public loader upstream and is a follow-up.
pub fn restore_saved_login() -> Option<(Arc<SessionSecret>, Option<model::Id>)> {
	configure_plaintext();
	match platform::load_session() {
		Ok(Some(secret)) => {
			let hint = secret.account_hint();
			Some((Arc::new(secret), hint))
		}
		_ => None,
	}
}

fn configure_plaintext() {
	// Mirrors upstream: <data_dir>/plaintext-login (production flavor).
	let prod = data_root().map(|r| r.join("plaintext-login"));
	platform::plaintext_login::configure(prod);
}

fn data_root() -> Option<std::path::PathBuf> {
	if let Some(root) = std::env::var_os("SEREIN_DATA_DIR")
		.filter(|v| !v.is_empty())
		.map(std::path::PathBuf::from)
		.filter(|p| p.is_absolute())
	{
		return Some(root);
	}
	let base = std::env::var_os("XDG_DATA_HOME")
		.filter(|v| !v.is_empty())
		.map(std::path::PathBuf::from)
		.or_else(|| {
			std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
		})?;
	Some(base.join("serein"))
}
