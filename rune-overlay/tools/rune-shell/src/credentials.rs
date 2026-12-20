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
//! Read-only: this module never writes, rotates or forgets a token.
//! Errors collapse to `None` at the caller (any failure = demo mode).

use client_core::auth::SessionSecret;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SERVICE: &str = "cz.viceverse.serein";
const MAX_BYTES: u64 = 2048;
const LOAD_TIMEOUT: Duration = Duration::from_secs(10);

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
		let runtime = std::env::var("XDG_RUNTIME_DIR")
			.unwrap_or_else(|| format!("/run/user/{}", effective_uid()));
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

#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn effective_uid() -> u32 {
	unsafe extern "C" {
		fn geteuid() -> u32;
	}
	// SAFETY: POSIX geteuid takes no arguments and always returns the
	// effective user ID.
	unsafe { geteuid() }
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
