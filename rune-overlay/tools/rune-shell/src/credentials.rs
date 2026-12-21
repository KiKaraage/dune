//! Saved-login restore for real mode (J47 follow-up).
//!
//! Mirrors upstream `crates/platform` load order exactly
//! (`load_login`): the plaintext fallback file under
//! `<data_dir>/plaintext-login/` is authoritative when present and not
//! fenced by a `.stale-<name>` marker; otherwise the OS keyring entry
//! `cz.viceverse.serein` / `discord-session[.development]` is read via
//! the Secret Service (zbus), with a bounded retry when no provider is
//! registered yet and KWallet activation on first failure (upstream
//! `credential_store` parity). Implemented here instead of linking
//! `platform` because its winit/webkit graph cannot compile headless.
//!
//! Writes are limited to persisting a Discord-rotated token back to
//! the entry it was restored from (`save_login`, upstream parity):
//! fence the plaintext fallback with the stale marker, delete any
//! plain file, save to the keyring, and fall back to a plaintext file
//! only on a confirmed `NoStore`. `forget_login` (J52) removes a
//! saved login the same careful way (fence first, keyring delete,
//! fence retired only on confirmed deletion). Load errors collapse
//! to `None` at the caller (any failure = demo mode).

use client_core::auth::SessionSecret;
use std::path::{Path, PathBuf};
use std::sync::{
	Mutex,
	atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

const SERVICE: &str = "cz.viceverse.serein";
const MAX_BYTES: u64 = 2048;
const LOAD_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ENTRIES: usize = 10; // Launch, eight remembered accounts and one incoming account.
const MAX_MARKERS: usize = 64; // Bounded tombstones for native stores awaiting deletion.
const MAX_FILES: usize = MAX_ENTRIES + MAX_MARKERS + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialError {
	/// No OS credential store exists (e.g. Linux without a Secret Service).
	NoStore,
	Unavailable,
	Invalid,
	TimedOut,
}

/// Flavor-local data root (`serein` vs `serein-development`), honoring
/// an absolute `SEREIN_DATA_DIR` override (local-store parity).
fn data_root(development: bool) -> Option<PathBuf> {
	if let Some(root) = std::env::var_os("SEREIN_DATA_DIR")
		.filter(|v| !v.is_empty())
		.map(PathBuf::from)
		.filter(|p| p.is_absolute())
	{
		return Some(root);
	}
	let base = std::env::var_os("XDG_DATA_HOME")
		.filter(|v| !v.is_empty())
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
	Some(base.join(if development {
		"serein-development"
	} else {
		"serein"
	}))
}

fn plaintext_dir(name: &str) -> Option<PathBuf> {
	let development = name.ends_with(".development");
	data_root(development).map(|r| r.join("plaintext-login"))
}

fn valid_name(name: &str) -> bool {
	for account in ["discord-session", "discord-session.development"] {
		if name == account {
			return true;
		}
		if let Some(suffix) = name.strip_prefix(account).and_then(|s| s.strip_prefix('.')) {
			if !suffix.is_empty()
				&& suffix.len() <= 20
				&& suffix.bytes().all(|b| b.is_ascii_digit())
			{
				return true;
			}
		}
	}
	false
}

/// Private-dir check (upstream `private_directory`, read-only form):
/// must exist as a non-symlink dir with no group/other access on unix.
fn private_directory(directory: &Path) -> Result<bool, CredentialError> {
	let metadata = match std::fs::symlink_metadata(directory) {
		Ok(m) => m,
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
		Err(_) => return Err(CredentialError::Unavailable),
	};
	if !metadata.is_dir() || metadata.file_type().is_symlink() {
		return Err(CredentialError::Unavailable);
	}
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		if metadata.permissions().mode() & 0o077 != 0 {
			return Err(CredentialError::Unavailable);
		}
	}
	Ok(true)
}

fn keyring_stale(directory: &Path, name: &str) -> Result<bool, CredentialError> {
	if !private_directory(directory)? {
		return Ok(false);
	}
	match std::fs::symlink_metadata(directory.join(format!(".stale-{name}"))) {
		Ok(m) if m.is_file() && !m.file_type().is_symlink() => Ok(true),
		Ok(_) => Err(CredentialError::Unavailable),
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
		Err(_) => Err(CredentialError::Unavailable),
	}
}

/// Plaintext fallback load (upstream `plaintext_login::load` semantics).
fn plaintext_load(directory: &Path, name: &str) -> Result<Option<SessionSecret>, CredentialError> {
	use std::io::Read;
	if !valid_name(name) {
		return Err(CredentialError::Invalid);
	}
	if !private_directory(directory)? {
		return Ok(None);
	}
	let path = directory.join(name);
	let metadata = match std::fs::symlink_metadata(&path) {
		Ok(m) => m,
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
		Err(_) => return Err(CredentialError::Unavailable),
	};
	if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_BYTES {
		return Err(CredentialError::Invalid);
	}
	#[cfg(unix)]
	{
		use std::os::unix::fs::MetadataExt;
		if metadata.mode() & 0o077 != 0 || metadata.nlink() != 1 {
			return Err(CredentialError::Unavailable);
		}
	}
	let mut file = std::fs::File::open(path).map_err(|_| CredentialError::Unavailable)?;
	let mut value = zeroize::Zeroizing::new(String::new());
	file.take(MAX_BYTES + 1)
		.read_to_string(&mut value)
		.map_err(|_| CredentialError::Invalid)?;
	if value.len() as u64 > MAX_BYTES {
		return Err(CredentialError::Invalid);
	}
	SessionSecret::from_owner_input(value.trim().to_owned())
		.map(Some)
		.map_err(|_| CredentialError::Invalid)
}

// ---- OS keyring (Secret Service over session D-Bus, linux) ----

static STORE_ATTEMPT: Mutex<Option<(Instant, CredentialError)>> = Mutex::new(None);

fn keyring_load(name: &str) -> Result<Option<SessionSecret>, CredentialError> {
	// Bounded worker thread with a hard timeout (upstream login_keyring
	// parity): a stalled provider cannot hang boot.
	let (tx, rx) = std::sync::mpsc::channel();
	let name_owned = name.to_owned();
	std::thread::spawn(move || {
		let _ = tx.send(keyring_load_inner(&name_owned));
	});
	match rx.recv_timeout(LOAD_TIMEOUT) {
		Ok(result) => result,
		Err(_) => Err(CredentialError::TimedOut),
	}
}

#[cfg(target_os = "linux")]
fn keyring_load_inner(name: &str) -> Result<Option<SessionSecret>, CredentialError> {
	ensure_store()?;
	let store = zbus_secret_service_keyring_store::Store::new()
		.map_err(|_| CredentialError::Unavailable)?;
	keyring_core::set_default_store(store);
	match keyring_core::Entry::new(SERVICE, name) {
		Ok(entry) => match entry.get_password() {
			Ok(value) => SessionSecret::from_owner_input(value)
				.map(Some)
				.map_err(|_| CredentialError::Invalid),
			Err(keyring_core::Error::NoEntry) => Ok(None),
			Err(_) => Err(CredentialError::Unavailable),
		},
		Err(keyring_core::Error::NoDefaultStore) => Err(CredentialError::NoStore),
		Err(_) => Err(CredentialError::Unavailable),
	}
}

#[cfg(not(target_os = "linux"))]
fn keyring_load_inner(_name: &str) -> Result<Option<SessionSecret>, CredentialError> {
	// Non-linux keyring access needs the platform crate's native stores;
	// on those targets the plaintext fallback above still applies.
	Err(CredentialError::Unavailable)
}

/// Ensure a Secret Service provider is registered; retry once after
/// activating KWallet (upstream `credential_store` parity).
#[cfg(target_os = "linux")]
fn ensure_store() -> Result<(), CredentialError> {
	const RETRY: Duration = Duration::from_secs(15);
	if keyring_core::get_default_store().is_some() {
		return Ok(());
	}
	let mut guard = STORE_ATTEMPT.lock().unwrap_or_else(|e| e.into_inner());
	if let Some((at, error)) = *guard
		&& at.elapsed() < RETRY
		&& (error != CredentialError::NoStore || secret_service_absence() == error)
	{
		return Err(error);
	}
	let store = zbus_secret_service_keyring_store::Store::new().or_else(|_| {
		activate_kwallet();
		zbus_secret_service_keyring_store::Store::new()
	});
	match store {
		Ok(store) => {
			keyring_core::set_default_store(store);
			*guard = None;
			Ok(())
		}
		Err(_) => {
			let error = secret_service_absence();
			*guard = Some((Instant::now(), error));
			Err(error)
		}
	}
}

/// Confirmed absence (no bus socket, or no activatable/owned store name)
/// is `NoStore`; anything ambiguous is `Unavailable` (upstream parity).
#[cfg(target_os = "linux")]
fn secret_service_absence() -> CredentialError {
	use zbus::names::WellKnownName;
	const STORES: [&str; 3] = [
		"org.freedesktop.secrets",
		"org.kde.kwalletd6",
		"org.kde.kwalletd5",
	];
	if std::env::var("DBUS_SESSION_BUS_ADDRESS").is_err() {
		// No bus address known and no runtime dir to probe: absence
		// cannot be proven without an unsafe geteuid, so treat the
		// store as unavailable rather than absent.
		let runtime = match std::env::var("XDG_RUNTIME_DIR") {
			Ok(v) if !v.is_empty() => v,
			_ => return CredentialError::Unavailable,
		};
		match std::fs::symlink_metadata(Path::new(&runtime).join("bus")) {
			Err(e) if e.kind() == std::io::ErrorKind::NotFound => return CredentialError::NoStore,
			Err(_) => return CredentialError::Unavailable,
			Ok(_) => {}
		}
	}
	let Ok(connection) = zbus::blocking::Connection::session() else {
		return CredentialError::Unavailable;
	};
	let Ok(bus) = zbus::blocking::fdo::DBusProxy::new(&connection) else {
		return CredentialError::Unavailable;
	};
	let Ok(activatable) = bus.list_activatable_names() else {
		return CredentialError::Unavailable;
	};
	let present = STORES.iter().any(|store| {
		activatable.iter().any(|n| n.as_str() == *store)
			|| bus
				.name_has_owner(WellKnownName::from_static_str_unchecked(store).into())
				.unwrap_or(true)
	});
	if present {
		CredentialError::Unavailable
	} else {
		CredentialError::NoStore
	}
}

/// KWallet often is not D-Bus activatable under the Secret Service name;
/// start the daemon, then wait briefly for it to claim the name.
#[cfg(target_os = "linux")]
fn activate_kwallet() {
	use zbus::names::WellKnownName;
	let Ok(connection) = zbus::blocking::Connection::session() else {
		return;
	};
	let Ok(bus) = zbus::blocking::fdo::DBusProxy::new(&connection) else {
		return;
	};
	let started = ["org.kde.kwalletd6", "org.kde.kwalletd5"]
		.iter()
		.any(|daemon| {
			bus.start_service_by_name(WellKnownName::from_static_str_unchecked(daemon), 0)
				.is_ok()
		});
	if !started {
		return;
	}
	let secrets = WellKnownName::from_static_str_unchecked("org.freedesktop.secrets");
	for _ in 0..20 {
		if bus.name_has_owner(secrets.clone().into()).unwrap_or(false) {
			return;
		}
		std::thread::sleep(Duration::from_millis(100));
	}
}

/// Keyring entry body for forget (upstream `entry` parity): `NoStore`
/// when no store is registered, else the live entry.
#[cfg(target_os = "linux")]
fn keyring_entry(name: &str) -> Result<keyring_core::Entry, CredentialError> {
	ensure_store_inner()?;
	keyring_core::Entry::new(SERVICE, name).map_err(|error| match error {
		keyring_core::Error::NoDefaultStore => CredentialError::NoStore,
		_ => CredentialError::Unavailable,
	})
}

/// Keyring delete (upstream `forget_entry` parity): a missing entry is
/// success; `NoStore` passes through so the caller can retire fences.
#[cfg(target_os = "linux")]
fn keyring_forget(name: &str) -> Result<(), CredentialError> {
	match keyring_entry(name)?.delete_credential() {
		Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
		Err(_) => Err(CredentialError::Unavailable),
	}
}

#[cfg(not(target_os = "linux"))]
fn keyring_forget(_name: &str) -> Result<(), CredentialError> {
	Err(CredentialError::Unavailable)
}

/// Forget a saved login (upstream `forget_login` parity, J52): fence
/// the entry with the stale marker first (so an unavailable keyring
/// cannot resurrect it on the next load), delete the plaintext file
/// and the keyring entry, then retire the fence only once deletion is
/// confirmed. `Err(NoStore)` from the keyring with a flavored
/// (roster-slot) name still retires the fence; the launch entries
/// keep theirs until a store exists to confirm.
pub fn forget_login(name: &str) -> Result<(), CredentialError> {
	let directory = plaintext_dir(name);
	// Fence even a late default-backend save before attempting native
	// deletion.
	let local = match directory.as_ref() {
		Some(directory) => mark_stale(directory, name).and_then(|()| {
			plaintext_forget(directory, name)
		}),
		None => Ok(()),
	};
	let stored = keyring_forget(name);
	local?;
	// Forgotten roster slots can release their fence when no OS store
	// exists; the launch entry's marker stays until confirmed deletion.
	let launch = matches!(name, "discord-session" | "discord-session.development");
	if (stored.is_ok() || (stored == Err(CredentialError::NoStore) && !launch))
		&& let Some(directory) = directory
	{
		plain_current(&directory, name)?;
	}
	match stored {
		Err(CredentialError::NoStore) => Ok(()),
		stored => stored,
	}
}

/// Full restore order (upstream `load_login` parity): plaintext file
/// first when present and un-fenced, then the OS keyring.
pub fn load_login(name: &str) -> Result<Option<SessionSecret>, CredentialError> {
	if let Some(directory) = plaintext_dir(name) {
		if let Some(secret) = plaintext_load(&directory, name)? {
			return Ok(Some(secret));
		}
		if keyring_stale(&directory, name)? {
			return Ok(None);
		}
	}
	keyring_load(name)
}

// ---- Persistence of a Discord-rotated token (upstream `save_login`) ----

/// Bounded, best-effort plaintext persistence directory entries, for
/// the marker/file caps (upstream `plaintext_login::entries` parity).
fn entries(directory: &Path) -> Result<Vec<std::fs::DirEntry>, CredentialError> {
	if !private_directory(directory)? {
		return Ok(Vec::new());
	}
	let mut files = Vec::new();
	for file in std::fs::read_dir(directory).map_err(|_| CredentialError::Unavailable)? {
		if files.len() == MAX_FILES {
			return Err(CredentialError::Unavailable);
		}
		files.push(file.map_err(|_| CredentialError::Unavailable)?);
	}
	Ok(files)
}

/// Create the plaintext dir 0700 (upstream `private_directory(create)`
/// semantics), then report existence.
fn private_directory_create(directory: &Path) -> Result<bool, CredentialError> {
	#[cfg(unix)]
	{
		use std::os::unix::fs::DirBuilderExt;
		std::fs::DirBuilder::new()
			.recursive(true)
			.mode(0o700)
			.create(directory)
			.map_err(|_| CredentialError::Unavailable)?;
	}
	#[cfg(not(unix))]
	std::fs::create_dir_all(directory).map_err(|_| CredentialError::Unavailable)?;
	private_directory(directory)
}

fn sync_directory(directory: &Path) -> Result<(), CredentialError> {
	#[cfg(unix)]
	{
		match std::fs::File::open(directory).and_then(|file| file.sync_all()) {
			Ok(()) => Ok(()),
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
			Err(_) => Err(CredentialError::Unavailable),
		}
	}
	#[cfg(not(unix))]
	{
		let _ = directory;
		Ok(())
	}
}

fn cleanup_temporary(directory: &Path) -> Result<(), CredentialError> {
	for file in entries(directory)? {
		let name = file.file_name();
		let name = name.to_str().ok_or(CredentialError::Unavailable)?;
		if name.starts_with(".pending-") || name.ends_with(".tmp") {
			std::fs::remove_file(file.path()).map_err(|_| CredentialError::Unavailable)?;
		}
	}
	sync_directory(directory)
}

/// Fence the entry with an empty `.stale-<name>` marker (upstream
/// `mark_stale` parity): a late keyring write for the old token must
/// not resurrect once the new one is committed elsewhere.
fn mark_stale(directory: &Path, name: &str) -> Result<(), CredentialError> {
	private_directory_create(directory)?;
	let mut names = std::collections::BTreeSet::new();
	for file in entries(directory)? {
		let filename = file.file_name();
		let filename = filename.to_str().ok_or(CredentialError::Unavailable)?;
		let entry = filename.strip_prefix(".stale-").unwrap_or(filename);
		if valid_name(entry) {
			names.insert(entry.to_owned());
		}
	}
	if !names.contains(name) && names.len() >= MAX_MARKERS {
		return Err(CredentialError::Unavailable);
	}
	if !keyring_stale(directory, name)? {
		atomic_write(directory, &format!(".stale-{name}"), b"")?;
	}
	Ok(())
}

fn atomic_write(directory: &Path, name: &str, bytes: &[u8]) -> Result<(), CredentialError> {
	use std::io::Write;
	// tempfile crate style: `.pending-…` temp in the same dir, fsync,
	// rename over the destination, fsync the directory. No new dep:
	// uniqueness comes from pid + counter + timestamp attempt.
	static COUNTER: AtomicU64 = AtomicU64::new(0);
	for _ in 0..16 {
		let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
		let temp_name = format!(
			".pending-{}-{unique}-{}",
			std::process::id(),
			Instant::now().elapsed().as_nanos()
		);
		let temp_path = directory.join(&temp_name);
		match std::fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.open(&temp_path)
		{
			Ok(mut file) => {
				#[cfg(unix)]
				{
					use std::os::unix::fs::PermissionsExt;
					let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
				}
				file.write_all(bytes)
					.and_then(|()| file.sync_all())
					.map_err(|_| CredentialError::Unavailable)?;
				drop(file);
				std::fs::rename(&temp_path, directory.join(name))
					.map_err(|_| CredentialError::Unavailable)?;
				return sync_directory(directory);
			}
			Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
			Err(_) => return Err(CredentialError::Unavailable),
		}
	}
	Err(CredentialError::Unavailable)
}

fn plaintext_forget(directory: &Path, name: &str) -> Result<(), CredentialError> {
	if !valid_name(name) {
		return Err(CredentialError::Invalid);
	}
	if !private_directory(directory)? {
		return Ok(());
	}
	cleanup_temporary(directory)?;
	match std::fs::remove_file(directory.join(name)) {
		Ok(()) => sync_directory(directory),
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
		Err(_) => Err(CredentialError::Unavailable),
	}
}

fn plain_current(directory: &Path, name: &str) -> Result<(), CredentialError> {
	plaintext_forget(directory, name)?;
	match std::fs::remove_file(directory.join(format!(".stale-{name}"))) {
		Ok(()) => sync_directory(directory),
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
		Err(_) => Err(CredentialError::Unavailable),
	}
}

fn plaintext_save(directory: &Path, name: &str, secret: &SessionSecret) -> Result<(), CredentialError> {
	if !valid_name(name) || secret.expose().len() as u64 > MAX_BYTES {
		return Err(CredentialError::Invalid);
	}
	cleanup_temporary(directory)?;
	let secrets = entries(directory)?
		.into_iter()
		.filter(|file| file.file_name().to_str().is_some_and(valid_name))
		.count();
	if !directory.join(name).exists() && secrets >= MAX_ENTRIES {
		return Err(CredentialError::Unavailable);
	}
	// Commit authority before the secret: an interrupted write must not
	// restore an older account.
	mark_stale(directory, name)?;
	atomic_write(directory, name, secret.expose().as_bytes())
}

/// Keyring write (upstream `save_entry` parity).
fn keyring_save(name: &str, secret: &SessionSecret) -> Result<(), CredentialError> {
	#[cfg(target_os = "linux")]
	{
		ensure_store_inner()?;
		let entry = keyring_core::Entry::new(SERVICE, name)
			.map_err(|error| match error {
				keyring_core::Error::NoDefaultStore => CredentialError::NoStore,
				_ => CredentialError::Unavailable,
			})?;
		return entry
			.set_password(secret.expose())
			.map_err(|_| CredentialError::Unavailable);
	}
	#[cfg(not(target_os = "linux"))]
	{
		let _ = (name, secret);
		Err(CredentialError::Unavailable)
	}
}

/// `ensure_store` without the load-side cache guards (upstream
/// `credential_store`); shares the STORE_ATTEMPT guard.
#[cfg(target_os = "linux")]
fn ensure_store_inner() -> Result<(), CredentialError> {
	const RETRY: Duration = Duration::from_secs(15);
	if keyring_core::get_default_store().is_some() {
		return Ok(());
	}
	let mut guard = STORE_ATTEMPT.lock().unwrap_or_else(|e| e.into_inner());
	if let Some((at, error)) = *guard
		&& at.elapsed() < RETRY
		&& (error != CredentialError::NoStore || secret_service_absence() == error)
	{
		return Err(error);
	}
	let store = zbus_secret_service_keyring_store::Store::new().or_else(|_| {
		activate_kwallet();
		zbus_secret_service_keyring_store::Store::new()
	});
	match store {
		Ok(store) => {
			keyring_core::set_default_store(store);
			*guard = None;
			Ok(())
		}
		Err(_) => {
			let error = secret_service_absence();
			*guard = Some((Instant::now(), error));
			Err(error)
		}
	}
}

/// Persist a Discord-rotated token to the entry it was restored from
/// (upstream `save_login` order, J51): fence the plaintext fallback
/// and retire any plain file first, save to the keyring, and only on
/// a confirmed `NoStore` write a 0600 plaintext file. Non-Linux
/// keyring access is unavailable in this shell, so `save` there is a
/// plain-file write (the load path already has that shape).
pub fn save_login(name: &str, secret: &SessionSecret) -> Result<(), CredentialError> {
	let directory = plaintext_dir(name);
	// Fence the entry and retire any fallback before native IO: until
	// the keyring confirms the new token, neither an older keyring
	// entry nor an older plain file may restore.
	if let Some(directory) = directory.as_ref() {
		mark_stale(directory, name)?;
		plaintext_forget(directory, name)?;
	}
	match keyring_save(name, secret) {
		Ok(()) => {
			if let Some(directory) = directory {
				plain_current(&directory, name)?;
			}
			Ok(())
		}
		Err(CredentialError::NoStore) => {
			let directory = directory.ok_or(CredentialError::NoStore)?;
			plaintext_save(&directory, name, secret)
		}
		Err(error) => Err(error),
	}
}
