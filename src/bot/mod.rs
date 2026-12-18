//! TeamSpeak connection, main loop and chat commands.
//!
//! `Bot` and its connection loop live here; the other modules add `impl Bot` blocks by concern:
//! `commands` (chat commands), `outbox` (outgoing messages), `blindtest` (game glue),
//! `dashboard` (requests from the web server), `presence` (channel, idle and mute tracking) and
//! `connection` (TeamSpeak helpers).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures::prelude::*;
use tokio::sync::mpsc;
use tokio::time::{self, MissedTickBehavior};
use tsclientlib::data::exts::M2BClientUpdateExt;
use tsclientlib::events::Event;
use tsclientlib::prelude::*;
use tsclientlib::{
	ChannelId, ClientId, Connection, DisconnectOptions, Identity, MessageHandle, MessageTarget, Reason, StreamItem,
};

use crate::blindtest::engine::{self as blind, Actor, Brief, Effect, Engine as BlindEngine, Launcher, TickInput};
use crate::blindtest::prepare;
use crate::blindtest::store::Store;
use crate::config::Config;
use crate::i18n::Lang;
use crate::identity;
use crate::login::{self, Login, TsRefusal};
use crate::player::{Announcement, Enqueued, ExcerptEvent, LoopMode, Player, SeekError};
use crate::resolve::{self, Resolved};
use crate::settings::Settings;
use crate::stats::Who;
use crate::text::{clean_input, escape, fmt_duration, split_message};
use crate::web::{
	now_ms, ChannelView, ClientInfo, Notify, Requester, Snapshot, TrackView, WebCmd, WebError, WebReply, WebRequest,
};

mod blindtest;
mod commands;
mod connection;
mod dashboard;
mod dislike;
mod outbox;
mod presence;
mod video;

use self::blindtest::*;
use self::commands::*;
use self::connection::*;
use self::dashboard::*;
use self::dislike::*;
use self::outbox::*;
use self::presence::*;

/// How often (20 ms ticks) the stream info saved for tracks no longer queued is dropped: once a
/// minute, well within `info_cache`'s grace period for tracks being added.
const INFO_SWEEP_TICKS: u32 = 60 * 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyTo {
	Channel,
	Server,
	Client(ClientId),
}

impl ReplyTo {
	fn target(self) -> MessageTarget {
		match self {
			ReplyTo::Channel => MessageTarget::Channel,
			ReplyTo::Server => MessageTarget::Server,
			ReplyTo::Client(id) => MessageTarget::Client(id),
		}
	}
}

pub enum Internal {
	Resolved {
		reply: ReplyTo,
		requester: Who,
		notify: Option<Notify>,
		front: bool,
		result: Result<Resolved, String>,
	},
	Lyrics {
		to: ReplyTo,
		query: String,
		result: Result<crate::lyrics::Lyrics, String>,
	},
	Web(WebRequest, WebReply),
	/// Message to send (reply from a background task: import, statistics…).
	Say {
		to: ReplyTo,
		text: String,
	},
	/// Private message to every client of this identity (code-login alerts).
	TellUid {
		uid: String,
		text: String,
	},
	/// A blind test excerpt has been prepared (ignored if the game no longer exists).
	BlindPrepared {
		game: u64,
		slot: u64,
		result: Result<prepare::Prepared, String>,
	},
	Shutdown,
}

/// Command sent to TeamSpeak whose failure is reported in the chat once the server answers.
#[derive(Debug, Clone, Copy)]
enum PendingCmd {
	/// `!join`: the bot moves to the channel of whoever asked.
	Move,
}

enum SessionEnd {
	Shutdown,
	Lost(String),
	/// Server settings changed from the dashboard: reconnect immediately.
	Reconfigure,
}

enum WaitEnd {
	Elapsed,
	Shutdown,
	Reconnect,
}

pub struct Bot {
	video: Option<video::Live>,
	video_failure: Option<video::Failure>,
	cfg: Arc<Config>,
	http: reqwest::Client,
	player: Player,
	notice_rx: mpsc::UnboundedReceiver<crate::player::Notice>,
	internal_tx: mpsc::UnboundedSender<Internal>,
	internal_rx: mpsc::UnboundedReceiver<Internal>,
	identity: Identity,
	/// Link resolutions in progress (to enforce the maximum queue size).
	pending: usize,
	/// Commands awaiting the server's answer (to report errors).
	pending_cmds: HashMap<MessageHandle, (ReplyTo, PendingCmd)>,
	warned_mute: bool,
	/// Messages waiting to be sent (spaced out so as not to trigger the anti-flood protection).
	outbox: VecDeque<Outgoing>,
	/// Login codes sent, awaiting TeamSpeak's confirmation (with the language of the request).
	pending_private: HashMap<MessageHandle, (WebReply, Instant, Lang)>,
	/// When the client list became reliable (connection or end of reconnection).
	connected_at: Option<Instant>,
	/// Code login to the dashboard (shared with the web server).
	login: Arc<parking_lot::Mutex<Login>>,
	/// Anti-flood token bucket: messages that can be sent right away.
	send_tokens: f32,
	last_refill: Instant,
	/// State published for the dashboard.
	snapshot: Arc<RwLock<Snapshot>>,
	/// Configuration from `config.toml` (without dashboard settings or environment variables).
	base: Config,
	/// Settings saved from the dashboard (`settings.json`).
	layer: Settings,
	settings_path: std::path::PathBuf,
	/// Effective configuration shared with the dashboard.
	cfg_handle: Arc<RwLock<Arc<Config>>>,
	/// A change to the server settings requires a reconnection.
	reconnect_requested: bool,
	/// Library of imported playlists.
	library: Arc<crate::library::Library>,
	/// Playback history (statistics).
	history: Arc<crate::stats::History>,
	/// Who is who in the statistics (nicknames seen, merges).
	people: Arc<crate::people::People>,
	/// People present in the bot's channel (last measurement).
	listeners: Option<u32>,
	/// Among them, those who are listening (sound not muted, not away, bot not muted for them).
	listening: Vec<String>,
	/// Per-listener mute of the bot (measurement of the sound each person receives).
	mute_watch: crate::reception::MuteWatch,
	/// Hash of the dashboard password, shared with the web server.
	dashboard_hash: Option<Arc<RwLock<String>>>,
	/// Last "heavy" command of each user (anti-flood).
	cooldowns: HashMap<ClientId, Instant>,
	/// Last !stats summary (shared computation, valid for one minute), with its language.
	stats_cache: Arc<std::sync::Mutex<Option<(Instant, Lang, String)>>>,
	stats_busy: Arc<std::sync::atomic::AtomicBool>,
	/// Nobody (apart from the bot) in its channel.
	alone: bool,
	alone_since: Option<Instant>,
	/// Playback resumed by hand while the channel is empty: no new automatic pause.
	alone_override: bool,
	/// Pause triggered automatically (empty channel).
	auto_paused: bool,
	/// Since when nothing has been playing.
	idle_since: Option<Instant>,
	returned_home: bool,
	/// Home channel (the one joined on connection).
	home_channel: Option<ChannelId>,
	/// "Away" status set by the bot.
	away: bool,
	away_changed: Instant,
	/// Blind test engine (shared with the web server).
	blind: Arc<parking_lot::Mutex<BlindEngine>>,
	/// Saved blind test games.
	blind_store: Arc<Store>,
	/// Excerpt info files (`tmp/` next to the library, also used by `info_cache`).
	blind_tmp: std::path::PathBuf,
	/// Excerpt events noticed by the bot itself (excerpt lost at the start of a round).
	blind_events: Vec<(u64, ExcerptEvent)>,
}

impl Bot {
	pub fn new(
		base: Config,
		layer: Settings,
		settings_path: std::path::PathBuf,
		cfg: Config,
		identity: Identity,
		dashboard_hash: Option<Arc<RwLock<String>>>,
	) -> Result<Self> {
		let (notice_tx, notice_rx) = mpsc::unbounded_channel();
		let (internal_tx, internal_rx) = mpsc::unbounded_channel();
		let mut player = Player::new(cfg.audio.clone(), cfg.resolved_tools(), notice_tx)?;
		player.set_lang(cfg.lang());
		let mut blind = BlindEngine::default();
		blind.set_lang(cfg.lang());
		if let Some(v) = layer.volume {
			player.set_volume(v);
		}
		let cfg = Arc::new(cfg);
		let data_dir = settings_path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
		let library = Arc::new(crate::library::Library::load(&data_dir.join("library.json")));
		let history = Arc::new(crate::stats::History::new(&data_dir.join("history.jsonl")));
		let people = Arc::new(crate::people::People::load(&data_dir));
		// Excerpt info files: outside the served folder, emptied at startup.
		let blind_tmp = data_dir.join("tmp");
		if let Err(e) = std::fs::create_dir_all(&blind_tmp) {
			tracing::warn!("Temporary folder {} not created: {}", blind_tmp.display(), e);
		}
		prepare::clean_tmp(&blind_tmp, None);
		// Stream info extracted when a track is added or prepared, reused to start its playback.
		// Process-wide: left off in the unit tests, which create several bots.
		if !cfg!(test) {
			crate::info_cache::init(blind_tmp.clone(), &cfg.resolved_tools());
			player.set_prepare_ahead(true);
		}
		let blind_store = Arc::new(Store::open(data_dir.join("blindtest.jsonl")));
		let http = reqwest::Client::builder()
			.timeout(Duration::from_secs(20))
			.build()
			.map_err(|e| anyhow!("HTTP client: {}", crate::text::error_chain(&e)))?;
		Ok(Self {
			cfg_handle: Arc::new(RwLock::new(cfg.clone())),
			cfg,
			http,
			player,
			notice_rx,
			internal_tx,
			internal_rx,
			identity,
			pending: 0,
			video: None,
			video_failure: None,
			pending_cmds: HashMap::new(),
			warned_mute: false,
			outbox: VecDeque::new(),
			pending_private: HashMap::new(),
			connected_at: None,
			login: Arc::new(parking_lot::Mutex::new(Login::default())),
			send_tokens: MESSAGE_BURST,
			last_refill: Instant::now(),
			snapshot: Arc::new(RwLock::new(Snapshot::default())),
			base,
			layer,
			settings_path,
			reconnect_requested: false,
			library,
			history,
			people,
			listeners: None,
			listening: Vec::new(),
			mute_watch: crate::reception::MuteWatch::default(),
			dashboard_hash,
			cooldowns: HashMap::new(),
			stats_cache: Arc::new(std::sync::Mutex::new(None)),
			stats_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
			alone: false,
			alone_since: None,
			alone_override: false,
			auto_paused: false,
			idle_since: None,
			returned_home: false,
			home_channel: None,
			away: false,
			away_changed: Instant::now(),
			blind: Arc::new(parking_lot::Mutex::new(blind)),
			blind_store,
			blind_tmp,
			blind_events: Vec::new(),
		})
	}

	/// Language of the chat replies and announcements (and of everything the bot pushes on its
	/// own); dashboard replies use the language of the request instead (`WebRequest::lang`).
	pub(crate) fn lang(&self) -> Lang {
		self.cfg.lang()
	}

	pub fn shutdown_sender(&self) -> mpsc::UnboundedSender<Internal> {
		self.internal_tx.clone()
	}

	pub fn config_handle(&self) -> Arc<RwLock<Arc<Config>>> {
		self.cfg_handle.clone()
	}

	pub fn http(&self) -> reqwest::Client {
		self.http.clone()
	}

	pub fn snapshot_handle(&self) -> Arc<RwLock<Snapshot>> {
		self.snapshot.clone()
	}

	pub fn library(&self) -> Arc<crate::library::Library> {
		self.library.clone()
	}

	pub fn history(&self) -> Arc<crate::stats::History> {
		self.history.clone()
	}

	pub fn people(&self) -> Arc<crate::people::People> {
		self.people.clone()
	}

	pub fn login_handle(&self) -> Arc<parking_lot::Mutex<Login>> {
		self.login.clone()
	}

	pub fn blindtest(&self) -> Arc<parking_lot::Mutex<BlindEngine>> {
		self.blind.clone()
	}

	pub fn blind_store(&self) -> Arc<Store> {
		self.blind_store.clone()
	}

	/// Records the finished tracks in the history.
	fn flush_history(&mut self) {
		if self.player.finished.is_empty() {
			return;
		}
		let mut entries = std::mem::take(&mut self.player.finished);
		// Same definition as for listening time.
		let listening = self.listeners.map(|_| self.listening.len() as u32);
		for e in &mut entries {
			e.listeners = listening;
		}
		self.history.append(&entries);
	}

	/// Connection loop with automatic reconnection.
	pub async fn run(mut self) -> Result<()> {
		let mut backoff = Duration::from_secs(5);
		let mut warned_unconfigured = false;
		loop {
			// Server not set yet: wait until it is set from the dashboard.
			if !self.cfg.is_configured() {
				if !warned_unconfigured {
					warned_unconfigured = true;
					tracing::warn!(
						"TeamSpeak server not configured: set its address in the dashboard \
						 (Settings › TeamSpeak server) or in config.toml"
					);
				}
				match self.wait(Duration::from_secs(3600)).await {
					WaitEnd::Shutdown => return Ok(()),
					_ => continue,
				}
			}
			warned_unconfigured = false;
			let started = Instant::now();
			let ended = self.session().await;
			self.finish_video();
			// No reliable client list any more; codes awaiting confirmation will not be sent.
			self.connected_at = None;
			self.expire_private(true);
			// Game in progress: stopped, the set-aside queue will resume on reconnection.
			let fx = self.blind.lock().abort(blind::msg_disconnected(self.lang()), Instant::now(), now_ms());
			self.blind_effects(None, fx, false);
			// The dashboard sees the bot offline right away, even if the next attempt starts at once
			// (settings change): the client list of the old session must no longer be used to judge who
			// is present.
			self.publish(None);
			match ended {
				Ok(SessionEnd::Shutdown) => return Ok(()),
				Ok(SessionEnd::Reconfigure) => {
					tracing::info!("Server settings changed: reconnecting");
					backoff = Duration::from_secs(5);
					continue;
				}
				Ok(SessionEnd::Lost(reason)) => tracing::warn!("Disconnected: {}", reason),
				Err(e) => {
					tracing::error!("Connection error: {:#}", e);
					let text = format!("{:#}", e);
					if text.contains("ServerInvalidPassword") {
						tracing::error!(
							"Server password rejected: fix it in the dashboard (Settings › TeamSpeak \
							 server) or in config.toml."
						);
					} else if text.contains("InvalidPassword") || text.contains("ChannelInvalidPassword") {
						tracing::error!("Channel password rejected: fix it in the dashboard or in config.toml.");
					}
				}
			}
			if started.elapsed() > Duration::from_secs(120) {
				backoff = Duration::from_secs(5);
			}
			tracing::info!("Retrying connection in {} s", backoff.as_secs());
			match self.wait(backoff).await {
				WaitEnd::Shutdown => return Ok(()),
				WaitEnd::Reconnect => backoff = Duration::from_secs(5),
				WaitEnd::Elapsed => backoff = (backoff * 2).min(Duration::from_secs(60)),
			}
		}
	}

	/// Handles an internal message while the bot is not connected to the server.
	/// Returns the requested end of session (shutdown, or reconnection after a settings change).
	fn handle_internal_offline(&mut self, i: Internal) -> Option<SessionEnd> {
		match i {
			Internal::Shutdown => {
				self.end_blind_for_shutdown(None);
				self.player.stop();
				self.flush_history();
				Some(SessionEnd::Shutdown)
			}
			Internal::BlindPrepared { game, slot, result } => {
				self.on_blind_prepared(None, game, slot, result);
				None
			}
			// Nothing can be sent to TeamSpeak for now.
			Internal::Lyrics { .. } | Internal::Say { .. } | Internal::TellUid { .. } => None,
			Internal::Web(req, tx) => {
				let r = self.handle_web(req, None);
				let _ = tx.send(r);
				self.flush_history();
				self.publish(None);
				std::mem::take(&mut self.reconnect_requested).then_some(SessionEnd::Reconfigure)
			}
			Internal::Resolved { requester, notify, front, result, .. } => {
				self.pending = self.pending.saturating_sub(1);
				if let Ok(res) = result {
					self.add_tracks(res, requester, notify, None, front, self.lang());
				}
				None
			}
		}
	}

	/// Waits for `d` while still handling internal messages (player, dashboard).
	async fn wait(&mut self, d: Duration) -> WaitEnd {
		let sleep = time::sleep(d);
		tokio::pin!(sleep);
		let mut publish = time::interval(Duration::from_millis(500));
		loop {
			tokio::select! {
				_ = &mut sleep => return WaitEnd::Elapsed,
				_ = publish.tick() => {
					self.flush_history();
					self.publish(None);
				}
				Some(n) = self.notice_rx.recv() => self.player.on_notice(n),
				Some(i) = self.internal_rx.recv() => match self.handle_internal_offline(i) {
					Some(SessionEnd::Shutdown) => return WaitEnd::Shutdown,
					Some(SessionEnd::Reconfigure) => return WaitEnd::Reconnect,
					_ => {}
				},
			}
		}
	}

	fn connect_options(&self, address: String) -> tsclientlib::ConnectOptions {
		let s = &self.cfg.server;
		let mut opts = Connection::build(address)
			.name(s.nickname.clone())
			.identity(self.identity.clone())
			.logger(crate::tslog::logger())
			.log_commands(std::env::var("TS_LOG_COMMANDS").is_ok());
		if !s.password.is_empty() {
			opts = opts.password(s.password.clone());
		}
		if !s.channel.is_empty() {
			opts = opts.channel(s.channel.clone());
			if !s.channel_password.is_empty() {
				opts = opts.channel_password(s.channel_password.clone());
			}
		}
		opts
	}

	fn save_identity(&mut self, con: &Connection) {
		if let Some(id) = con.get_options().get_identity() {
			self.identity = id.clone();
			if let Err(e) = identity::save(&self.cfg.server.identity_file, id) {
				tracing::warn!("Could not save the identity: {:#}", e);
			}
		}
	}

	async fn session(&mut self) -> Result<SessionEnd> {
		tracing::info!("Connecting to {}…", self.cfg.server.address);
		// While the address is being resolved and the connection established (up to 2 minutes),
		// dashboard and player commands keep being handled.
		let raw_address = self.cfg.server.address.trim().to_string();
		let address = {
			let fut = effective_address(&raw_address);
			tokio::pin!(fut);
			loop {
				tokio::select! {
					a = &mut fut => break a,
					Some(n) = self.notice_rx.recv() => self.player.on_notice(n),
					Some(i) = self.internal_rx.recv() => {
						if let Some(end) = self.handle_internal_offline(i) {
							return Ok(end);
						}
					}
				}
			}
		};
		let mut con = self.connect_options(address).connect()?;

		// What the connection wait loop can be woken up by.
		enum ConnectEvent {
			Con(Option<std::result::Result<StreamItem, tsclientlib::Error>>),
			Timeout,
			Notice(crate::player::Notice),
			Internal(Internal),
		}
		let deadline = time::sleep(Duration::from_secs(120));
		tokio::pin!(deadline);
		loop {
			let ev = {
				let mut events = con.events();
				tokio::select! {
					e = events.next() => ConnectEvent::Con(e),
					_ = &mut deadline => ConnectEvent::Timeout,
					Some(n) = self.notice_rx.recv() => ConnectEvent::Notice(n),
					Some(i) = self.internal_rx.recv() => ConnectEvent::Internal(i),
				}
			};
			match ev {
				ConnectEvent::Con(Some(Ok(StreamItem::BookEvents(_)))) => break,
				ConnectEvent::Con(Some(Ok(StreamItem::IdentityLevelIncreasing(level)))) => {
					tracing::info!("The server requires an identity of level {}, computing…", level)
				}
				ConnectEvent::Con(Some(Ok(StreamItem::IdentityLevelIncreased))) => self.save_identity(&con),
				ConnectEvent::Con(Some(Ok(_))) => {}
				ConnectEvent::Con(Some(Err(e))) => return Err(anyhow!(e)),
				ConnectEvent::Con(None) => return Err(anyhow!("connection closed by the server")),
				ConnectEvent::Timeout => return Err(anyhow!("connection timed out")),
				ConnectEvent::Notice(n) => self.player.on_notice(n),
				ConnectEvent::Internal(i) => {
					if let Some(end) = self.handle_internal_offline(i) {
						leave(&mut con, DisconnectOptions::new().reason(Reason::Clientdisconnect), Duration::from_secs(2)).await;
						return Ok(end);
					}
				}
			}
		}
		self.save_identity(&con);
		tracing::info!("Connected to server \"{}\"", con.get_state()?.server.name);
		subscribe_all(&mut con);
		let mut reconnecting = false;
		// The channel list arrives right after connecting: check a bit later.
		let mut check_channel_at = Some(Instant::now() + Duration::from_secs(3));
		self.warned_mute = false;
		self.pending_cmds.clear();
		self.mute_watch.reset();
		self.outbox.clear();
		// Announcements accumulated while disconnected: too late to post them.
		self.player.announcements.clear();

		let mut tick_count: u32 = 0;
		self.connected_at = Some(Instant::now());
		self.away = false;
		self.alone = false;
		self.alone_since = None;
		let mut ticker = time::interval(Duration::from_millis(20));
		ticker.set_missed_tick_behavior(MissedTickBehavior::Burst);

		enum Ev {
			Tick,
			Con(Option<std::result::Result<StreamItem, tsclientlib::Error>>),
			Notice(crate::player::Notice),
			Internal(Internal),
		}

		loop {
			let ev = {
				let mut events = con.events();
				tokio::select! {
					_ = ticker.tick() => Ev::Tick,
					e = events.next() => Ev::Con(e),
					Some(n) = self.notice_rx.recv() => Ev::Notice(n),
					Some(i) = self.internal_rx.recv() => Ev::Internal(i),
				}
			};

			match ev {
				Ev::Tick => {
					// Saved stream info of tracks no longer (or never) queued, even when idle.
					if tick_count.is_multiple_of(INFO_SWEEP_TICKS) {
						self.player.sweep_info();
					}
					if !self.pending_private.is_empty() {
						self.expire_private(false);
					}
					// During an automatic reconnection, playback is suspended; the dashboard sees the bot
					// offline (no more client list).
					if con.get_state().is_err() {
						if !reconnecting {
							reconnecting = true;
							self.connected_at = None;
							self.publish(None);
						}
						// The blind test measures the outage (beyond 10 s, the game stops).
						tick_count = tick_count.wrapping_add(1);
						if tick_count.is_multiple_of(5) {
							self.blind_tick(None);
						}
						// A game stopped during the outage gives the queue back: the dashboard must see it.
						if tick_count.is_multiple_of(12) {
							self.publish(None);
						}
						continue;
					}
					if reconnecting {
						reconnecting = false;
						self.connected_at = Some(Instant::now());
						// Client ids may have been reassigned: private messages whose expected recipient is
						// unknown are dropped.
						self.outbox.retain(|o| !matches!(o.to, ReplyTo::Client(_)) || o.expect_uid.is_some());
						tracing::info!("Reconnected to the server.");
						subscribe_all(&mut con);
						self.warned_mute = false;
						self.mute_watch.reset();
						check_channel_at = Some(Instant::now() + Duration::from_secs(3));
					}
					if check_channel_at.is_some_and(|t| Instant::now() >= t) {
						check_channel_at = None;
						self.log_channel(&con);
					}
					self.live_tick(&mut con);
					// Leave "away" during playback, including video and blind tests.
					if self.away && (self.player.is_active() || self.video.is_some()) {
						self.set_away(&mut con, false);
					}
					tick_count = tick_count.wrapping_add(1);
					if tick_count.is_multiple_of(50) {
						self.idle_check(&mut con);
					}
					if tick_count.is_multiple_of(12) {
						self.publish(Some(&con));
					}
					// Suspend playback without changing the user's pause state or consuming music frames.
					let audio = if self.video.is_some() { self.player.end_transmission() } else { self.player.tick() };
					if let Some(packet) = audio {
						if con.can_send_audio() {
							self.warned_mute = false;
							match con.send_audio(packet) {
								Ok(()) => self.mute_watch.sent += 1,
								Err(e) => tracing::debug!("Audio packet not sent: {}", e),
							}
						} else if !self.warned_mute && self.away_changed.elapsed() > Duration::from_secs(3) {
							self.warned_mute = true;
							tracing::warn!("The bot cannot speak in this channel (insufficient talk power?)");
							let msg = tr!(self.lang(),
								en: "[color=red]I am not allowed to talk here[/color] (not enough talk power).",
								fr: "[color=red]Je n'ai pas le droit de parler ici[/color] (pouvoir de parole insuffisant).",
							);
							self.say(&mut con, ReplyTo::Channel, msg);
						}
					}
					if tick_count.is_multiple_of(5) {
						self.blind_tick(Some(&mut con));
					}
				}
				Ev::Con(None) => return Ok(SessionEnd::Lost("connection closed".into())),
				Ev::Con(Some(Err(e))) => return Ok(SessionEnd::Lost(e.to_string())),
				Ev::Con(Some(Ok(item))) => match item {
					StreamItem::BookEvents(events) => {
						for e in events {
							if let Event::Message { target, invoker, message } = e {
								let uid = invoker.uid.as_ref().map(|u| B64.encode(&u.0));
								self.on_message(&mut con, target, invoker.id, &invoker.name, uid, &message);
							}
						}
					}
					StreamItem::MessageResult(handle, result) => {
						if self.mute_watch.is_ours(handle) {
							// Counters are read on the next second (see `reception`).
							self.mute_watch.confirmed(handle, result.map_err(connection_refusal), Instant::now());
							if let Some(w) = self.mute_watch.take_warning() {
								tracing::warn!("{}", w);
							}
						} else if let Some((tx, _, l)) = self.pending_private.remove(&handle) {
							let _ = tx.send(match result {
								Ok(()) => Ok(tr!(l, en: "Code sent.", fr: "Code envoyé.").into()),
								Err(e) => Err(send_failed(e, l)),
							});
						} else if let Some((reply, what)) = self.pending_cmds.remove(&handle) {
							if let Err(e) = result {
								let msg = match what {
									PendingCmd::Move => move_failed(e, self.lang()),
								};
								self.say(&mut con, reply, &msg);
							}
						}
					}
					StreamItem::DisconnectedTemporarily(reason) => {
						self.finish_video();
						tracing::warn!("Connection lost ({:?}), reconnecting automatically…", reason)
					}
					StreamItem::IdentityLevelIncreased => self.save_identity(&con),
					// Voice of other people: counted so it can be subtracted from what each person receives
					// (per-listener mute of the bot, see `reception`).
					StreamItem::Audio(packet) => {
						if let tsproto_packets::packets::AudioData::S2C { from, .. } = packet.data().data() {
							self.mute_watch.heard(ClientId(*from));
						}
					}
					_ => {}
				},
				Ev::Notice(n) => self.player.on_notice(n),
				Ev::Internal(Internal::Shutdown) => {
					tracing::info!("Shutting down…");
					self.stop_live(&mut con);
					self.end_blind_for_shutdown(Some(&mut con));
					self.flush_outbox(&mut con);
					self.player.stop();
					self.flush_history();
					let bye = DisconnectOptions::new()
						.reason(Reason::Clientdisconnect)
						.message(tr!(self.lang(), en: "Goodbye!", fr: "Au revoir !"));
					leave(&mut con, bye, Duration::from_secs(3)).await;
					return Ok(SessionEnd::Shutdown);
				}
				Ev::Internal(Internal::Web(WebRequest { cmd: WebCmd::SendPrivate { clid, uid, text }, lang, .. }, tx)) => {
					self.send_private(&mut con, clid, &uid, &text, tx, lang)
				}
				Ev::Internal(Internal::Web(req, tx)) => {
					let r = self.handle_web(req, Some(&mut con));
					let _ = tx.send(r);
					self.publish(Some(&con));
					if std::mem::take(&mut self.reconnect_requested) {
						self.stop_live(&mut con);
						let bye = DisconnectOptions::new()
							.reason(Reason::Clientdisconnect)
							.message(tr!(self.lang(), en: "Settings changed", fr: "Changement de réglages"));
						leave(&mut con, bye, Duration::from_secs(3)).await;
						return Ok(SessionEnd::Reconfigure);
					}
				}
				Ev::Internal(Internal::Say { to, text }) => {
					self.say(&mut con, to, &text);
				}
				Ev::Internal(Internal::TellUid { uid, text }) => self.tell_uid(&mut con, &uid, &text),
				Ev::Internal(Internal::BlindPrepared { game, slot, result }) => {
					self.on_blind_prepared(Some(&mut con), game, slot, result)
				}
				Ev::Internal(Internal::Lyrics { to, query, result }) => {
					let msg = lyrics_message(result, self.lang());
					tracing::info!("Lyrics sent for \"{}\"", query);
					self.say(&mut con, to, &msg);
				}
				Ev::Internal(Internal::Resolved { reply, requester, notify, front, result }) => {
					self.pending = self.pending.saturating_sub(1);
					match result {
						Err(e) => {
							let msg = request_failed(&e, self.lang());
							self.say(&mut con, reply, &msg);
						}
						Ok(res) => match self.add_tracks(res, requester, notify, None, front, self.lang()) {
							Some(msg) => {
								self.say(&mut con, reply, &msg);
							}
							// Playback has started: already announced in the channel, otherwise reply.
							None => {
								if reply != ReplyTo::Channel || !self.cfg.bot.announce_tracks {
									let msg = self.now_playing_text();
									self.say(&mut con, reply, &msg);
								}
							}
						},
					}
				}
			}

			self.flush_announcements(&mut con);
			self.flush_outbox(&mut con);
		}
	}
}

/// Reply to `!lyrics` (sent privately): the lyrics, an instrumental notice or the reason of the
/// failure (already in `l`).
fn lyrics_message(result: Result<crate::lyrics::Lyrics, String>, l: Lang) -> String {
	match result {
		Err(e) => tr!(l, en: format!("[color=red]Lyrics:[/color] {}", e), fr: format!("[color=red]Paroles :[/color] {}", e)),
		Ok(found) => {
			let name = escape(&format!("{} - {}", found.artist, found.title));
			match found.text {
				None => tr!(l,
					en: format!("\"{}\" is an instrumental track.", name),
					fr: format!("« {} » est un morceau instrumental.", name),
				),
				Some(text) => {
					let text = crate::text::truncate(&escape(&text), 8000);
					tr!(l,
						en: format!("[b]Lyrics — {}[/b]\n\n{}\n\n(source: lrclib.net)", name, text),
						fr: format!("[b]Paroles — {}[/b]\n\n{}\n\n(source : lrclib.net)", name, text),
					)
				}
			}
		}
	}
}

#[cfg(test)]
mod tests;
