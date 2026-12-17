//! Web dashboard.
//!
//! Security:
//! - a password is required (any non-empty password the owner chooses), checked against its
//!   Argon2id hash; a random initial password is generated on first start;
//! - sessions use a random 256-bit cookie, `HttpOnly` + `SameSite=Strict` (+ `Secure` behind HTTPS);
//! - an IP address (or IPv6 /64 prefix) is locked out for 15 minutes after 5 wrong passwords;
//! - TeamSpeak login: 6-digit code sent as a private message, 3 attempts, valid 5 minutes, with
//!   limits per address, per person and for the whole server (see `login`);
//! - access is restricted to allowed networks (default: local network only);
//! - requests coming from other sites are refused (Origin / Sec-Fetch-Site), JSON is required;
//! - security headers (strict CSP, no framing, no caching...).
//!
//! Layout: `types` holds the data exchanged with the bot loop, `net`, `password` and `security`
//! the protections, `lang` the language of each request, `reply` and `assets` the shared
//! responses, and one module per route group
//! (`sign_in`, `playback`, `settings`, `playlists`, `stats`, `blindtest`).

use std::collections::HashMap;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{ConnectInfo, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ipnet::IpNet;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::access::{self, Caller, Lookup, Op, PresenceView, SessionKind};
use crate::auth;
use crate::blindtest::engine::{self, Brief, Candidate, Engine, PlayerKey, Viewer};
use crate::blindtest::store::Store;
use crate::bot::Internal;
use crate::config::{Config, IdleConfig};
use crate::i18n::Lang;
use crate::library::Editor;
use crate::login::{self, Login, Refusal, Target, Verdict};
use crate::player::LoopMode;
use crate::resolve::Resolved;
use crate::settings::Settings;

mod assets;
mod blindtest;
mod json_body;
mod lang;
mod net;
mod password;
mod playback;
mod playlists;
mod reply;
mod security;
mod settings;
mod sign_in;
mod stats;
mod types;

use self::assets::*;
use self::blindtest::*;
use self::json_body::JsonBody;
use self::lang::*;
pub use self::net::*;
pub use self::password::*;
use self::playback::*;
use self::playlists::*;
use self::reply::*;
use self::security::*;
use self::settings::*;
use self::sign_in::*;
use self::stats::*;
pub use self::types::*;

const COOKIE: &str = "tsmb_session";

struct AppState {
	cfg: Arc<RwLock<Arc<Config>>>,
	http: reqwest::Client,
	snapshot: Arc<RwLock<Snapshot>>,
	bot: mpsc::UnboundedSender<Internal>,
	/// Argon2id hash of the dashboard password.
	password: Arc<RwLock<String>>,
	/// Password forced by config.toml / DASHBOARD_PASSWORD (cannot be changed from the panel).
	password_locked: bool,
	/// File holding the initial password (deleted as soon as it is changed).
	initial_file: PathBuf,
	/// Concurrent password verifications (Argon2 is deliberately expensive).
	verify_slots: tokio::sync::Semaphore,
	/// Open sessions (keyed by cookie token) and reasons for recent closures.
	sessions: Mutex<access::Sessions>,
	/// Wrong passwords per address.
	failures: Mutex<HashMap<IpKey, (u32, Instant)>>,
	/// TeamSpeak code login: challenges, limits and locks (shared with the bot for `!login`).
	login: Arc<Mutex<Login>>,
	/// Concurrent code verifications.
	code_slots: tokio::sync::Semaphore,
	library: Arc<crate::library::Library>,
	history: Arc<crate::stats::History>,
	/// Who is who in the statistics (merges, nicknames seen).
	people: Arc<crate::people::People>,
	/// One playlist import / resync at a time.
	import_slots: tokio::sync::Semaphore,
	/// Blind test engine (shared with the bot loop).
	blind: Arc<Mutex<Engine>>,
	/// Recorded blind test games.
	blind_store: Arc<Store>,
}

type St = Arc<AppState>;

/// What the web server shares with the bot.
pub struct WebShared {
	pub cfg: Arc<RwLock<Arc<Config>>>,
	pub http: reqwest::Client,
	pub snapshot: Arc<RwLock<Snapshot>>,
	pub bot: mpsc::UnboundedSender<Internal>,
	pub auth: Option<DashboardAuth>,
	pub library: Arc<crate::library::Library>,
	pub history: Arc<crate::stats::History>,
	pub people: Arc<crate::people::People>,
	pub login: Arc<Mutex<Login>>,
	pub blind: Arc<Mutex<Engine>>,
	pub blind_store: Arc<Store>,
}

pub async fn start(shared: WebShared) {
	let WebShared {
		cfg: cfg_handle,
		http,
		snapshot,
		bot,
		auth,
		library,
		history,
		people,
		login: login_state,
		blind,
		blind_store,
	} = shared;
	let Some(auth) = auth else { return };
	let cfg = cfg_handle.read().unwrap().clone();
	let d = &cfg.dashboard;
	let state = Arc::new(AppState {
		password: auth.hash,
		password_locked: auth.locked,
		initial_file: auth.initial_file,
		verify_slots: tokio::sync::Semaphore::new(2),
		sessions: Mutex::new(access::Sessions::default()),
		failures: Mutex::new(HashMap::new()),
		login: login_state,
		code_slots: tokio::sync::Semaphore::new(2),
		cfg: cfg_handle.clone(),
		http,
		snapshot,
		bot,
		library,
		history,
		people,
		import_slots: tokio::sync::Semaphore::new(1),
		blind,
		blind_store,
	});

	let app = router(state.clone());

	// Session sweep: expiries, people leaving the TeamSpeak server, bot unreachable.
	tokio::spawn(async move {
		let mut every = tokio::time::interval(SWEEP_EVERY);
		every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
		loop {
			every.tick().await;
			sweep_sessions(&state);
		}
	});

	let listener = match tokio::net::TcpListener::bind(&d.listen).await {
		Ok(l) => l,
		Err(e) => {
			tracing::error!("Dashboard: cannot listen on {}: {}", d.listen, e);
			return;
		}
	};
	tracing::info!(
		"Dashboard available on port {} (allowed networks: {})",
		d.listen.rsplit(':').next().unwrap_or(&d.listen),
		d.allowed_networks.join(", ")
	);
	if let Err(e) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await {
		tracing::error!("Dashboard stopped: {}", e);
	}
}

/// Every dashboard route, with the security layers.
fn router(state: St) -> Router {
	Router::new()
		.route("/api/login", post(login))
		.route("/api/login/info", get(login_info))
		.route("/api/login/names", get(login_names))
		.route("/api/login/code", post(login_code))
		.route("/api/login/verify", post(login_verify))
		.route("/api/logout", post(logout))
		.route("/api/state", get(state_handler))
		.route("/api/action", post(action))
		.route("/api/lyrics", get(lyrics_handler))
		.route("/api/video", get(video_get).post(video_post))
		.route("/api/video/control", post(video_control))
		.route("/api/config", get(config_get).post(config_post))
		.route("/api/password", post(password_post))
		.route("/api/playlists", get(playlists_list))
		.route("/api/playlists/import", post(playlists_import))
		.route("/api/playlists/from-queue", post(playlist_from_queue))
		.route("/api/playlists/{id}", get(playlist_get))
		.route("/api/playlists/{id}/sync", post(playlist_sync))
		.route("/api/playlists/{id}/rename", post(playlist_rename))
		.route("/api/playlists/{id}/delete", post(playlist_delete))
		.route("/api/playlists/{id}/restore", post(playlist_restore))
		.route("/api/playlists/{id}/play", post(playlist_play))
		.route("/api/stats", get(stats_get))
		.route("/api/stats/reset", post(stats_reset))
		.route("/api/stats/merge", post(stats_merge))
		.route("/api/stats/unmerge", post(stats_unmerge))
		.route("/api/stats/members", get(stats_members))
		.route("/api/stats/suggestions/accept", post(stats_suggestions_accept))
		.route("/api/blindtest", get(blind_get))
		.route("/api/blindtest/start", post(blind_start))
		.route("/api/blindtest/join", post(blind_join))
		.route("/api/blindtest/guess", post(blind_guess))
		.route("/api/blindtest/skip", post(blind_skip))
		.route("/api/blindtest/stop", post(blind_stop))
		.route("/api/blindtest/leaderboard", get(blind_leaderboard))
		.route("/api/blindtest/leaderboard/reset", post(blind_leaderboard_reset))
		.fallback(get(static_file))
		.layer(middleware::from_fn_with_state(state.clone(), guard))
		.layer(middleware::from_fn(security_headers))
		.with_state(state)
}

/// Session sweep interval.
const SWEEP_EVERY: Duration = Duration::from_secs(5);

#[cfg(test)]
mod tests;
