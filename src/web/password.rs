//! Dashboard password: initial password, Argon2 verification and lockout after repeated
//! failures.

use super::*;

pub(super) const MAX_FAILURES: u32 = 5;
pub(super) const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Maximum number of addresses tracked in a failure table.
pub(super) const MAX_FAILURE_ENTRIES: usize = 1000;

/// Dashboard password, ready to use.
pub struct DashboardAuth {
	/// Hash shared with the bot (the bot is the one that saves and updates it).
	pub(super) hash: Arc<RwLock<String>>,
	pub(super) locked: bool,
	pub(super) initial_file: PathBuf,
}

pub(super) const INITIAL_FILE: &str = "dashboard-initial-password.txt";

fn log_initial_password(pw: &str) {
	tracing::warn!("════════════════════════════════════════════════════════════════");
	tracing::warn!("Initial dashboard password: {}", pw);
	tracing::warn!("Change it right after the first login (Settings › Password).");
	tracing::warn!("════════════════════════════════════════════════════════════════");
}

/// Prepares the dashboard password: the one forced by config.toml or DASHBOARD_PASSWORD, otherwise
/// the one chosen from the panel, otherwise a random initial password, printed in the log until it
/// has been changed.
pub fn prepare_auth(cfg: &Config, layer: &mut Settings, settings_path: &Path) -> Option<DashboardAuth> {
	if !cfg.dashboard.enabled {
		tracing::info!("Dashboard disabled (dashboard.enabled = false)");
		return None;
	}
	let dir = settings_path.parent().unwrap_or_else(|| Path::new("."));
	let initial_file = dir.join(INITIAL_FILE);
	if !cfg.dashboard.password.is_empty() {
		let _ = std::fs::remove_file(&initial_file);
		let hash = Arc::new(RwLock::new(auth::hash_password(&cfg.dashboard.password)));
		return Some(DashboardAuth { hash, locked: true, initial_file });
	}
	if let Some(hash) = &layer.dashboard_password_hash {
		if let Ok(initial) = std::fs::read_to_string(&initial_file) {
			if auth::verify_password(initial.trim(), hash) {
				log_initial_password(initial.trim());
			} else {
				let _ = std::fs::remove_file(&initial_file);
			}
		}
		return Some(DashboardAuth { hash: Arc::new(RwLock::new(hash.clone())), locked: false, initial_file });
	}
	let pw = auth::generate_password();
	let hash = auth::hash_password(&pw);
	layer.dashboard_password_hash = Some(hash.clone());
	if let Err(e) = crate::settings::save(settings_path, layer) {
		tracing::error!("The initial password will not survive a restart: {}", e);
	}
	if let Err(e) = crate::settings::write_private(&initial_file, pw.as_bytes()) {
		tracing::warn!("Could not save {}: {}", initial_file.display(), e);
	}
	log_initial_password(&pw);
	Some(DashboardAuth { hash: Arc::new(RwLock::new(hash)), locked: false, initial_file })
}

impl DashboardAuth {
	pub fn hash_handle(&self) -> Arc<RwLock<String>> {
		self.hash.clone()
	}
}

pub(super) type FailureTable = Mutex<HashMap<IpKey, (u32, Instant)>>;

/// Time left before this address's lockout is lifted, if it is locked out.
pub(super) fn lockout_remaining(table: &FailureTable, key: IpKey) -> Option<Duration> {
	let failures = table.lock();
	let (n, since) = failures.get(&key)?;
	let elapsed = since.elapsed();
	(*n >= MAX_FAILURES && elapsed < FAILURE_WINDOW).then(|| FAILURE_WINDOW - elapsed)
}

/// Address locked out after too many failures? Ready-made 429 `locked_out` response.
#[cfg(test)]
pub(super) fn locked_out(table: &FailureTable, key: IpKey) -> Option<Response> {
	lockout_remaining(table, key).map(|left| lockout_response(left, Lang::default()))
}

/// 429 `locked_out` response for a lockout that lasts another `left`, in language `l`.
pub(super) fn lockout_response(left: Duration, l: Lang) -> Response {
	let minutes = left.as_secs() / 60 + 1;
	json_err_retry(
		StatusCode::TOO_MANY_REQUESTS,
		"locked_out",
		tr!(l,
			en: format!("Too many attempts. Try again in {} {}.", minutes, l.plural(minutes, "minute", "minutes")),
			fr: format!("Trop d'essais. Réessaie dans {} minute(s).", minutes),
		),
		left.as_secs() + 1,
	)
}

/// Reserves a password attempt for this address, before any verification. The attempt is counted
/// as a failure up front, under the same lock as the lockout check: attempts made in parallel
/// therefore cannot exceed `MAX_FAILURES`, and those beyond it are refused without being checked
/// (`Err`: time left on the lockout). A right password then clears the counter
/// (`clear_failures`). Stale entries are pruned along the way.
pub(super) fn reserve_attempt(table: &FailureTable, key: IpKey) -> Result<(), Duration> {
	let mut failures = table.lock();
	let now = Instant::now();
	failures.retain(|_, (_, since)| now.duration_since(*since) < FAILURE_WINDOW);
	if let Some((n, since)) = failures.get(&key) {
		if *n >= MAX_FAILURES {
			return Err(FAILURE_WINDOW.saturating_sub(now.duration_since(*since)));
		}
	}
	if failures.len() >= MAX_FAILURE_ENTRIES && !failures.contains_key(&key) {
		// Table full: forget the oldest address that is not locked out (never an active lockout).
		let oldest = failures.iter().filter(|(_, (n, _))| *n < MAX_FAILURES).min_by_key(|(_, (_, t))| *t).map(|(k, _)| *k);
		if let Some(k) = oldest {
			failures.remove(&k);
		}
	}
	if failures.len() < MAX_FAILURE_ENTRIES || failures.contains_key(&key) {
		failures.entry(key).or_insert((0, now)).0 += 1;
	}
	Ok(())
}

/// Successful attempt: this address's counter starts over from zero.
pub(super) fn clear_failures(table: &FailureTable, key: IpKey) {
	table.lock().remove(&key);
}

/// Failed attempt (already counted by `reserve_attempt`): log it, then make the visitor wait.
pub(super) async fn record_failure(table: &FailureTable, key: IpKey, what: &str) {
	match table.lock().get(&key) {
		Some((n, _)) => tracing::warn!("Dashboard: {} from {} ({} attempt(s))", what, key, n),
		None => tracing::warn!("Dashboard: {} from {}", what, key),
	}
	tokio::time::sleep(Duration::from_millis(600)).await;
}

/// Visitor address according to the trusted proxies of the current configuration.
pub(super) fn visitor_ip(st: &AppState, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
	let trusted = parse_nets(&st.cfg.read().unwrap().dashboard.trusted_proxies);
	client_ip(peer, headers, &trusted)
}

/// Checks a password against the stored hash (off the async runtime threads).
pub(super) async fn password_matches(st: &AppState, candidate: &str) -> bool {
	if candidate.is_empty() || candidate.len() > 1024 {
		return false;
	}
	let Ok(_slot) = st.verify_slots.acquire().await else { return false };
	let hash = st.password.read().unwrap().clone();
	let candidate = candidate.to_string();
	tokio::task::spawn_blocking(move || auth::verify_password(&candidate, &hash)).await.unwrap_or(false)
}
