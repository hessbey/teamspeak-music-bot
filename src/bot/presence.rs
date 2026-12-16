//! Presence: channel tree, the bot's channel, idle and away handling, client mute detection.

use super::*;

/// What the server says about a person in the bot's channel, useful to know whether they hear
/// it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Listening {
	/// Speakers muted (sound muted).
	pub(super) output_muted: bool,
	/// Audio output disabled.
	pub(super) output_disabled: bool,
	/// Marked as away.
	pub(super) away: bool,
}

impl Listening {
	pub(super) fn of(c: &tsclientlib::data::Client) -> Self {
		Self { output_muted: c.output_muted, output_disabled: !c.output_hardware_enabled, away: c.away_message.is_some() }
	}

	/// Listening time only counts if the bot can speak and the person has sound on, without being
	/// away. A muted microphone changes nothing: one can listen without talking. A mute of the bot
	/// for that person only is detected separately (`reception`); lowering the bot's volume in
	/// their own client remains invisible.
	pub(super) fn hears(self, bot_can_speak: bool) -> bool {
		bot_can_speak && !self.output_muted && !self.output_disabled && !self.away
	}
}

impl Bot {
	pub(super) fn set_away(&mut self, con: &mut Connection, away: bool) {
		let p = &self.cfg.bot.command_prefix;
		let msg = tr!(self.lang(),
			en: format!("Idle — {}play to wake me up", p),
			fr: format!("Inactif — {}play pour me réveiller", p),
		);
		let cmd = match con.get_state() {
			Ok(state) => state.client_update().set_away(if away { Some(msg.as_str()) } else { None }),
			Err(_) => return,
		};
		if let Err(e) = cmd.send(con) {
			tracing::debug!("Away status not changed: {}", e);
			return;
		}
		self.away = away;
		self.away_changed = Instant::now();
	}

	/// The bot has just been summoned to another channel: the idle timer restarts from zero,
	/// otherwise a bot idle for a long time would immediately go back to its home channel.
	pub(super) fn summoned(&mut self) {
		self.returned_home = false;
		if self.idle_since.is_some() {
			self.idle_since = Some(Instant::now());
		}
	}

	/// Automatic behaviours, checked every second.
	pub(super) fn idle_check(&mut self, con: &mut Connection) {
		let now = Instant::now();
		let (listeners, my_channel, ask) = {
			let Ok(state) = con.get_state() else { return };
			let Some(me) = state.clients.get(&state.own_client) else { return };
			let present: Vec<&tsclientlib::data::Client> = state
				.clients
				.values()
				.filter(|c| c.id != me.id && c.channel == me.channel)
				.filter(|c| !matches!(c.client_type, tsclientlib::ClientType::Query { .. }))
				.collect();
			let n = present.len();
			self.listeners = Some(n as u32);
			// Listening time of each person (same name as the one recorded for requests).
			let can_speak = con.can_send_audio();
			let candidates: Vec<&tsclientlib::data::Client> =
				present.iter().copied().filter(|c| Listening::of(c).hears(can_speak)).collect();
			if let Some(id) = self.mute_watch.to_read(now) {
				self.mute_watch.read(connection_reading(state, id), now);
			}
			let online: Vec<ClientId> = state.clients.keys().copied().collect();
			let ids: Vec<ClientId> = candidates.iter().map(|c| c.id).collect();
			let ask = self.mute_watch.update(now, &online, &ids);
			// With their identity: a nickname change during a track does not make a new listener.
			let people: Vec<Who> = candidates
				.iter()
				.filter(|c| self.mute_watch.counts(c.id))
				.map(|c| Who::new(c.name.clone(), c.uid.as_ref().map(|u| B64.encode(&u.0))))
				.collect();
			self.listening = people.iter().map(|w| w.name.clone()).collect();
			self.player.note_listeners(people);
			let ask = ask.and_then(|id| state.clients.get(&id).map(|c| (id, c.connection_info().to_packet())));
			(n, me.channel, ask)
		};
		// Sound received by a listener (bot muted for them only): the answer is read on the next second.
		if let Some((id, cmd)) = ask {
			match cmd.send_with_result(con) {
				Ok(handle) => self.mute_watch.asked(handle, id, now),
				Err(e) => tracing::debug!("Connection info not requested: {}", e),
			}
		}
		if let Some(w) = self.mute_watch.take_warning() {
			tracing::warn!("{}", w);
		}

		let channel_empty = listeners == 0;
		if channel_empty && !self.alone {
			self.alone = true;
			self.alone_since = Some(now);
		} else if !channel_empty && self.alone {
			self.alone = false;
			self.alone_since = None;
			self.alone_override = false;
			if self.auto_paused {
				self.auto_paused = false;
				self.player.set_paused(false);
				tracing::info!("Someone came back to the channel: resuming playback");
			}
		}

		// 1. Pause when the channel is empty (during a blind test, the game handles the empty channel).
		if self.cfg.idle.pause_when_alone
			&& channel_empty
			&& !self.alone_override
			&& !self.player.is_blind()
			&& self.player.current.is_some()
			&& !self.player.paused
		{
			self.player.set_paused(true);
			self.auto_paused = true;
			tracing::info!("Channel empty: playback paused");
		}

		// 2. Stop if the channel stays empty for too long.
		let minutes = |m: u64| Duration::from_secs(m * 60);
		if self.cfg.idle.stop_when_alone_minutes > 0
			&& channel_empty
			&& !self.player.is_blind()
			&& (self.player.current.is_some() || !self.player.queue.is_empty())
			&& self.alone_since.is_some_and(|t| t.elapsed() >= minutes(self.cfg.idle.stop_when_alone_minutes))
		{
			self.player.stop();
			self.auto_paused = false;
			tracing::info!("Channel empty for {} min: playback stopped, queue cleared", self.cfg.idle.stop_when_alone_minutes);
		}

		// Since when the bot has been playing nothing.
		if self.player.is_active() || self.video.is_some() {
			self.idle_since = None;
			self.returned_home = false;
		} else if self.idle_since.is_none() {
			self.idle_since = Some(now);
		}
		let idle_for = self.idle_since.map(|t| t.elapsed());

		// 3. Return to the home channel.
		if self.cfg.idle.return_home_minutes > 0
			&& !self.returned_home
			&& idle_for.is_some_and(|d| d >= minutes(self.cfg.idle.return_home_minutes))
		{
			self.returned_home = true;
			if let Some(home) = self.home_channel {
				if home != my_channel {
					let cmd = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client).map(|me| me.client_move(home)));
					if let Some(cmd) = cmd {
						tracing::info!("Idle for {} min: returning to the home channel", self.cfg.idle.return_home_minutes);
						let _ = cmd.send(con);
					}
				}
			}
		}

		// 4. "Away" status.
		if self.cfg.idle.away_minutes > 0 && !self.away && idle_for.is_some_and(|d| d >= minutes(self.cfg.idle.away_minutes)) {
			self.set_away(con, true);
		} else if self.away && self.cfg.idle.away_minutes == 0 {
			self.set_away(con, false);
		}
	}
}

/// Channels in TeamSpeak display order, with their depth and the users present.
pub(super) fn channel_tree(state: &tsclientlib::data::Connection) -> Vec<ChannelView> {
	let mut children: HashMap<u64, Vec<&tsclientlib::data::Channel>> = HashMap::new();
	for c in state.channels.values() {
		children.entry(c.parent.0).or_default().push(c);
	}
	let mut users: HashMap<u64, Vec<String>> = HashMap::new();
	for c in state.clients.values() {
		if !matches!(c.client_type, tsclientlib::ClientType::Query { .. }) {
			users.entry(c.channel.0).or_default().push(c.name.clone());
		}
	}
	for list in users.values_mut() {
		list.sort_by_key(|n| n.to_lowercase());
	}

	// `order` = id of the channel placed right above (0 = first).
	fn ordered<'a>(list: &[&'a tsclientlib::data::Channel]) -> Vec<&'a tsclientlib::data::Channel> {
		let mut out: Vec<&tsclientlib::data::Channel> = Vec::with_capacity(list.len());
		let mut prev = 0u64;
		while out.len() < list.len() {
			match list.iter().find(|c| c.order.0 == prev && !out.iter().any(|o| o.id == c.id)) {
				Some(c) => {
					prev = c.id.0;
					out.push(c);
				}
				None => break,
			}
		}
		let mut rest: Vec<_> = list.iter().filter(|c| !out.iter().any(|o| o.id == c.id)).copied().collect();
		rest.sort_by_key(|c| c.name.to_lowercase());
		out.extend(rest);
		out
	}

	fn walk(
		parent: u64,
		depth: usize,
		children: &HashMap<u64, Vec<&tsclientlib::data::Channel>>,
		users: &HashMap<u64, Vec<String>>,
		out: &mut Vec<ChannelView>,
	) {
		if depth > 20 {
			return;
		}
		if let Some(list) = children.get(&parent) {
			for c in ordered(list) {
				out.push(ChannelView {
					id: c.id.0,
					name: c.name.clone(),
					depth,
					users: users.get(&c.id.0).cloned().unwrap_or_default(),
				});
				walk(c.id.0, depth + 1, children, users, out);
			}
		}
	}

	let mut out = Vec::new();
	walk(0, 0, &children, &users, &mut out);
	out
}

/// Client `from` is in the same channel as the bot.
pub(super) fn in_bot_channel(state: &tsclientlib::data::Connection, from: ClientId) -> bool {
	match (state.clients.get(&from), state.clients.get(&state.own_client)) {
		(Some(user), Some(me)) => user.channel == me.channel,
		_ => false,
	}
}

/// Name of the channel the bot is in.
pub(super) fn bot_channel_name(state: &tsclientlib::data::Connection) -> String {
	state
		.clients
		.get(&state.own_client)
		.and_then(|me| state.channels.get(&me.channel))
		.map(|c| c.name.clone())
		.unwrap_or_default()
}

/// Channel rule for a dashboard request: at least one client of this identity must be in the
/// bot's channel. A password session (`uid == None`) is exempt.
pub(super) fn require_channel(by: &Requester, live: Option<&Live>, l: Lang) -> std::result::Result<(), WebError> {
	if by.uid.is_none() {
		return Ok(());
	}
	let live = live.ok_or_else(|| WebError::bot_offline(l))?;
	if live.requester_channels.contains(&live.channel) {
		Ok(())
	} else {
		Err(WebError::not_in_channel(&live.channel_name, l))
	}
}

/// Refusal of a connection info request (`getconnectioninfo`).
pub(super) fn connection_refusal(e: tsclientlib::CommandError) -> crate::reception::Refusal {
	use tsclientlib::TsError;
	crate::reception::Refusal {
		error: e.error.to_string(),
		permission: matches!(e.error, TsError::PermissionsClientInsufficient),
		missing: e.missing_permission.map(|p| p.0),
		gone: matches!(e.error, TsError::ClientInvalidId),
	}
}

/// Counters received for the queried person (`getconnectioninfo`).
fn connection_reading(state: &tsclientlib::data::Connection, id: ClientId) -> crate::reception::Reading {
	use crate::reception::Reading;
	match state.clients.get(&id) {
		Some(c) => {
			let data = c.connection_data.as_ref();
			Reading::Data(
				data.and_then(|d| d.packets_received_speech),
				data.and_then(|d| d.connected_time).map(|t| t.whole_milliseconds()),
			)
		}
		None => Reading::Gone,
	}
}

/// UIDs of the people present in the bot's channel.
pub(super) fn uids_in_bot_channel(con: &Connection) -> HashSet<String> {
	let Ok(state) = con.get_state() else { return HashSet::new() };
	let Some(me) = state.clients.get(&state.own_client) else { return HashSet::new() };
	state
		.clients
		.values()
		.filter(|c| c.id != me.id && c.channel == me.channel)
		.filter_map(|c| c.uid.as_ref().map(|u| B64.encode(&u.0)))
		.collect()
}
