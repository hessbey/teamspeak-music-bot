//! Requests from the web dashboard: permissions, settings and the published state snapshot.

use super::*;

impl Bot {
	pub(super) fn set_paused(&mut self, paused: bool) {
		self.player.set_paused(paused);
		self.auto_paused = false;
		if !paused && self.alone {
			self.alone_override = true;
		}
	}

	/// Saves the current volume (the other settings go through `apply_stored`).
	pub(super) fn save_settings(&mut self) {
		self.layer.volume = Some(self.player.volume());
		let _ = crate::settings::save(&self.settings_path, &self.layer);
	}

	/// Changes the "stored" configuration (without environment variables), validates it, saves it
	/// and applies it. Returns `true` if a reconnection to the server is needed. Errors are written
	/// in language `l` (the request's).
	fn apply_stored(&mut self, change: impl FnOnce(&mut Config), l: Lang) -> std::result::Result<bool, String> {
		let mut stored = Config::compose_without_env(&self.base, &self.layer);
		change(&mut stored);
		let mut layer = self.layer.clone();
		layer.capture(&stored, &self.base);
		let new_cfg = Config::compose(&self.base, &layer).map_err(|e| crate::config::error_text(&e, l))?;
		let old = &self.cfg.server;
		let reconnect = old.address != new_cfg.server.address
			|| old.password != new_cfg.server.password
			|| old.nickname != new_cfg.server.nickname
			|| old.channel != new_cfg.server.channel
			|| old.channel_password != new_cfg.server.channel_password;
		let (ot, nt) = (&self.cfg.tools, &new_cfg.tools);
		let tools_changed = ot.proxy != nt.proxy || ot.cookies_file != nt.cookies_file || ot.ytdlp_args != nt.ytdlp_args;
		// "Startup volume" changed: it also becomes the current volume.
		let volume_changed = new_cfg.audio.volume != self.cfg.audio.volume;
		layer.volume = Some(if volume_changed { new_cfg.audio.volume } else { self.player.volume() });
		// Saved BEFORE being applied: on failure, nothing changes and the error is reported.
		crate::settings::save(&self.settings_path, &layer).map_err(|e| settings_not_saved(&e, l))?;
		self.layer = layer;
		// Before the player prepares the next track again with the new yt-dlp settings.
		if tools_changed {
			resolve::clear_youtube_block();
		}
		self.player.set_config(new_cfg.audio.clone(), new_cfg.resolved_tools());
		self.player.set_lang(new_cfg.lang());
		self.blind.lock().set_lang(new_cfg.lang());
		if volume_changed {
			self.player.set_volume(new_cfg.audio.volume);
		}
		if !new_cfg.bot.public_messages {
			self.outbox.retain(|o| matches!(o.to, ReplyTo::Client(_)));
		}
		self.cfg = Arc::new(new_cfg);
		*self.cfg_handle.write().unwrap() = self.cfg.clone();
		self.alone_override = false;
		Ok(reconnect)
	}

	/// Appearance and video preferences are saved without going through
	/// `apply_stored`, so nothing changes for playback (player, volume, manual resume while the
	/// bot is alone in its channel). Errors are written in language `l`.
	fn apply_preferences(&mut self, change: impl FnOnce(&mut Config), l: Lang) -> std::result::Result<(), String> {
		let mut stored = Config::compose_without_env(&self.base, &self.layer);
		change(&mut stored);
		let mut layer = self.layer.clone();
		layer.capture(&stored, &self.base);
		// Environment variables included: they always take precedence.
		let preferences = Config::compose(&self.base, &layer).map_err(|e| crate::config::error_text(&e, l))?;
		crate::settings::save(&self.settings_path, &layer).map_err(|e| settings_not_saved(&e, l))?;
		self.layer = layer;
		let mut cfg = (*self.cfg).clone();
		cfg.ui = preferences.ui;
		cfg.video = preferences.video;
		self.cfg = Arc::new(cfg);
		*self.cfg_handle.write().unwrap() = self.cfg.clone();
		Ok(())
	}

	pub(super) fn handle_web(&mut self, req: WebRequest, con: Option<&mut Connection>) -> std::result::Result<String, WebError> {
		// `l`: language of the request, for the reply and the errors sent back to that person.
		let WebRequest { cmd, by, lang: l } = req;
		// Authority: permissions are checked again against the live state (the route check may have
		// relied on a state a few hundred milliseconds old, or preceded a long resolution).
		let live = match (by.uid.as_deref(), con.as_deref()) {
			(Some(uid), Some(c)) => c.get_state().ok().and_then(|state| live_view(state, uid)),
			_ => None,
		};
		authorize(&cmd, &by, live.as_ref(), &self.cfg.bot, l)?;
		if let Some(msg) = refused_during_game(&cmd, l) {
			if self.blind_running() {
				return Err(WebError::blindtest_running(msg));
			}
		}
		let notify = by.notify.clone();
		// Who the statistics record (the password session has no identity).
		let who = Who::new(&by.name, by.uid.clone());
		match cmd {
			WebCmd::Add { tracks, front } => Ok(match self.add_tracks(tracks, who, notify, None, front, l) {
				Some(msg) => crate::text::strip_bbcode(&msg),
				None => playback_started(l).to_string(),
			}),
			WebCmd::Pause => {
				if self.player.is_idle() {
					return Err(nothing_playing(l).into());
				}
				self.set_paused(true);
				Ok(Answer::Paused.text(l).into())
			}
			WebCmd::Resume => {
				self.set_paused(false);
				Ok(Answer::Resumed.text(l).into())
			}
			WebCmd::Dislike { id } => {
				let editor = editor_for(&by, &self.cfg.bot);
				let r = self.dislike_current(&editor, Some(id), l);
				dislike_web(r, l)
			}
			WebCmd::Skip => match self.player.skip(who) {
				Some(t) => Ok(skipped(&t.info.title, l)),
				None => Err(Answer::NothingToSkip.text(l).into()),
			},
			WebCmd::Seek { id, secs } => match self.player.seek(id, secs) {
				Ok(at) => Ok(seeked(at, l)),
				Err(e) => Err(seek_error(e, l)),
			},
			WebCmd::Stop => {
				self.player.stop();
				self.auto_paused = false;
				Ok(Answer::Stopped.text(l).into())
			}
			WebCmd::Clear => Ok(tracks_removed(self.player.clear_queue(), l)),
			WebCmd::Shuffle => {
				if self.player.queue.len() < 2 {
					return Err(Answer::TooFewToShuffle.text(l).into());
				}
				self.player.shuffle();
				Ok(Answer::Shuffled.text(l).into())
			}
			WebCmd::Volume(v) => {
				let v = self.player.set_volume(v);
				self.save_settings();
				Ok(volume_set(v, l))
			}
			WebCmd::Loop(m) => {
				self.player.set_loop(m);
				Ok(Answer::RepeatChanged.text(l).into())
			}
			WebCmd::Remove(id) => match self.player.remove_id(id) {
				Some(t) => Ok(removed(&t.info.title, l)),
				None => Err(Answer::NotInQueue.text(l).into()),
			},
			WebCmd::Move { id, to } => {
				if self.player.move_id(id, to) {
					Ok(Answer::Reordered.text(l).into())
				} else {
					Err(Answer::NotInQueue.text(l).into())
				}
			}
			WebCmd::JoinChannel(id) => {
				let Some(con) = con else { return Err(WebError::bot_offline(l)) };
				let cmd = {
					let state = con.get_state().map_err(|_| WebError::bot_offline(l))?;
					let target = ChannelId(id);
					if !state.channels.contains_key(&target) {
						return Err(Answer::NoSuchChannel.text(l).into());
					}
					let me = state.clients.get(&state.own_client).ok_or_else(|| WebError::bot_offline(l))?;
					if me.channel == target {
						return Err(Answer::AlreadyThere.text(l).into());
					}
					me.client_move(target)
				};
				cmd.send(con).map_err(|e| cannot_move(&e.to_string(), l))?;
				self.summoned();
				Ok(Answer::MoveRequested.text(l).into())
			}
			WebCmd::Settings(idle) => {
				self.apply_stored(|c| c.idle = idle, l)?;
				Ok(Answer::SettingsSaved.text(l).into())
			}
			WebCmd::VideoSettings(cfg) => {
				let disable = !cfg.enabled;
				self.apply_preferences(|c| c.video = cfg, l)?;
				if disable {
					if let Some(c) = con {
						self.stop_live(c);
					}
					self.video_failure = None;
				}
				Ok(Answer::SettingsSaved.text(l).into())
			}
			WebCmd::VideoStart(url) => {
				self.start_video(con.ok_or_else(|| WebError::bot_offline(l))?, url.trim(), notify, who, l)?;
				Ok(tr!(l, en: "Preparing the video…", fr: "Préparation de la vidéo…").into())
			}
			WebCmd::VideoControl { session, action } => {
				let admin = by.uid.is_none() || self.is_admin(by.uid.as_deref());
				self.video_action(
					con.ok_or_else(|| WebError::bot_offline(l))?,
					by.uid.as_deref(),
					admin,
					session.as_deref(),
					action,
					l,
				)
			}
			WebCmd::Ui(ui) => {
				let christmas = ui.christmas;
				self.apply_preferences(|c| c.ui = ui, l)?;
				Ok(if christmas { Answer::ChristmasOn } else { Answer::ChristmasOff }.text(l).into())
			}
			WebCmd::ApplyConfig(edit) => {
				let locked = self.cfg.env_locked.clone();
				let reconnect = self.apply_stored(|c| edit.apply(c, &locked), l)?;
				if reconnect {
					// The game does not survive the reconnection: the queue resumes first. The reason
					// is announced, so it uses the bot language (the new one if it just changed).
					let reason = Answer::ServerSettingsChanged.text(self.lang());
					let fx = self.blind.lock().abort(reason, Instant::now(), now_ms());
					self.blind_effects(con, fx, false);
					self.reconnect_requested = true;
					Ok(if self.cfg.is_configured() { Answer::Reconnecting } else { Answer::SettingsSaved }.text(l).into())
				} else {
					Ok(Answer::SettingsSaved.text(l).into())
				}
			}
			WebCmd::PlayTracks { id, name, mut tracks, mode, shuffle } => {
				if tracks.is_empty() {
					return Err(Answer::PlaylistEmpty.text(l).into());
				}
				if shuffle {
					use rand::seq::SliceRandom;
					tracks.shuffle(&mut rand::rng());
				}
				if mode == crate::web::PlayMode::Replace {
					self.player.stop();
					self.auto_paused = false;
				}
				let res = Resolved { tracks, collection: Some(name), truncated: false };
				let front = mode == crate::web::PlayMode::Next;
				Ok(match self.add_tracks(res, who, notify, Some(&id), front, l) {
					Some(msg) => crate::text::strip_bbcode(&msg),
					None => playback_started(l).into(),
				})
			}
			WebCmd::SaveQueue(name) => {
				let mut tracks: Vec<crate::resolve::TrackInfo> = self.player.current.iter().map(|t| t.info.clone()).collect();
				tracks.extend(self.player.queue.iter().map(|t| t.info.clone()));
				if tracks.is_empty() {
					return Err(Answer::QueueEmpty.text(l).into());
				}
				let res = Resolved { tracks, collection: None, truncated: false };
				// Open to everyone: the person who saves it is recorded as its author.
				let editor = editor_for(&by, &self.cfg.bot);
				let (p, _) = self.library.import("", Some(&name), res, &editor, l)?;
				Ok(playlist_saved(&p.name, p.count, l))
			}
			WebCmd::SetPasswordHash(hash) => {
				let mut layer = self.layer.clone();
				layer.dashboard_password_hash = Some(hash.clone());
				crate::settings::save(&self.settings_path, &layer).map_err(|e| password_not_saved(&e, l))?;
				self.layer = layer;
				if let Some(h) = &self.dashboard_hash {
					*h.write().unwrap() = hash;
				}
				Ok(Answer::PasswordChanged.text(l).into())
			}
			// Bot connected: handled separately in `session()` (deferred reply); here, offline.
			WebCmd::SendPrivate { .. } => Err(WebError::bot_offline(l)),
			WebCmd::BlindStart { settings, pool, key, name } => {
				if self.video.is_some() {
					return Err(tr!(l, en: "Stop the video stream first.", fr: "Arrête d'abord le live vidéo.").into());
				}
				let Some(con) = con else { return Err(WebError::bot_offline(l)) };
				if con.get_state().is_err() {
					return Err(WebError::bot_offline(l));
				}
				if self.listeners == Some(0) {
					return Err(WebError::channel_empty(l));
				}
				let wanted = settings.rounds;
				let launcher = Launcher { key, name };
				let (rounds, fx) = self.blind.lock().start(settings, pool, launcher, Instant::now(), now_ms(), l)?;
				// "Away" status: TeamSpeak would reject the audio.
				if self.away {
					self.set_away(con, false);
				}
				self.player.begin_blind();
				self.auto_paused = false;
				self.blind_effects(Some(con), fx, false);
				tracing::info!("Blind test started by \"{}\": {} round(s)", by.name, rounds);
				Ok(blind_started(rounds, wanted, l))
			}
			WebCmd::BlindSkip { key, name, round, phase } => {
				let actor = self.blind_actor(&by, key, name);
				let at = blind::SkipAt { round, phase };
				let (msg, fx) = self.blind.lock().skip(&actor, &at, Instant::now(), now_ms(), l)?;
				self.blind_effects(con, fx, false);
				Ok(msg)
			}
			WebCmd::BlindStop { key, name } => {
				let actor = self.blind_actor(&by, key, name);
				let fx = self.blind.lock().stop(&actor, Instant::now(), now_ms(), l)?;
				self.blind_effects(con, fx, false);
				tracing::info!("Blind test stopped by \"{}\"", by.name);
				Ok(Answer::GameStopped.text(l).into())
			}
		}
	}

	/// Updates the state shown by the dashboard.
	pub(super) fn publish(&self, con: Option<&Connection>) {
		// Game summary read before writing the Snapshot (never both locks at once).
		let brief = self.blind_brief();
		let view = |t: &crate::player::Track| TrackView {
			id: t.id,
			title: t.info.title.clone(),
			link: t.info.link.clone(),
			duration: t.info.duration,
			requested_by: t.requested_by.clone(),
			playlist: t.playlist.clone(),
		};
		let mut s = Snapshot {
			video: self.video.as_ref().map(|v| v.status()),
			video_enabled: self.cfg.video.enabled,
			video_failed: self.video_failure.is_some(),
			video_error: self.video_failure.map(video::Failure::code),
			version: env!("CARGO_PKG_VERSION"),
			current: self.player.current.as_ref().map(view),
			position: self.player.position(),
			paused: self.player.paused || self.video.is_some(),
			seeking: self.player.seeking(),
			auto_paused: self.auto_paused,
			away: self.away,
			volume: self.player.volume(),
			max_volume: self.player.max_volume(),
			loop_mode: loop_name(self.player.loop_mode),
			queue: self.player.queue.iter().take(300).map(view).collect(),
			queue_len: self.player.queue.len(),
			queue_duration: self.player.queue.iter().filter_map(|t| t.info.duration).sum(),
			idle: self.cfg.idle.clone(),
			youtube_blocked: resolve::youtube_blocked(),
			configured: self.cfg.is_configured(),
			public_messages: self.cfg.bot.public_messages,
			christmas: self.cfg.ui.christmas,
			lang: self.cfg.lang(),
			home_channel_id: self.home_channel.map_or(0, |c| c.0),
			..Default::default()
		};
		if let Some(state) = con.and_then(|c| c.get_state().ok()) {
			s.connected = true;
			s.server_name = state.server.name.clone();
			if let Some(me) = state.clients.get(&state.own_client) {
				s.bot_name = me.name.clone();
				s.channel_id = me.channel.0;
			}
			s.channels = channel_tree(state);
			s.clients = state
				.clients
				.values()
				.filter(|c| c.id != state.own_client)
				.filter(|c| !matches!(c.client_type, tsclientlib::ClientType::Query { .. }))
				.filter_map(|c| {
					Some(ClientInfo {
						clid: c.id.0,
						uid: B64.encode(&c.uid.as_ref()?.0),
						name: c.name.clone(),
						channel: c.channel.0,
					})
				})
				.collect();
			s.connected_at = self.connected_at;
			s.listeners = self.listeners;
			s.listening = self.listening.clone();
		}
		if self.player.is_blind() || brief.is_some() {
			mask_for_blind(&mut s, brief.as_ref(), &self.player, self.cfg.lang());
		}
		s.blindtest = brief;
		*self.snapshot.write().unwrap() = s;
	}
}

/// What re-checking a dashboard request reads from the bot's live state.
#[derive(Debug, Clone, Default)]
pub(super) struct Live {
	/// The bot's channel.
	pub(super) channel: u64,
	pub(super) channel_name: String,
	/// Channel of each of the requester's clients (an identity can be connected several times).
	pub(super) requester_channels: Vec<u64>,
}

/// Live state seen for requester `uid`; `None` if the bot cannot see itself.
fn live_view(state: &tsclientlib::data::Connection, uid: &str) -> Option<Live> {
	let me = state.clients.get(&state.own_client)?;
	Some(Live {
		channel: me.channel.0,
		channel_name: state.channels.get(&me.channel).map(|c| c.name.clone()).unwrap_or_default(),
		requester_channels: state
			.clients
			.values()
			.filter(|c| c.id != state.own_client)
			.filter(|c| c.uid.as_ref().is_some_and(|u| B64.encode(&u.0) == uid))
			.map(|c| c.channel.0)
			.collect(),
	})
}

/// Permissions for a dashboard command, re-checked by the bot: settings reserved to the
/// password and to the listed administrators (who cannot remove themselves from the list),
/// dashboard password reserved to the password, administrator right read from the current
/// configuration, channel rule, and `join` limited to the requester's channel. A password
/// session (`uid == None`) has every right.
pub(super) fn authorize(
	cmd: &WebCmd,
	by: &Requester,
	live: Option<&Live>,
	bot: &crate::config::BotConfig,
	l: Lang,
) -> std::result::Result<(), WebError> {
	let Some(uid) = by.uid.as_deref() else { return Ok(()) };
	if matches!(cmd, WebCmd::SetPasswordHash(_)) {
		return Err(WebError::forbidden(crate::access::msg_owner_only(l)));
	}
	if matches!(cmd, WebCmd::Settings(_) | WebCmd::Ui(_) | WebCmd::VideoSettings(_) | WebCmd::ApplyConfig(_))
		&& !crate::access::uid_can_configure(bot, uid)
	{
		return Err(crate::access::settings_refusal(bot, uid, l));
	}
	if let WebCmd::ApplyConfig(edit) = cmd {
		crate::access::check_keeps_self(uid, &edit.bot.admins, l)?;
	}
	let admin_only = matches!(
		cmd,
		WebCmd::Stop
			| WebCmd::Clear
			| WebCmd::Volume(_)
			| WebCmd::JoinChannel(_)
			| WebCmd::PlayTracks { mode: crate::web::PlayMode::Replace, .. }
	);
	if admin_only && !crate::access::uid_is_admin(bot, uid) {
		return Err(WebError::forbidden(crate::access::msg_admin_only(l)));
	}
	let channel_rule = matches!(
		cmd,
		WebCmd::VideoStart(_)
			| WebCmd::VideoControl { .. }
			| WebCmd::Add { .. }
			| WebCmd::Pause
			| WebCmd::Resume
			| WebCmd::Skip
			| WebCmd::Dislike { .. }
			| WebCmd::Seek { .. }
			| WebCmd::Stop
			| WebCmd::Clear
			| WebCmd::Shuffle
			| WebCmd::Loop(_)
			| WebCmd::Remove(_)
			| WebCmd::Move { .. }
			| WebCmd::Volume(_)
			| WebCmd::PlayTracks { .. }
			| WebCmd::BlindStart { .. }
			| WebCmd::BlindSkip { .. }
			| WebCmd::BlindStop { .. }
	);
	if channel_rule {
		require_channel(by, live, l)?;
	}
	if let WebCmd::JoinChannel(target) = cmd {
		let live = live.ok_or_else(|| WebError::bot_offline(l))?;
		if !live.requester_channels.contains(target) {
			return Err(WebError::forbidden(crate::access::msg_own_channel(l)));
		}
	}
	Ok(())
}

/// Refusal to seek within the current track, for the dashboard.
pub(super) fn seek_error(e: SeekError, l: Lang) -> WebError {
	match e {
		SeekError::Blind => WebError::blindtest_running(blind::msg_running(l)),
		SeekError::Idle => nothing_playing(l).into(),
		SeekError::Changed => WebError::track_changed(l),
		SeekError::Live => WebError::not_seekable(l),
	}
}

fn playback_started(l: Lang) -> &'static str {
	tr!(l, en: "Playback started.", fr: "Lecture lancée.")
}

fn nothing_playing(l: Lang) -> &'static str {
	tr!(l, en: "Nothing is playing.", fr: "Rien en cours de lecture.")
}

/// Fixed answers to dashboard requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
	Paused,
	Resumed,
	NothingToSkip,
	Stopped,
	TooFewToShuffle,
	Shuffled,
	RepeatChanged,
	NotInQueue,
	Reordered,
	NoSuchChannel,
	AlreadyThere,
	MoveRequested,
	SettingsSaved,
	Reconnecting,
	ChristmasOn,
	ChristmasOff,
	/// Reason given when the running game ends because of a reconnection (bot language).
	ServerSettingsChanged,
	PlaylistEmpty,
	QueueEmpty,
	PasswordChanged,
	GameStopped,
}

impl Answer {
	#[cfg(test)]
	const ALL: [Answer; 21] = [
		Answer::Paused,
		Answer::Resumed,
		Answer::NothingToSkip,
		Answer::Stopped,
		Answer::TooFewToShuffle,
		Answer::Shuffled,
		Answer::RepeatChanged,
		Answer::NotInQueue,
		Answer::Reordered,
		Answer::NoSuchChannel,
		Answer::AlreadyThere,
		Answer::MoveRequested,
		Answer::SettingsSaved,
		Answer::Reconnecting,
		Answer::ChristmasOn,
		Answer::ChristmasOff,
		Answer::ServerSettingsChanged,
		Answer::PlaylistEmpty,
		Answer::QueueEmpty,
		Answer::PasswordChanged,
		Answer::GameStopped,
	];

	fn text(self, l: Lang) -> &'static str {
		match self {
			Answer::Paused => tr!(l, en: "Paused.", fr: "En pause."),
			Answer::Resumed => tr!(l, en: "Playback resumed.", fr: "Lecture reprise."),
			Answer::NothingToSkip => tr!(l, en: "Nothing to skip.", fr: "Rien à passer."),
			Answer::Stopped => tr!(l, en: "Playback stopped and queue cleared.", fr: "Lecture arrêtée et file vidée."),
			Answer::TooFewToShuffle => tr!(l, en: "Not enough tracks to shuffle.", fr: "Pas assez de titres à mélanger."),
			Answer::Shuffled => tr!(l, en: "Queue shuffled.", fr: "File mélangée."),
			Answer::RepeatChanged => tr!(l, en: "Repeat changed.", fr: "Répétition modifiée."),
			Answer::NotInQueue => tr!(l, en: "This track is no longer in the queue.", fr: "Ce titre n'est plus dans la file."),
			Answer::Reordered => tr!(l, en: "Queue reordered.", fr: "File réorganisée."),
			Answer::NoSuchChannel => tr!(l, en: "This channel does not exist.", fr: "Ce canal n'existe pas."),
			Answer::AlreadyThere => tr!(l, en: "The bot is already in this channel.", fr: "Le bot est déjà dans ce canal."),
			Answer::MoveRequested => tr!(l, en: "Move requested.", fr: "Déplacement demandé."),
			Answer::SettingsSaved => tr!(l, en: "Settings saved.", fr: "Réglages enregistrés."),
			Answer::Reconnecting => tr!(l,
				en: "Settings saved. Reconnecting to the TeamSpeak server…",
				fr: "Réglages enregistrés. Reconnexion au serveur TeamSpeak…",
			),
			Answer::ChristmasOn => tr!(l, en: "Christmas theme on for everyone.", fr: "Thème de Noël activé pour tout le monde."),
			Answer::ChristmasOff => tr!(l, en: "Christmas theme off.", fr: "Thème de Noël désactivé."),
			Answer::ServerSettingsChanged => tr!(l, en: "Server settings changed.", fr: "Réglages du serveur modifiés."),
			Answer::PlaylistEmpty => tr!(l, en: "This playlist is empty.", fr: "Cette playlist est vide."),
			Answer::QueueEmpty => tr!(l, en: "The queue is empty.", fr: "La file d'attente est vide."),
			Answer::PasswordChanged => tr!(l, en: "Dashboard password changed.", fr: "Mot de passe du tableau de bord modifié."),
			Answer::GameStopped => tr!(l, en: "Game stopped.", fr: "Partie arrêtée."),
		}
	}
}

fn settings_not_saved(e: &str, l: Lang) -> String {
	tr!(l, en: format!("Settings not saved: {}", e), fr: format!("Réglages non enregistrés : {}", e))
}

fn password_not_saved(e: &str, l: Lang) -> String {
	tr!(l, en: format!("Password not saved: {}", e), fr: format!("Mot de passe non enregistré : {}", e))
}

fn skipped(title: &str, l: Lang) -> String {
	tr!(l, en: format!("Skipped: {}", title), fr: format!("Passé : {}", title))
}

fn removed(title: &str, l: Lang) -> String {
	tr!(l, en: format!("Removed: {}", title), fr: format!("Retiré : {}", title))
}

fn seeked(at: u64, l: Lang) -> String {
	tr!(l, en: format!("Playing from {}.", fmt_duration(at)), fr: format!("Lecture à {}.", fmt_duration(at)))
}

fn volume_set(v: u8, l: Lang) -> String {
	tr!(l, en: format!("Volume: {}%", v), fr: format!("Volume : {} %", v))
}

fn cannot_move(e: &str, l: Lang) -> String {
	tr!(l, en: format!("Cannot move: {}", e), fr: format!("Déplacement impossible : {}", e))
}

fn playlist_saved(name: &str, count: usize, l: Lang) -> String {
	tr!(l,
		en: format!("Playlist \"{}\" saved ({} {}).", name, count, l.plural(count as u64, "track", "tracks")),
		fr: format!("Playlist « {} » enregistrée ({} titres).", name, count),
	)
}

/// Queue cleared from the dashboard: `n` tracks removed.
fn tracks_removed(n: usize, l: Lang) -> String {
	tr!(l,
		en: format!("{} {} removed.", n, l.plural(n as u64, "track", "tracks")),
		fr: format!("{} titre(s) retiré(s).", n),
	)
}

/// Blind test started: `rounds` rounds (fewer than the `wanted` ones when tracks are missing).
fn blind_started(rounds: u32, wanted: u32, l: Lang) -> String {
	if rounds < wanted {
		tr!(l,
			en: format!("Only {} tracks available: the game will have {} rounds.", rounds, rounds),
			fr: format!("Seulement {} titres disponibles : la partie aura {} manches.", rounds, rounds),
		)
	} else {
		tr!(l,
			en: format!("Blind test started: {} rounds.", rounds),
			fr: format!("Blind test lancé : {} manches.", rounds),
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn answers_in_both_languages() {
		assert_eq!(Answer::Paused.text(Lang::Fr), "En pause.");
		assert_eq!(Answer::Reconnecting.text(Lang::Fr), "Réglages enregistrés. Reconnexion au serveur TeamSpeak…");
		assert_eq!(Answer::NotInQueue.text(Lang::En), "This track is no longer in the queue.");
		assert_eq!(tracks_removed(1, Lang::Fr), "1 titre(s) retiré(s).");
		assert_eq!(tracks_removed(1, Lang::En), "1 track removed.");
		assert_eq!(tracks_removed(0, Lang::En), "0 tracks removed.");
		assert_eq!(playlist_saved("Soirée", 12, Lang::Fr), "Playlist « Soirée » enregistrée (12 titres).");
		assert_eq!(playlist_saved("Party", 1, Lang::En), "Playlist \"Party\" saved (1 track).");
		assert_eq!(volume_set(40, Lang::Fr), "Volume : 40 %");
		assert_eq!(volume_set(40, Lang::En), "Volume: 40%");
		assert_eq!(seeked(75, Lang::Fr), "Lecture à 1:15.");
		assert_eq!(blind_started(3, 10, Lang::Fr), "Seulement 3 titres disponibles : la partie aura 3 manches.");
		assert_eq!(blind_started(10, 10, Lang::En), "Blind test started: 10 rounds.");
		assert_eq!(settings_not_saved("disk full", Lang::Fr), "Réglages non enregistrés : disk full");
	}

	/// Guard: every English answer of this module is plain English.
	#[test]
	fn english_answers() {
		use crate::i18n::tests::assert_english;
		let mut texts: Vec<String> = Answer::ALL.iter().map(|a| a.text(Lang::En).to_string()).collect();
		texts.extend([
			playback_started(Lang::En).to_string(),
			nothing_playing(Lang::En).to_string(),
			settings_not_saved("disk full", Lang::En),
			password_not_saved("disk full", Lang::En),
			skipped("Song", Lang::En),
			removed("Song", Lang::En),
			seeked(75, Lang::En),
			volume_set(40, Lang::En),
			cannot_move("timeout", Lang::En),
			playlist_saved("Party", 12, Lang::En),
			tracks_removed(3, Lang::En),
			blind_started(3, 10, Lang::En),
			blind_started(10, 10, Lang::En),
			seek_error(SeekError::Live, Lang::En).message,
		]);
		for t in &texts {
			assert_english(t);
		}
		// Every fixed answer differs between the languages (none was left untranslated).
		for a in Answer::ALL {
			assert_ne!(a.text(Lang::En), a.text(Lang::Fr), "{:?}", a);
		}
	}
}
