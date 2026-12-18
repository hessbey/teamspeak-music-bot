//! Chat commands: aliases, access rules and the command handlers.

use super::*;

/// Minimum delay between two "heavy" commands from the same user.
const HEAVY_COOLDOWN: Duration = Duration::from_secs(4);

/// Aliases of each command: a single list, used both to recognise the command and for access
/// control (a new alias cannot escape the rules).
pub(super) const CMD_PLAY: &[&str] = &["play", "p", "joue", "jouer", "add"];
pub(super) const CMD_LIVE: &[&str] = &["live"];
pub(super) const CMD_PLAYBACK: &[&str] = &["livepause", "liveresume", "liveseek"];
pub(super) const CMD_LIVESTOP: &[&str] = &["livestop"];
pub(super) const CMD_PLAYNEXT: &[&str] = &["playnext", "pn", "next-up", "ensuite"];
pub(super) const CMD_SKIP: &[&str] = &["skip", "s", "next", "n", "suivant", "passer"];
/// Takes the current track out of the saved playlist it was played from, and skips it.
pub(super) const CMD_DISLIKE: &[&str] = &["dislike", "nope", "jaimepas", "beurk"];
pub(super) const CMD_PAUSE: &[&str] = &["pause"];
pub(super) const CMD_RESUME: &[&str] = &["resume", "reprendre", "continue", "unpause", "r"];
pub(super) const CMD_SHUFFLE: &[&str] = &["shuffle", "melange", "mélange", "mix"];
pub(super) const CMD_REMOVE: &[&str] = &["remove", "rm", "retirer", "supprimer", "del"];
pub(super) const CMD_LOOP: &[&str] = &["loop", "repeat", "boucle", "repeter", "répéter"];
pub(super) const CMD_PLAYLIST: &[&str] = &["playlist", "lp", "charger"];
pub(super) const CMD_STOP: &[&str] = &["stop", "arret", "arrêt"];
pub(super) const CMD_CLEAR: &[&str] = &["clear", "vider"];
pub(super) const CMD_VOLUME: &[&str] = &["volume", "vol", "v"];
pub(super) const CMD_JOIN: &[&str] = &["join", "viens", "come", "summon"];
pub(super) const CMD_IMPORT: &[&str] = &["import", "importer"];
/// Dashboard login code (private message only).
pub(super) const CMD_LOGIN: &[&str] = &["login", "connexion", "code"];
// Read-only: does not change what the others hear.
pub(super) const CMD_NP: &[&str] = &["np", "now", "nowplaying", "encours", "song"];
pub(super) const CMD_QUEUE: &[&str] = &["queue", "q", "list", "liste", "file"];
pub(super) const CMD_LYRICS: &[&str] = &["lyrics", "lyric", "paroles", "ly"];
pub(super) const CMD_PLAYLISTS: &[&str] = &["playlists", "bibliotheque", "bibliothèque", "lib"];
pub(super) const CMD_STATS: &[&str] = &["stats", "statistiques", "stat"];
pub(super) const CMD_UID: &[&str] = &["uid", "whoami", "id"];
pub(super) const CMD_HELP: &[&str] = &["help", "aide", "h", "commands", "commandes", "?"];

/// Commands reserved to the bot administrators.
pub(super) const ADMIN_CMDS: &[&[&str]] = &[CMD_STOP, CMD_CLEAR, CMD_VOLUME, CMD_JOIN];
/// Commands that act on the music: the sender must be in the bot's channel.
const CHANNEL_CMDS: &[&[&str]] = &[
	CMD_LIVE,
	CMD_LIVESTOP,
	CMD_PLAYBACK,
	CMD_PLAY,
	CMD_PLAYNEXT,
	CMD_SKIP,
	CMD_DISLIKE,
	CMD_PAUSE,
	CMD_RESUME,
	CMD_STOP,
	CMD_CLEAR,
	CMD_SHUFFLE,
	CMD_REMOVE,
	CMD_LOOP,
	CMD_PLAYLIST,
	CMD_VOLUME,
];
/// Expensive commands (network, large messages), rate-limited per user.
pub(super) const HEAVY_CMDS: &[&[&str]] = &[CMD_LYRICS, CMD_STATS, CMD_QUEUE, CMD_HELP, CMD_PLAYLISTS, CMD_IMPORT, CMD_LIVE];

/// The command belongs to one of these alias lists.
pub(super) fn is_cmd(lists: &[&[&str]], cmd: &str) -> bool {
	lists.iter().any(|aliases| aliases.contains(&cmd))
}

/// The command acts on the music: its sender must be in the bot's channel. `!volume` without
/// an argument only shows the volume.
pub fn channel_rule_applies(cmd: &str, args: &str) -> bool {
	is_cmd(CHANNEL_CMDS, cmd) && !(CMD_VOLUME.contains(&cmd) && args.trim().is_empty())
}

/// Refusal of a music command typed outside the bot's channel (`channel`: name of the bot's channel).
pub(super) fn channel_refusal(channel: &str, is_admin: bool, prefix: &str, l: Lang) -> String {
	let head = tr!(l,
		en: format!("[color=red]You must be in my channel \"{}\" to control the music.[/color]", escape(channel)),
		fr: format!("[color=red]Tu dois être dans mon canal « {} » pour contrôler la musique.[/color]", escape(channel)),
	);
	match (is_admin, l) {
		(true, Lang::En) => format!("{} Type {}join to bring me to yours.", head, prefix),
		(true, Lang::Fr) => format!("{} Tape {}join pour me faire venir dans le tien.", head, prefix),
		(false, Lang::En) => format!("{} Join it in TeamSpeak.", head),
		(false, Lang::Fr) => format!("{} Rejoins-le dans TeamSpeak.", head),
	}
}

/// "Nothing is playing." (chat replies).
pub(super) fn msg_nothing_playing(l: Lang) -> &'static str {
	tr!(l, en: "Nothing is playing.", fr: "Rien en cours de lecture.")
}

/// Playback resumed by `!resume` (or `!play` without an argument).
pub(super) fn msg_resumed(l: Lang) -> &'static str {
	tr!(l, en: "▶ Playback resumed.", fr: "▶ Lecture reprise.")
}

/// Refusal of a command reserved to the bot administrators.
pub(super) fn msg_admin_command(l: Lang) -> &'static str {
	tr!(l,
		en: "[color=red]This command is reserved for the bot administrators.[/color]",
		fr: "[color=red]Cette commande est réservée aux administrateurs du bot.[/color]",
	)
}

/// The bot could not move to another channel (`e`: TeamSpeak's error).
pub(super) fn move_failed(e: impl std::fmt::Display, l: Lang) -> String {
	tr!(l,
		en: format!("[color=red]Could not move:[/color] {}", e),
		fr: format!("[color=red]Déplacement impossible :[/color] {}", e),
	)
}

/// Failure of a track request (link resolution, full queue...): `e` is already in `l`.
pub(super) fn request_failed(e: &str, l: Lang) -> String {
	tr!(l, en: format!("[color=red]Error:[/color] {}", e), fr: format!("[color=red]Erreur :[/color] {}", e))
}

/// Reply to `!playlists`: the saved playlists (name, track count, source), at most 25.
pub(super) fn playlists_text(list: &[crate::library::Summary], prefix: &str, l: Lang) -> String {
	if list.is_empty() {
		return tr!(l,
			en: format!("No saved playlists. Import one with {}import <link> or from the dashboard.", prefix),
			fr: format!(
				"Aucune playlist enregistrée. Importe-en une avec {}import <lien> ou depuis le tableau de bord.",
				prefix
			),
		);
	}
	let mut m = tr!(l,
		en: format!("[b]Saved playlists[/b] ({}playlist <number> to play one):", prefix),
		fr: format!("[b]Playlists enregistrées[/b] ({}playlist <numéro> pour la jouer) :", prefix),
	);
	for (i, p) in list.iter().take(25).enumerate() {
		let name = escape(&p.name);
		m.push_str(&tr!(l,
			en: format!(
				"\n{}. {} — {} {} ({})",
				i + 1,
				name,
				p.count,
				l.plural(p.count as u64, "track", "tracks"),
				source_label_en(&p.source)
			),
			fr: format!("\n{}. {} — {} titre(s) ({})", i + 1, name, p.count, p.source),
		));
	}
	if list.len() > 25 {
		m.push_str(&tr!(l,
			en: format!("\n… and {} more.", list.len() - 25),
			fr: format!("\n… et {} autre(s).", list.len() - 25),
		));
	}
	m
}

/// English label of a playlist source id (`library::source_of`, "file" for a saved queue). The
/// ids are stored data and the French listing prints them as they are.
fn source_label_en(id: &str) -> &str {
	match id {
		"youtube" => "YouTube",
		"spotify" => "Spotify",
		"apple" => "Apple Music",
		"soundcloud" => "SoundCloud",
		"file" => "queue",
		"autre" => "other",
		other => other,
	}
}

/// Reads the argument of `!loop`, in English or French. `None`: unknown word.
pub(super) fn parse_loop_arg(arg: &str) -> Option<LoopMode> {
	match arg.to_lowercase().as_str() {
		"off" | "none" | "non" | "aucun" | "0" => Some(LoopMode::Off),
		"track" | "titre" | "one" | "song" | "1" | "on" => Some(LoopMode::Track),
		"queue" | "file" | "all" | "tout" | "playlist" => Some(LoopMode::Queue),
		_ => None,
	}
}

/// The last word of `!playlist <n> [shuffle]` asks for the tracks in random order (English or
/// French word).
pub(super) fn is_shuffle_flag(word: &str) -> bool {
	["shuffle", "random", "melange", "mélange", "aleatoire", "aléatoire"].contains(&word.to_lowercase().as_str())
}

/// Confirmation of a repeat mode change.
pub(super) fn loop_set(mode: LoopMode, l: Lang) -> &'static str {
	match (mode, l) {
		(LoopMode::Off, Lang::En) => "Repeat off.",
		(LoopMode::Off, Lang::Fr) => "Répétition désactivée.",
		(LoopMode::Track, Lang::En) => "🔂 Repeating the current track.",
		(LoopMode::Track, Lang::Fr) => "🔂 Répétition du titre en cours.",
		(LoopMode::Queue, Lang::En) => "🔁 Repeating the whole queue.",
		(LoopMode::Queue, Lang::Fr) => "🔁 Répétition de toute la file.",
	}
}

impl Bot {
	/// Adds the resolved tracks (`playlist`: id of the saved playlist they come from). Returns the
	/// confirmation message in `l` (the bot language for a chat command, the request language for
	/// the dashboard), or `None` if a single track started immediately (already announced by the
	/// player).
	pub(super) fn add_tracks(
		&mut self,
		res: Resolved,
		requester: impl Into<Who>,
		notify: Option<Notify>,
		playlist: Option<&str>,
		front: bool,
		l: Lang,
	) -> Option<String> {
		let requester: Who = requester.into();
		let room = self.cfg.bot.max_queue.saturating_sub(self.player.len());
		if room == 0 {
			return Some(
				tr!(l, en: "[color=red]The queue is full.[/color]", fr: "[color=red]La file d'attente est pleine.[/color]")
					.into(),
			);
		}
		let total = res.tracks.len();
		let in_part = res.read_in_part(self.cfg.bot.max_playlist);
		let mut tracks = res.tracks;
		let queue_full = tracks.len() > room;
		tracks.truncate(room);
		if tracks.is_empty() {
			return Some(
				tr!(l, en: "[color=red]No playable track found.[/color]", fr: "[color=red]Aucun titre lisible trouvé.[/color]")
					.into(),
			);
		}

		if tracks.len() == 1 && res.collection.is_none() {
			if let Some(info) = tracks.pop() {
				let title = escape(&info.title);
				return match self.player.enqueue(info, &requester, notify, playlist, front) {
					Enqueued::Playing => None,
					Enqueued::Queued(pos) => Some(tr!(l,
						en: format!("[b]Added[/b] (position {}): {}", pos, title),
						fr: format!("[b]Ajouté[/b] (position {}) : {}", pos, title),
					)),
					Enqueued::Stashed(pos) => Some(tr!(l,
						en: format!("[b]Added to the queue[/b] (position {}): playback will resume after the blind test.", pos),
						fr: format!("[b]Ajouté à la file[/b] (position {}) : la lecture reprendra après le blind test.", pos),
					)),
				};
			}
		}

		let n = tracks.len();
		// Player stopped: the queue is empty, appending keeps the right order (otherwise the last
		// track would start first).
		if front && !self.player.is_idle() {
			for info in tracks.into_iter().rev() {
				self.player.enqueue(info, &requester, notify.clone(), playlist, true);
			}
		} else {
			for info in tracks {
				self.player.enqueue(info, &requester, notify.clone(), playlist, false);
			}
		}
		let tracks_word = l.plural(n as u64, "track", "tracks");
		let mut msg = match &res.collection {
			Some(c) => tr!(l,
				en: format!("[b]{} {} added[/b] from \"{}\".", n, tracks_word, escape(c)),
				fr: format!("[b]{} titre(s) ajouté(s)[/b] depuis « {} ».", n, escape(c)),
			),
			None => tr!(l,
				en: format!("[b]{} {} added.[/b]", n, tracks_word),
				fr: format!("[b]{} titre(s) ajouté(s).[/b]", n),
			),
		};
		if in_part {
			msg.push_str(tr!(l,
				en: " Incomplete list: only part of the tracks could be read.",
				fr: " Liste incomplète : seule une partie des titres a pu être lue.",
			));
		} else if res.truncated {
			msg.push_str(&tr!(l,
				en: format!(" (limited to {} tracks)", self.cfg.bot.max_playlist),
				fr: format!(" (limité à {} titres)", self.cfg.bot.max_playlist),
			));
		}
		if self.player.is_blind() {
			msg.push_str(tr!(l,
				en: " Playback will resume after the blind test.",
				fr: " La lecture reprendra après le blind test.",
			));
		}
		if queue_full {
			let skipped = total - n;
			msg.push_str(&tr!(l,
				en: format!(" Queue full: {} {} skipped.", skipped, l.plural(skipped as u64, "track", "tracks")),
				fr: format!(" File pleine : {} titre(s) ignoré(s).", skipped),
			));
		}
		Some(msg)
	}

	/// `!login` (`!connexion`): dashboard login code, by private message only.
	fn cmd_login(
		&mut self,
		con: &mut Connection,
		reply: ReplyTo,
		private: bool,
		from: ClientId,
		from_name: &str,
		from_uid: Option<&str>,
	) {
		let p = self.cfg.bot.command_prefix.clone();
		let l = self.lang();
		if !private {
			let msg = tr!(l,
				en: format!("Send me {}login in a private message.", p),
				fr: format!("Envoie-moi {}connexion en message privé.", p),
			);
			self.say(con, reply, &msg);
			return;
		}
		let Some(uid) = from_uid else {
			let msg = tr!(l,
				en: "Unknown UID: cannot create a login code.",
				fr: "UID inconnu : impossible de créer un code de connexion.",
			);
			self.say(con, reply, msg);
			return;
		};
		let issued = self.login.lock().issue_ts(uid, from_name, Instant::now());
		let msg = match issued {
			Ok(code) => {
				tracing::info!("Dashboard login code sent to \"{}\" ({}connexion)", from_name, p);
				login_code_text(&code, from_name, l)
			}
			Err(TsRefusal::Wait(d)) => {
				let wait = login::wait_text(d, l);
				tr!(l,
					en: format!("Wait {} before asking for a new code.", wait),
					fr: format!("Attends {} avant de redemander un code.", wait),
				)
			}
			Err(TsRefusal::Busy) => tr!(l,
				en: "Too many requests right now, try again in a few minutes.",
				fr: "Trop de demandes en ce moment, réessaie dans quelques minutes.",
			)
			.to_string(),
		};
		self.say_private(con, from.0, Some(uid), &msg);
	}

	pub(super) fn is_admin(&self, uid: Option<&str>) -> bool {
		match uid {
			Some(u) => crate::access::uid_is_admin(&self.cfg.bot, u),
			None => self.cfg.bot.admins.is_empty(),
		}
	}

	/// Music command coming from somewhere other than the bot's channel: refused with a message.
	/// Returns `true` if the command is refused. A message in the channel chat necessarily comes
	/// from someone in it; server chat and private messages are checked.
	fn refuse_outside_channel(
		&mut self,
		con: &mut Connection,
		target: &MessageTarget,
		reply: ReplyTo,
		from: ClientId,
		is_admin: bool,
	) -> bool {
		if matches!(target, MessageTarget::Channel) {
			return false;
		}
		let channel = match con.get_state() {
			Ok(state) if in_bot_channel(state, from) => return false,
			Ok(state) => bot_channel_name(state),
			Err(_) => String::new(),
		};
		let msg = channel_refusal(&channel, is_admin, &self.cfg.bot.command_prefix, self.lang());
		self.say(con, reply, &msg);
		true
	}

	pub(super) fn on_message(
		&mut self,
		con: &mut Connection,
		target: MessageTarget,
		from: ClientId,
		from_name: &str,
		from_uid: Option<String>,
		message: &str,
	) {
		let own = con.get_state().map(|s| s.own_client).ok();
		if Some(from) == own {
			return;
		}
		let reply = match target {
			MessageTarget::Channel => ReplyTo::Channel,
			MessageTarget::Server if self.cfg.bot.listen_server_chat => ReplyTo::Server,
			MessageTarget::Server => return,
			MessageTarget::Client(_) | MessageTarget::Poke(_) => ReplyTo::Client(from),
		};
		let private = matches!(reply, ReplyTo::Client(_));
		// Public messages disabled: reply privately to whoever typed the command.
		let reply = if self.cfg.bot.public_messages { reply } else { ReplyTo::Client(from) };

		let text = message.trim();
		let cfg = self.cfg.clone();
		let prefix = cfg.bot.command_prefix.as_str();
		let body = if let Some(rest) = text.strip_prefix(prefix) {
			rest
		} else if private {
			// In a private message, the prefix is optional; a bare link starts playback.
			let cleaned = clean_input(text);
			if resolve::is_url(&cleaned) || cleaned.starts_with("spotify:") {
				if let Some(msg) = self.blind_reply(CMD_PLAY[0]) {
					self.say(con, reply, &msg);
					return;
				}
				let is_admin = self.is_admin(from_uid.as_deref());
				if self.refuse_outside_channel(con, &target, reply, from, is_admin) {
					return;
				}
				let notify = Some(Notify { clid: from.0, uid: from_uid.clone() });
				self.cmd_play(reply, Who::new(from_name, from_uid.clone()), notify, &cleaned, false);
				return;
			}
			text
		} else {
			return;
		};

		let mut parts = body.trim().splitn(2, char::is_whitespace);
		let cmd = parts.next().unwrap_or("").to_lowercase();
		let args = clean_input(parts.next().unwrap_or(""));
		tracing::info!("Command from {}: {} {}", from_name, cmd, args);

		let is_admin = self.is_admin(from_uid.as_deref());
		let l = self.lang();
		if is_cmd(ADMIN_CMDS, &cmd) && !is_admin {
			self.say(con, reply, msg_admin_command(l));
			return;
		}
		// Blind test: music is controlled from the dashboard, and nothing may reveal the excerpt.
		if let Some(msg) = self.blind_reply(&cmd) {
			self.say(con, reply, &msg);
			return;
		}
		// Acting on the music from another channel would bother those listening to it.
		if channel_rule_applies(&cmd, &args) && self.refuse_outside_channel(con, &target, reply, from, is_admin) {
			return;
		}
		// Client to notify privately if playback of a requested track fails.
		let notify = Some(Notify { clid: from.0, uid: from_uid.clone() });
		// Who the statistics record: the nickname, and the identity that outlives it.
		let who = Who::new(from_name, from_uid.clone());
		if is_cmd(HEAVY_CMDS, &cmd) {
			let now = Instant::now();
			if self.cooldowns.get(&from).is_some_and(|t| now.duration_since(*t) < HEAVY_COOLDOWN) {
				tracing::debug!("Command \"{}\" from {} ignored (too soon)", cmd, from_name);
				return;
			}
			self.cooldowns.insert(from, now);
			if self.cooldowns.len() > 500 {
				self.cooldowns.retain(|_, t| now.duration_since(*t) < HEAVY_COOLDOWN);
			}
		}

		match cmd.as_str() {
			c if CMD_LIVE.contains(&c) => self.cmd_live(con, reply, from, &args, who),
			c if CMD_LIVESTOP.contains(&c) || CMD_PLAYBACK.contains(&c) => {
				use crate::web::VideoAction;
				let action = match c {
					"livestop" => VideoAction::Stop,
					"livepause" => VideoAction::Pause,
					"liveresume" => VideoAction::Resume,
					_ => match video::parse_seek(args.trim()) {
						Some(action) => action,
						None => {
							self.say(con, reply, &format!("{prefix}liveseek 1:30 / +10 / -10"));
							return;
						}
					},
				};
				let msg = self.video_action(con, from_uid.as_deref(), is_admin, None, action, l).unwrap_or_else(|e| e.message);
				self.say(con, reply, &msg);
			}
			c if CMD_PLAY.contains(&c) => {
				if args.is_empty() {
					if self.player.paused {
						self.set_paused(false);
						self.say(con, reply, msg_resumed(l));
					} else {
						let msg = tr!(l,
							en: format!("Usage: {}play <YouTube/Spotify/… link or search>", prefix),
							fr: format!("Utilisation : {}play <lien YouTube/Spotify/… ou recherche>", prefix),
						);
						self.say(con, reply, &msg);
					}
				} else {
					self.cmd_play(reply, who, notify, &args, false);
				}
			}
			c if CMD_PLAYNEXT.contains(&c) => {
				if args.is_empty() {
					let msg = tr!(l,
						en: format!("Usage: {}playnext <link or search>", prefix),
						fr: format!("Utilisation : {}playnext <lien ou recherche>", prefix),
					);
					self.say(con, reply, &msg);
				} else {
					self.cmd_play(reply, who, notify, &args, true);
				}
			}
			c if CMD_SKIP.contains(&c) => {
				let count = args.parse::<usize>().unwrap_or(1).max(1);
				if self.player.is_idle() {
					self.say(con, reply, tr!(l, en: "Nothing to skip.", fr: "Rien à passer."));
				} else if count > 1 && !is_admin {
					// Skipping several tracks amounts to clearing the queue: reserved to administrators.
					let msg = tr!(l,
						en: "[color=red]Skipping several tracks is reserved for the bot administrators.[/color]",
						fr: "[color=red]Sauter plusieurs titres est réservé aux administrateurs du bot.[/color]",
					);
					self.say(con, reply, msg);
				} else {
					self.player.drop_next(count - 1);
					if let Some(t) = self.player.skip(who) {
						let title = escape(&t.info.title);
						let msg = tr!(l, en: format!("⏭ Skipped: {}", title), fr: format!("⏭ Passé : {}", title));
						self.say(con, reply, &msg);
						if self.player.is_idle() {
							self.say(con, reply, tr!(l, en: "End of the queue.", fr: "La file d'attente est terminée."));
						}
					}
				}
			}
			c if CMD_DISLIKE.contains(&c) => {
				// Same rights as editing the playlist: its author or a bot administrator.
				let by = crate::library::Editor { uid: from_uid.clone(), name: from_name.to_string(), admin: is_admin };
				let r = self.dislike_current(&by, None, l);
				self.say(con, reply, &dislike_chat(&r, prefix, self.cfg.dashboard.enabled, l));
				if r.is_ok() && self.player.is_idle() {
					self.say(con, reply, tr!(l, en: "End of the queue.", fr: "La file d'attente est terminée."));
				}
			}
			c if CMD_PAUSE.contains(&c) => {
				if self.player.is_idle() {
					self.say(con, reply, msg_nothing_playing(l));
				} else {
					self.set_paused(true);
					let msg = tr!(l,
						en: format!("⏸ Paused. {}resume to continue.", prefix),
						fr: format!("⏸ En pause. {}resume pour reprendre.", prefix),
					);
					self.say(con, reply, &msg);
				}
			}
			c if CMD_RESUME.contains(&c) => {
				if self.player.paused {
					self.set_paused(false);
					self.say(con, reply, msg_resumed(l));
				} else {
					self.say(con, reply, tr!(l, en: "Playback is not paused.", fr: "La lecture n'est pas en pause."));
				}
			}
			c if CMD_STOP.contains(&c) => {
				self.player.stop();
				let msg = tr!(l,
					en: "⏹ Playback stopped and queue cleared.",
					fr: "⏹ Lecture arrêtée et file d'attente vidée.",
				);
				self.say(con, reply, msg);
			}
			c if CMD_CLEAR.contains(&c) => {
				let n = self.player.clear_queue();
				let msg = tr!(l,
					en: format!("Queue cleared ({} {} removed).", n, l.plural(n as u64, "track", "tracks")),
					fr: format!("File d'attente vidée ({} titre(s) retiré(s)).", n),
				);
				self.say(con, reply, &msg);
			}
			c if CMD_QUEUE.contains(&c) => {
				let text = self.player.queue_text(15);
				self.say(con, reply, &text);
			}
			c if CMD_NP.contains(&c) => {
				let text = self.now_playing_text();
				self.say(con, reply, &text);
			}
			c if CMD_SHUFFLE.contains(&c) => {
				if self.player.queue.len() < 2 {
					self.say(con, reply, tr!(l, en: "Not enough tracks to shuffle.", fr: "Pas assez de titres à mélanger."));
				} else {
					self.player.shuffle();
					self.say(con, reply, tr!(l, en: "🔀 Queue shuffled.", fr: "🔀 File d'attente mélangée."));
				}
			}
			c if CMD_REMOVE.contains(&c) => {
				let msg = match args.parse::<usize>() {
					Ok(pos) => match self.player.remove(pos) {
						Some(t) => {
							let title = escape(&t.info.title);
							tr!(l, en: format!("Removed: {}", title), fr: format!("Retiré : {}", title))
						}
						None => tr!(l, en: "Invalid number (see !queue).", fr: "Numéro invalide (voir !queue).").to_string(),
					},
					Err(_) => tr!(l,
						en: format!("Usage: {}remove <position in the queue>", prefix),
						fr: format!("Utilisation : {}remove <numéro dans la file>", prefix),
					),
				};
				self.say(con, reply, &msg);
			}
			c if CMD_LOOP.contains(&c) => {
				let mode = if args.is_empty() {
					match self.player.loop_mode {
						LoopMode::Off => LoopMode::Track,
						LoopMode::Track => LoopMode::Queue,
						LoopMode::Queue => LoopMode::Off,
					}
				} else if let Some(mode) = parse_loop_arg(&args) {
					mode
				} else {
					let msg = tr!(l,
						en: format!("Usage: {}loop [off|track|queue]", prefix),
						fr: format!("Utilisation : {}loop [off|titre|file]", prefix),
					);
					self.say(con, reply, &msg);
					return;
				};
				self.player.set_loop(mode);
				self.say(con, reply, loop_set(mode, l));
			}
			c if CMD_VOLUME.contains(&c) => {
				if args.is_empty() {
					let v = self.player.volume();
					let msg = tr!(l, en: format!("🔊 Volume: {}%", v), fr: format!("🔊 Volume : {} %", v));
					self.say(con, reply, &msg);
				} else {
					let cur = i32::from(self.player.volume());
					let a = args.trim_end_matches('%').trim();
					let parsed = if let Some(d) = a.strip_prefix('+') {
						d.parse::<i32>().map(|d| cur + d)
					} else if let Some(d) = a.strip_prefix('-') {
						d.parse::<i32>().map(|d| cur - d)
					} else {
						a.parse::<i32>()
					};
					match parsed {
						Ok(v) => {
							let v = self.player.set_volume(v.clamp(0, 100) as u8);
							self.save_settings();
							let msg = tr!(l, en: format!("🔊 Volume set to {}%", v), fr: format!("🔊 Volume réglé à {} %", v));
							self.say(con, reply, &msg);
						}
						Err(_) => {
							let max = self.player.max_volume();
							let msg = tr!(l,
								en: format!("Usage: {}volume <0-{}> (or +10 / -10)", prefix, max),
								fr: format!("Utilisation : {}volume <0-{}> (ou +10 / -10)", prefix, max),
							);
							self.say(con, reply, &msg);
						}
					}
				}
			}
			c if CMD_JOIN.contains(&c) => self.cmd_join(con, reply, from),
			c if CMD_LYRICS.contains(&c) => self.cmd_lyrics(con, reply, from, from_name, &args),
			c if CMD_PLAYLISTS.contains(&c) => {
				let msg = playlists_text(&self.library.list(), prefix, l);
				self.say(con, reply, &msg);
			}
			c if CMD_PLAYLIST.contains(&c) => {
				let mut words: Vec<&str> = args.split_whitespace().collect();
				let shuffle = words.last().is_some_and(|w| is_shuffle_flag(w));
				if shuffle {
					words.pop();
				}
				let query = words.join(" ");
				if query.is_empty() {
					let msg = tr!(l,
						en: format!("Usage: {}playlist <number or name> [shuffle] (list: {}playlists)", prefix, prefix),
						fr: format!("Utilisation : {}playlist <numéro ou nom> [mélange] (liste : {}playlists)", prefix, prefix),
					);
					self.say(con, reply, &msg);
				} else if let Some(p) = self.library.find(&query) {
					let mut tracks = p.tracks.clone();
					if shuffle {
						use rand::seq::SliceRandom;
						tracks.shuffle(&mut rand::rng());
					}
					let res = Resolved { tracks, collection: Some(p.name.clone()), truncated: false };
					if let Some(msg) = self.add_tracks(res, who, notify, Some(&p.id), false, l) {
						self.say(con, reply, &msg);
					}
				} else {
					let query = escape(&query);
					let msg = tr!(l,
						en: format!("No playlist matches \"{}\" ({}playlists for the list).", query, prefix),
						fr: format!("Aucune playlist ne correspond à « {} » ({}playlists pour la liste).", query, prefix),
					);
					self.say(con, reply, &msg);
				}
			}
			c if CMD_IMPORT.contains(&c) => {
				let urls: Vec<String> = args.split_whitespace().map(str::to_string).collect();
				let locked = {
					let blind = self.blind.lock();
					urls.iter().any(|u| blind.uses_source(&crate::library::canonical_url(u)))
				};
				// Anyone can add playlists, from any channel; only administrators and the person who added
				// an existing playlist can update it. Members go through the same slot as on the dashboard:
				// one member import at a time.
				let by = crate::library::Editor { uid: from_uid.clone(), name: from_name.to_string(), admin: is_admin };
				if urls.is_empty() {
					let msg = tr!(l,
						en: format!("Usage: {}import <playlist link> [more links…]", prefix),
						fr: format!("Utilisation : {}import <lien de playlist> [autres liens…]", prefix),
					);
					self.say(con, reply, &msg);
				} else if locked {
					self.say(con, reply, blind::msg_import_locked(l));
				} else if let Err(e) = crate::library::check_link_count(&by, urls.len(), l) {
					self.say(con, reply, &e);
				} else {
					match crate::library::import_guard(&self.library, &by, l) {
						Err(msg) => {
							self.say(con, reply, msg);
						}
						Ok(ticket) => {
							self.say(con, reply, tr!(l, en: "Importing…", fr: "Import en cours…"));
							let cfg = self.cfg.clone();
							let http = self.http.clone();
							let lib = self.library.clone();
							let tx = self.internal_tx.clone();
							tokio::spawn(async move {
								let results = crate::library::import_urls(&urls, None, &cfg, &http, &lib, &by, l).await;
								drop(ticket);
								let _ = tx.send(Internal::Say { to: reply, text: crate::library::import_message(&results, l) });
							});
						}
					}
				}
			}
			c if CMD_STATS.contains(&c) => {
				// The summary is written in the bot language: a cached one in another language (the
				// language changed in the meantime) is computed again.
				let cached = self
					.stats_cache
					.lock()
					.unwrap()
					.as_ref()
					.filter(|(t, cl, _)| t.elapsed() < Duration::from_secs(60) && *cl == l)
					.map(|(_, _, s)| s.clone());
				if let Some(text) = cached {
					self.say(con, reply, &text);
				} else if !self.stats_busy.swap(true, std::sync::atomic::Ordering::SeqCst) {
					let history = self.history.clone();
					let people = self.people.clone();
					let tx = self.internal_tx.clone();
					let cache = self.stats_cache.clone();
					let busy = self.stats_busy.clone();
					let prefix = prefix.to_string();
					tokio::spawn(async move {
						let text = tokio::task::spawn_blocking(move || {
							let v = crate::stats::compute(&history.load(), &people.directory(), crate::library::now(), 30);
							crate::stats::chat_summary(&v, &prefix, l)
						})
						.await
						.unwrap_or_else(|_| tr!(l, en: "Statistics unavailable.", fr: "Statistiques indisponibles.").into());
						*cache.lock().unwrap() = Some((Instant::now(), l, text.clone()));
						busy.store(false, std::sync::atomic::Ordering::SeqCst);
						let _ = tx.send(Internal::Say { to: reply, text });
					});
				}
			}
			c if CMD_LOGIN.contains(&c) => self.cmd_login(con, reply, private, from, from_name, from_uid.as_deref()),
			c if CMD_UID.contains(&c) => {
				let msg = match &from_uid {
					Some(u) => tr!(l,
						en: format!(
							"Your TeamSpeak identifier: [b]{}[/b] (add it in Settings › Chat and commands › Administrators to become a bot administrator)",
							u
						),
						fr: format!(
							"Ton identifiant TeamSpeak : [b]{}[/b] (à ajouter dans Réglages › Chat et commandes › Administrateurs du tableau de bord pour être administrateur du bot)",
							u
						),
					),
					None => tr!(l, en: "Unknown UID.", fr: "UID inconnu.").to_string(),
				};
				self.say(con, reply, &msg);
			}
			c if CMD_HELP.contains(&c) => {
				let text = help_text(prefix, l);
				self.say(con, reply, &text);
			}
			_ => {
				if !private || !cmd.is_empty() {
					let msg = tr!(l,
						en: format!("Unknown command. Type {}help for the list of commands.", prefix),
						fr: format!("Commande inconnue. Tape {}aide pour la liste des commandes.", prefix),
					);
					self.say(con, reply, &msg);
				}
			}
		}
	}

	fn cmd_play(&mut self, reply: ReplyTo, requester: Who, notify: Option<Notify>, input: &str, front: bool) {
		if self.player.len() + self.pending >= self.cfg.bot.max_queue {
			let _ = self.internal_tx.send(Internal::Resolved {
				reply,
				requester,
				notify,
				front,
				result: Err(tr!(self.lang(), en: "the queue is full.", fr: "la file d'attente est pleine.").into()),
			});
			self.pending += 1;
			return;
		}
		self.pending += 1;
		let cfg = self.cfg.clone();
		let http = self.http.clone();
		let tx = self.internal_tx.clone();
		let input = input.to_string();
		let l = self.lang();
		tokio::spawn(async move {
			let result = resolve::resolve_to_play(&input, &cfg, &http, l).await;
			let _ = tx.send(Internal::Resolved { reply, requester, notify, front, result });
		});
	}

	fn cmd_lyrics(&mut self, con: &mut Connection, reply: ReplyTo, from: ClientId, from_name: &str, args: &str) {
		let (query, duration) = if !args.is_empty() {
			(args.to_string(), None)
		} else if let Some(t) = &self.player.current {
			(t.info.title.clone(), t.info.duration)
		} else {
			let p = self.cfg.bot.command_prefix.clone();
			let msg = tr!(self.lang(),
				en: format!("Nothing is playing. Usage: {}lyrics [artist - title]", p),
				fr: format!("Rien en cours de lecture. Utilisation : {}lyrics [artiste - titre]", p),
			);
			self.say(con, reply, &msg);
			return;
		};
		// Lyrics are long: sent privately so as not to flood the channel.
		if reply != ReplyTo::Client(from) {
			let (what, who) = (escape(&query), escape(from_name));
			let msg = tr!(self.lang(),
				en: format!("📜 Lyrics for \"{}\" sent privately to {}.", what, who),
				fr: format!("📜 Paroles de « {} » envoyées en privé à {}.", what, who),
			);
			self.say(con, reply, &msg);
		}
		let to = ReplyTo::Client(from);
		let http = self.http.clone();
		let tx = self.internal_tx.clone();
		let l = self.lang();
		tokio::spawn(async move {
			let result = crate::lyrics::find(&query, duration, &http, l).await;
			let _ = tx.send(Internal::Lyrics { to, query, result });
		});
	}

	fn cmd_join(&mut self, con: &mut Connection, reply: ReplyTo, from: ClientId) {
		let (cmd, target) = {
			let Ok(state) = con.get_state() else { return };
			let Some(user) = state.clients.get(&from) else {
				self.say(con, reply, tr!(self.lang(), en: "I cannot find your channel.", fr: "Je ne trouve pas ton canal."));
				return;
			};
			let Some(me) = state.clients.get(&state.own_client) else { return };
			if me.channel == user.channel {
				self.say(con, reply, tr!(self.lang(), en: "I am already in your channel.", fr: "Je suis déjà dans ton canal."));
				return;
			}
			let target: ChannelId = user.channel;
			(me.client_move(target), target)
		};
		match cmd.send_with_result(con) {
			Ok(handle) => {
				tracing::info!("Moving to channel {:?}", target);
				self.summoned();
				self.pending_cmds.insert(handle, (reply, PendingCmd::Move));
			}
			Err(e) => {
				let msg = move_failed(e, self.lang());
				self.say(con, reply, &msg);
			}
		}
	}

	pub(super) fn now_playing_text(&self) -> String {
		let l = self.lang();
		match &self.player.current {
			None => msg_nothing_playing(l).into(),
			Some(t) => {
				let pos = fmt_duration(self.player.position());
				let progress = match t.info.duration {
					Some(d) => format!("{} / {}", pos, fmt_duration(d)),
					None => pos,
				};
				let state = crate::player::state_label(self.player.paused, l);
				let title = match &t.info.link {
					Some(link) => format!("[URL={}]{}[/URL]", crate::text::escape_url(link), escape(&t.info.title)),
					None => escape(&t.info.title),
				};
				let by = escape(crate::i18n::shown_name(&t.requested_by, l));
				let waiting = self.player.queue.len();
				tr!(l,
					en: format!(
						"[b]{}:[/b] {} — {} — requested by {} — {} {} queued",
						state,
						title,
						progress,
						by,
						waiting,
						l.plural(waiting as u64, "track", "tracks")
					),
					fr: format!(
						"[b]{} :[/b] {} — {} — demandé par {} — {} titre(s) en attente",
						state, title, progress, by, waiting
					),
				)
			}
		}
	}
}

pub(super) fn loop_name(mode: LoopMode) -> &'static str {
	match mode {
		LoopMode::Off => "off",
		LoopMode::Track => "track",
		LoopMode::Queue => "queue",
	}
}

/// Private message carrying a dashboard login code (`name`: nickname to type with it).
pub(super) fn login_code_text(code: &str, name: &str, l: Lang) -> String {
	let name = escape(name);
	tr!(l,
		en: format!(
			"[b]Dashboard login code: {}[/b]\n\
			 On the login page, choose \"I got a code with !login\", type your nickname \"{}\" then this code. \
			 Valid for 5 minutes.",
			code, name
		),
		fr: format!(
			"[b]Code de connexion au tableau de bord : {}[/b]\n\
			 Sur la page de connexion, choisis « J'ai reçu un code par !connexion », tape ton pseudo « {} » puis \
			 ce code. Valable 5 minutes.",
			code, name
		),
	)
}

/// Reply to `!help`. English shows the English spelling of each command (`!login`), French
/// keeps its own (`!connexion`); every alias works in both languages.
pub(super) fn help_text(p: &str, l: Lang) -> String {
	match l {
		Lang::En => format!(
			"[b]Music bot commands[/b]\n\
			 {p}play <link or search> — play / add to the queue (YouTube, Spotify, SoundCloud…)\n\
			 {p}playnext <link or search> — add to the front of the queue\n\
			 {p}live <YouTube, Twitch, Kick or TikTok link> / {p}livestop — TS6 video (optional)\n\
			 {p}livepause / {p}liveresume / {p}liveseek <1:30 | +10 | -10>\n\
			 {p}skip [n] — skip to the next track (or skip n tracks)\n\
			 {p}dislike — remove the current track from its saved playlist and skip it\n\
			 {p}pause / {p}resume — pause / resume\n\
			 {p}stop — stop and clear the queue\n\
			 {p}queue — show the queue\n\
			 {p}np — current track\n\
			 {p}volume [0-100|+10|-10] — show / set the volume\n\
			 {p}shuffle — shuffle the queue\n\
			 {p}remove <n> — remove track n from the queue\n\
			 {p}clear — clear the queue (keeps the current track)\n\
			 {p}loop [off|track|queue] — repeat\n\
			 {p}join — the bot comes to your channel\n\
			 {p}lyrics [artist - title] — lyrics of the current track (or another one), privately\n\
			 {p}playlists — saved playlists; {p}playlist <n> [shuffle] — play one\n\
			 {p}import <link> — import a YouTube, Spotify or Apple Music playlist\n\
			 {p}stats — listening statistics\n\
			 {p}login — get a dashboard login code privately\n\
			 {p}uid — show your identifier (for the administrator list)\n\
			 To control the music, you must be in the bot's channel.\n\
			 Blind test: on the dashboard, \"Blind test\" page.\n\
			 Tip: in a private message, just paste a link.",
			p = p
		),
		Lang::Fr => help_text_fr(p),
	}
}

fn help_text_fr(p: &str) -> String {
	format!(
		"[b]Commandes du bot musique[/b]\n\
		 {p}play <lien ou recherche> — joue / ajoute à la file (YouTube, Spotify, SoundCloud…)\n\
		 {p}playnext <lien ou recherche> — ajoute en tête de file\n\
		 {p}live <lien YouTube, Twitch, Kick ou TikTok> / {p}livestop — vidéo TS6 (option)\n\
		 {p}livepause / {p}liveresume / {p}liveseek <1:30 | +10 | -10>\n\
			 {p}skip [n] — passe au titre suivant (ou saute n titres)\n\
		 {p}jaimepas — retire le titre en cours de sa playlist enregistrée et le passe\n\
		 {p}pause / {p}resume — met en pause / reprend\n\
		 {p}stop — arrête et vide la file\n\
		 {p}queue — affiche la file d'attente\n\
		 {p}np — titre en cours\n\
		 {p}volume [0-100|+10|-10] — affiche / règle le volume\n\
		 {p}shuffle — mélange la file\n\
		 {p}remove <n> — retire le titre n de la file\n\
		 {p}clear — vide la file (garde le titre en cours)\n\
		 {p}loop [off|titre|file] — répétition\n\
		 {p}join — le bot vient dans ton canal\n\
		 {p}lyrics [artiste - titre] — paroles du titre en cours (ou d'un autre), en privé\n\
		 {p}playlists — playlists enregistrées ; {p}playlist <n> [mélange] — en jouer une\n\
		 {p}import <lien> — importe une playlist YouTube, Spotify ou Apple Music\n\
		 {p}stats — statistiques d'écoute\n\
		 {p}connexion — reçois en privé un code de connexion au tableau de bord\n\
		 {p}uid — affiche ton identifiant (pour la liste des administrateurs)\n\
		 Pour contrôler la musique, il faut être dans le canal du bot.\n\
		 Blind test : sur le tableau de bord, page « Blind test ».\n\
		 Astuce : en message privé, colle simplement un lien.",
		p = p
	)
}
