//! Outgoing chat messages: send queue, rate limit and private message confirmation.

use super::*;

/// TeamSpeak limit for a text message.
const MAX_MESSAGE_LEN: usize = 1000;

/// Message waiting to be sent.
pub(super) struct Outgoing {
	pub(super) to: ReplyTo,
	pub(super) text: String,
	/// Private message: UID the recipient must still have at send time (a client id can be
	/// reassigned to someone else in the meantime).
	pub(super) expect_uid: Option<String>,
}

/// Time allowed for TeamSpeak to confirm that a login code was sent.
const PRIVATE_TIMEOUT: Duration = Duration::from_secs(3);

/// Maximum size of the send queue (in total, and per recipient).
const MAX_OUTBOX: usize = 60;
const MAX_OUTBOX_PER_TARGET: usize = 12;

/// Messages that can be sent in a row, then one message every `MESSAGE_INTERVAL` seconds.
pub(super) const MESSAGE_BURST: f32 = 4.0;
const MESSAGE_INTERVAL: f32 = 1.2;

/// Chat notice when YouTube starts rejecting the server (bot detection), with or without the
/// SoundCloud fallback.
pub(super) fn youtube_blocked_notice(soundcloud_fallback: bool, l: Lang) -> &'static str {
	match (soundcloud_fallback, l) {
		(true, Lang::En) => {
			"[color=orange]YouTube is rejecting this server[/color] (bot detection): for the next 30 minutes, \
			 tracks are searched and played through SoundCloud."
		}
		(true, Lang::Fr) => {
			"[color=orange]YouTube refuse ce serveur[/color] (détection de bot) : pendant les 30 prochaines \
			 minutes, les titres sont cherchés et joués via SoundCloud."
		}
		(false, Lang::En) => {
			"[color=orange]YouTube is rejecting this server's IP address[/color] (bot detection). Fix: send \
			 YouTube traffic through a home connection (tools.proxy option, see the README)."
		}
		(false, Lang::Fr) => {
			"[color=orange]YouTube refuse l'adresse IP de ce serveur[/color] (détection de bot). Solution : \
			 faire passer YouTube par une connexion « maison » (option tools.proxy, voir le README)."
		}
	}
}

impl Bot {
	pub(super) fn log_channel(&mut self, con: &Connection) {
		let Ok(state) = con.get_state() else { return };
		self.home_channel = state.clients.get(&state.own_client).map(|c| c.channel);
		let channel = state
			.clients
			.get(&state.own_client)
			.and_then(|c| state.channels.get(&c.channel))
			.map(|c| c.name.clone())
			.unwrap_or_default();
		tracing::info!("The bot is in channel \"{}\"", channel);
		let wanted = self.cfg.server.channel.rsplit('/').next().unwrap_or("").trim();
		if !wanted.is_empty() && !channel.eq_ignore_ascii_case(wanted) {
			tracing::warn!("Could not join channel \"{}\" (wrong name or password? permissions?)", self.cfg.server.channel);
		}
	}

	pub(super) fn flush_announcements(&mut self, con: &mut Connection) {
		self.flush_history();
		if resolve::take_block_announcement() {
			let msg = youtube_blocked_notice(self.cfg.tools.soundcloud_fallback, self.lang());
			if self.cfg.bot.public_messages {
				self.say(con, ReplyTo::Channel, msg);
			} else if let Some(n) = self.player.current.as_ref().and_then(|t| t.notify.clone()) {
				self.say_private(con, n.clid, n.uid.as_deref(), msg);
			} else {
				tracing::warn!("YouTube is rejecting this server's IP address (bot detection)");
			}
		}
		let list = std::mem::take(&mut self.player.announcements);
		for a in list {
			match a {
				Announcement::NowPlaying(m) => {
					if self.cfg.bot.announce_tracks {
						self.say(con, ReplyTo::Channel, &m);
					}
				}
				Announcement::Error { msg, notify } => {
					if self.cfg.bot.public_messages {
						self.say(con, ReplyTo::Channel, &msg);
					} else if let Some(n) = notify {
						self.say_private(con, n.clid, n.uid.as_deref(), &msg);
					}
				}
			}
		}
	}

	/// Queues a message for sending. `false`: message refused (public messages disabled, queue
	/// full). A private message will only go to whoever has this client id right now.
	pub(super) fn say(&mut self, con: &mut Connection, to: ReplyTo, text: &str) -> bool {
		let expect_uid = match to {
			ReplyTo::Client(id) => client_uid(con, id),
			_ => None,
		};
		self.enqueue_message(con, to, text, expect_uid)
	}

	/// Private message to client `clid`, only sent if it still has `uid` (otherwise the UID it has
	/// now).
	pub(super) fn say_private(&mut self, con: &mut Connection, clid: u16, uid: Option<&str>, text: &str) -> bool {
		let id = ClientId(clid);
		let expect_uid = uid.map(str::to_string).or_else(|| client_uid(con, id));
		self.enqueue_message(con, ReplyTo::Client(id), text, expect_uid)
	}

	fn enqueue_message(&mut self, con: &mut Connection, to: ReplyTo, text: &str, expect_uid: Option<String>) -> bool {
		// Public messages disabled: nothing in the channel or server chat.
		if !self.cfg.bot.public_messages && matches!(to, ReplyTo::Channel | ReplyTo::Server) {
			tracing::debug!("Public message not sent (public messages disabled): {}", text);
			return false;
		}
		// Bounded send queue: a user spamming commands does not block everybody.
		let pending_for_target = self.outbox.iter().filter(|o| o.to == to).count();
		if self.outbox.len() >= MAX_OUTBOX || pending_for_target >= MAX_OUTBOX_PER_TARGET {
			tracing::warn!("Send queue full: message dropped ({:?})", to);
			return false;
		}
		for part in split_message(text, MAX_MESSAGE_LEN) {
			self.outbox.push_back(Outgoing { to, text: part, expect_uid: expect_uid.clone() });
		}
		self.flush_outbox(con);
		true
	}

	/// Private message to every client of this identity.
	pub(super) fn tell_uid(&mut self, con: &mut Connection, uid: &str, text: &str) {
		let clids: Vec<u16> = match con.get_state() {
			Ok(state) => state
				.clients
				.values()
				.filter(|c| c.id != state.own_client)
				.filter(|c| c.uid.as_ref().is_some_and(|u| B64.encode(&u.0) == uid))
				.map(|c| c.id.0)
				.collect(),
			Err(_) => return,
		};
		for clid in clids {
			self.say_private(con, clid, Some(uid), text);
		}
	}

	/// Sends a private message (login code) right away, bypassing the send queue: the recipient
	/// must still have `uid`, and the dashboard gets the answer once TeamSpeak has confirmed the
	/// sending (or after 3 s). `l`: language of the dashboard request, for the answer.
	pub(super) fn send_private(&mut self, con: &mut Connection, clid: u16, uid: &str, text: &str, tx: WebReply, l: Lang) {
		let id = ClientId(clid);
		let cmd = match con.get_state() {
			Err(_) => {
				let _ = tx.send(Err(WebError::bot_offline(l)));
				return;
			}
			Ok(state) => {
				let current = state.clients.get(&id).and_then(|c| c.uid.as_ref()).map(|u| B64.encode(&u.0));
				if current.as_deref() != Some(uid) {
					let _ = tx.send(Err(recipient_gone(l)));
					return;
				}
				state.send_message(MessageTarget::Client(id), text)
			}
		};
		// The message counts towards the anti-flood limit: subsequent regular messages wait accordingly.
		self.refill_tokens();
		self.send_tokens = (self.send_tokens - 1.0).max(-2.0);
		match cmd.send_with_result(con) {
			Ok(handle) => {
				self.pending_private.insert(handle, (tx, Instant::now(), l));
			}
			Err(e) => {
				let _ = tx.send(Err(send_failed(e, l)));
			}
		}
	}

	/// Answers "failure" for codes whose sending was not confirmed in time (`all`: for all of
	/// them, the session is lost).
	pub(super) fn expire_private(&mut self, all: bool) {
		let now = Instant::now();
		let (late, waiting): (HashMap<_, _>, HashMap<_, _>) = std::mem::take(&mut self.pending_private)
			.into_iter()
			.partition(|(_, (_, at, _))| all || now.duration_since(*at) > PRIVATE_TIMEOUT);
		self.pending_private = waiting;
		for (_, (tx, _, l)) in late {
			let _ = tx.send(Err(private_unconfirmed(l)));
		}
	}

	fn refill_tokens(&mut self) {
		let now = Instant::now();
		let elapsed = now.duration_since(self.last_refill).as_secs_f32();
		self.last_refill = now;
		self.send_tokens = (self.send_tokens + elapsed / MESSAGE_INTERVAL).min(MESSAGE_BURST);
	}

	/// Sends pending messages, without exceeding the rate allowed by the anti-flood protection.
	pub(super) fn flush_outbox(&mut self, con: &mut Connection) {
		self.refill_tokens();
		while self.send_tokens >= 1.0 {
			let Some(out) = self.outbox.front() else { break };
			if !self.cfg.bot.public_messages && matches!(out.to, ReplyTo::Channel | ReplyTo::Server) {
				self.outbox.pop_front();
				continue;
			}
			let cmd = match con.get_state() {
				Ok(state) => {
					let same_person = match (out.to, &out.expect_uid) {
						(ReplyTo::Client(id), Some(uid)) => {
							state.clients.get(&id).and_then(|c| c.uid.as_ref()).is_some_and(|u| B64.encode(&u.0) == *uid)
						}
						_ => true,
					};
					if same_person {
						Some(state.send_message(out.to.target(), &out.text))
					} else {
						None
					}
				}
				Err(_) => return, // not connected: retry later
			};
			let Some(cmd) = cmd else {
				if let Some(out) = self.outbox.pop_front() {
					tracing::debug!("Private message dropped: client {:?} is no longer the same person", out.to);
				}
				continue;
			};
			self.outbox.pop_front();
			self.send_tokens -= 1.0;
			if let Err(e) = cmd.send(con) {
				tracing::debug!("Message not sent: {}", e);
			}
		}
	}
}
