//! Chat commands: aliases, access rules and the command handlers.

use super::*;

/// Minimum delay between two "heavy" commands from the same user.
const HEAVY_COOLDOWN: Duration = Duration::from_secs(4);

/// Aliases of each command: a single list, used both to recognise the command and for access
/// control (a new alias cannot escape the rules).
pub(super) const CMD_PLAY: &[&str] = &["play", "p", "joue", "jouer", "add"];
pub(super) const CMD_PLAYNEXT: &[&str] = &["playnext", "pn", "next-up", "ensuite"];
pub(super) const CMD_SKIP: &[&str] = &["skip", "s", "next", "n", "suivant", "passer"];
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
pub(super) const CMD_LOGIN: &[&str] = &["connexion", "login", "code"];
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
	CMD_PLAY,
	CMD_PLAYNEXT,
	CMD_SKIP,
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
pub(super) const HEAVY_CMDS: &[&[&str]] = &[CMD_LYRICS, CMD_STATS, CMD_QUEUE, CMD_HELP, CMD_PLAYLISTS, CMD_IMPORT];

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
pub(super) fn channel_refusal(channel: &str, is_admin: bool, prefix: &str) -> String {
	let head = format!("[color=red]Tu dois être dans mon canal « {} » pour contrôler la musique.[/color]", escape(channel));
	if is_admin {
		format!("{} Tape {}join pour me faire venir dans le tien.", head, prefix)
	} else {
		format!("{} Rejoins-le dans TeamSpeak.", head)
	}
}

impl Bot {
	/// Adds the resolved tracks. Returns the confirmation message in `l` (the bot language for a
	/// chat command, the request language for the dashboard), or `None` if a single track started
	/// immediately (already announced by the player).
	pub(super) fn add_tracks(
		&mut self,
		res: Resolved,
		requester: &str,
		notify: Option<Notify>,
		front: bool,
		l: Lang,
	) -> Option<String> {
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
				return match self.player.enqueue(info, requester, notify, front) {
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
				self.player.enqueue(info, requester, notify.clone(), true);
			}
		} else {
			for info in tracks {
				self.player.enqueue(info, requester, notify.clone(), false);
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

	/// `!connexion`: dashboard login code, by private message only.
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
		if !private {
			self.say(con, reply, &format!("Envoie-moi {}connexion en message privé.", p));
			return;
		}
		let Some(uid) = from_uid else {
			self.say(con, reply, "UID inconnu : impossible de créer un code de connexion.");
			return;
		};
		let issued = self.login.lock().issue_ts(uid, from_name, Instant::now());
		let msg = match issued {
			Ok(code) => {
				tracing::info!("Dashboard login code sent to \"{}\" ({}connexion)", from_name, p);
				format!(
					"[b]Code de connexion au tableau de bord : {}[/b]\n\
					 Sur la page de connexion, choisis « J'ai reçu un code par !connexion », tape ton pseudo « {} » puis \
					 ce code. Valable 5 minutes.",
					code,
					escape(from_name)
				)
			}
			Err(TsRefusal::Wait(d)) => format!("Attends {} avant de redemander un code.", login::wait_text(d)),
			Err(TsRefusal::Busy) => "Trop de demandes en ce moment, réessaie dans quelques minutes.".to_string(),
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
		let msg = channel_refusal(&channel, is_admin, &self.cfg.bot.command_prefix);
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
				self.cmd_play(reply, from_name, notify, &cleaned, false);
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
		if is_cmd(ADMIN_CMDS, &cmd) && !is_admin {
			self.say(con, reply, "[color=red]Cette commande est réservée aux administrateurs du bot.[/color]");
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
			c if CMD_PLAY.contains(&c) => {
				if args.is_empty() {
					if self.player.paused {
						self.set_paused(false);
						self.say(con, reply, "▶ Lecture reprise.");
					} else {
						self.say(con, reply, &format!("Utilisation : {}play <lien YouTube/Spotify/… ou recherche>", prefix));
					}
				} else {
					self.cmd_play(reply, from_name, notify, &args, false);
				}
			}
			c if CMD_PLAYNEXT.contains(&c) => {
				if args.is_empty() {
					self.say(con, reply, &format!("Utilisation : {}playnext <lien ou recherche>", prefix));
				} else {
					self.cmd_play(reply, from_name, notify, &args, true);
				}
			}
			c if CMD_SKIP.contains(&c) => {
				let count = args.parse::<usize>().unwrap_or(1).max(1);
				if self.player.is_idle() {
					self.say(con, reply, "Rien à passer.");
				} else if count > 1 && !is_admin {
					// Skipping several tracks amounts to clearing the queue: reserved to administrators.
					self.say(con, reply, "[color=red]Sauter plusieurs titres est réservé aux administrateurs du bot.[/color]");
				} else {
					self.player.drop_next(count - 1);
					if let Some(t) = self.player.skip(from_name) {
						let msg = format!("⏭ Passé : {}", escape(&t.info.title));
						self.say(con, reply, &msg);
						if self.player.is_idle() {
							self.say(con, reply, "La file d'attente est terminée.");
						}
					}
				}
			}
			c if CMD_PAUSE.contains(&c) => {
				if self.player.is_idle() {
					self.say(con, reply, "Rien en cours de lecture.");
				} else {
					self.set_paused(true);
					self.say(con, reply, &format!("⏸ En pause. {}resume pour reprendre.", prefix));
				}
			}
			c if CMD_RESUME.contains(&c) => {
				if self.player.paused {
					self.set_paused(false);
					self.say(con, reply, "▶ Lecture reprise.");
				} else {
					self.say(con, reply, "La lecture n'est pas en pause.");
				}
			}
			c if CMD_STOP.contains(&c) => {
				self.player.stop();
				self.say(con, reply, "⏹ Lecture arrêtée et file d'attente vidée.");
			}
			c if CMD_CLEAR.contains(&c) => {
				let n = self.player.clear_queue();
				self.say(con, reply, &format!("File d'attente vidée ({} titre(s) retiré(s)).", n));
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
					self.say(con, reply, "Pas assez de titres à mélanger.");
				} else {
					self.player.shuffle();
					self.say(con, reply, "🔀 File d'attente mélangée.");
				}
			}
			c if CMD_REMOVE.contains(&c) => {
				let msg = match args.parse::<usize>() {
					Ok(pos) => match self.player.remove(pos) {
						Some(t) => format!("Retiré : {}", escape(&t.info.title)),
						None => "Numéro invalide (voir !queue).".to_string(),
					},
					Err(_) => format!("Utilisation : {}remove <numéro dans la file>", prefix),
				};
				self.say(con, reply, &msg);
			}
			c if CMD_LOOP.contains(&c) => {
				let mode = match args.to_lowercase().as_str() {
					"" => match self.player.loop_mode {
						LoopMode::Off => LoopMode::Track,
						LoopMode::Track => LoopMode::Queue,
						LoopMode::Queue => LoopMode::Off,
					},
					"off" | "non" | "aucun" | "0" => LoopMode::Off,
					"track" | "titre" | "one" | "song" | "1" | "on" => LoopMode::Track,
					"queue" | "file" | "all" | "tout" | "playlist" => LoopMode::Queue,
					_ => {
						self.say(con, reply, &format!("Utilisation : {}loop [off|titre|file]", prefix));
						return;
					}
				};
				self.player.set_loop(mode);
				let msg = match mode {
					LoopMode::Off => "Répétition désactivée.",
					LoopMode::Track => "🔂 Répétition du titre en cours.",
					LoopMode::Queue => "🔁 Répétition de toute la file.",
				};
				self.say(con, reply, msg);
			}
			c if CMD_VOLUME.contains(&c) => {
				if args.is_empty() {
					let v = self.player.volume();
					self.say(con, reply, &format!("🔊 Volume : {} %", v));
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
							self.say(con, reply, &format!("🔊 Volume réglé à {} %", v));
						}
						Err(_) => {
							let msg = format!("Utilisation : {}volume <0-{}> (ou +10 / -10)", prefix, self.player.max_volume());
							self.say(con, reply, &msg);
						}
					}
				}
			}
			c if CMD_JOIN.contains(&c) => self.cmd_join(con, reply, from),
			c if CMD_LYRICS.contains(&c) => self.cmd_lyrics(con, reply, from, from_name, &args),
			c if CMD_PLAYLISTS.contains(&c) => {
				let list = self.library.list();
				let msg = if list.is_empty() {
					format!(
						"Aucune playlist enregistrée. Importe-en une avec {}import <lien> ou depuis le tableau de bord.",
						prefix
					)
				} else {
					let mut m = format!("[b]Playlists enregistrées[/b] ({}playlist <numéro> pour la jouer) :", prefix);
					for (i, p) in list.iter().take(25).enumerate() {
						m.push_str(&format!("\n{}. {} — {} titre(s) ({})", i + 1, escape(&p.name), p.count, p.source));
					}
					if list.len() > 25 {
						m.push_str(&format!("\n… et {} autre(s).", list.len() - 25));
					}
					m
				};
				self.say(con, reply, &msg);
			}
			c if CMD_PLAYLIST.contains(&c) => {
				let mut words: Vec<&str> = args.split_whitespace().collect();
				let shuffle = words.last().is_some_and(|w| {
					["melange", "mélange", "shuffle", "aleatoire", "aléatoire"].contains(&w.to_lowercase().as_str())
				});
				if shuffle {
					words.pop();
				}
				let query = words.join(" ");
				if query.is_empty() {
					self.say(
						con,
						reply,
						&format!("Utilisation : {}playlist <numéro ou nom> [mélange] (liste : {}playlists)", prefix, prefix),
					);
				} else if let Some(p) = self.library.find(&query) {
					let mut tracks = p.tracks.clone();
					if shuffle {
						use rand::seq::SliceRandom;
						tracks.shuffle(&mut rand::rng());
					}
					let res = Resolved { tracks, collection: Some(p.name.clone()), truncated: false };
					if let Some(msg) = self.add_tracks(res, from_name, notify, false, self.lang()) {
						self.say(con, reply, &msg);
					}
				} else {
					self.say(
						con,
						reply,
						&format!("Aucune playlist ne correspond à « {} » ({}playlists pour la liste).", escape(&query), prefix),
					);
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
					self.say(con, reply, &format!("Utilisation : {}import <lien de playlist> [autres liens…]", prefix));
				} else if locked {
					self.say(con, reply, blind::msg_import_locked(self.lang()));
				} else if let Err(e) = crate::library::check_link_count(&by, urls.len(), self.lang()) {
					self.say(con, reply, &e);
				} else {
					match crate::library::import_guard(&self.library, &by, self.lang()) {
						Err(msg) => {
							self.say(con, reply, msg);
						}
						Ok(ticket) => {
							self.say(con, reply, "Import en cours…");
							let cfg = self.cfg.clone();
							let http = self.http.clone();
							let lib = self.library.clone();
							let tx = self.internal_tx.clone();
							let l = self.lang();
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
				let cached = self
					.stats_cache
					.lock()
					.unwrap()
					.as_ref()
					.filter(|(t, _)| t.elapsed() < Duration::from_secs(60))
					.map(|(_, s)| s.clone());
				if let Some(text) = cached {
					self.say(con, reply, &text);
				} else if !self.stats_busy.swap(true, std::sync::atomic::Ordering::SeqCst) {
					let history = self.history.clone();
					let tx = self.internal_tx.clone();
					let cache = self.stats_cache.clone();
					let busy = self.stats_busy.clone();
					let prefix = prefix.to_string();
					let l = self.lang();
					tokio::spawn(async move {
						let text = tokio::task::spawn_blocking(move || {
							let v = crate::stats::compute(&history.load(), crate::library::now(), 30);
							crate::stats::chat_summary(&v, &prefix, l)
						})
						.await
						.unwrap_or_else(|_| "Statistiques indisponibles.".into());
						*cache.lock().unwrap() = Some((Instant::now(), text.clone()));
						busy.store(false, std::sync::atomic::Ordering::SeqCst);
						let _ = tx.send(Internal::Say { to: reply, text });
					});
				}
			}
			c if CMD_LOGIN.contains(&c) => self.cmd_login(con, reply, private, from, from_name, from_uid.as_deref()),
			c if CMD_UID.contains(&c) => {
				let msg = match &from_uid {
					Some(u) => format!(
						"Ton identifiant TeamSpeak : [b]{}[/b] (à ajouter dans Réglages › Chat et commandes › Administrateurs du tableau de bord pour être administrateur du bot)",
						u
					),
					None => "UID inconnu.".to_string(),
				};
				self.say(con, reply, &msg);
			}
			c if CMD_HELP.contains(&c) => {
				let text = help_text(prefix);
				self.say(con, reply, &text);
			}
			_ => {
				if !private || !cmd.is_empty() {
					self.say(con, reply, &format!("Commande inconnue. Tape {}aide pour la liste des commandes.", prefix));
				}
			}
		}
	}

	fn cmd_play(&mut self, reply: ReplyTo, requester: &str, notify: Option<Notify>, input: &str, front: bool) {
		if self.player.len() + self.pending >= self.cfg.bot.max_queue {
			let _ = self.internal_tx.send(Internal::Resolved {
				reply,
				requester: requester.into(),
				notify,
				front,
				result: Err("la file d'attente est pleine.".into()),
			});
			self.pending += 1;
			return;
		}
		self.pending += 1;
		let cfg = self.cfg.clone();
		let http = self.http.clone();
		let tx = self.internal_tx.clone();
		let input = input.to_string();
		let requester = requester.to_string();
		let l = self.lang();
		tokio::spawn(async move {
			let result = resolve::resolve(&input, &cfg, &http, l).await;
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
			self.say(con, reply, &format!("Rien en cours de lecture. Utilisation : {}lyrics [artiste - titre]", p));
			return;
		};
		// Lyrics are long: sent privately so as not to flood the channel.
		if reply != ReplyTo::Client(from) {
			let msg = format!("📜 Paroles de « {} » envoyées en privé à {}.", escape(&query), escape(from_name));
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
				self.say(con, reply, "Je ne trouve pas ton canal.");
				return;
			};
			let Some(me) = state.clients.get(&state.own_client) else { return };
			if me.channel == user.channel {
				self.say(con, reply, "Je suis déjà dans ton canal.");
				return;
			}
			let target: ChannelId = user.channel;
			(me.client_move(target), target)
		};
		match cmd.send_with_result(con) {
			Ok(handle) => {
				tracing::info!("Moving to channel {:?}", target);
				self.summoned();
				self.pending_cmds.insert(handle, (reply, "Déplacement"));
			}
			Err(e) => {
				self.say(con, reply, &format!("[color=red]Déplacement impossible :[/color] {}", e));
			}
		}
	}

	pub(super) fn now_playing_text(&self) -> String {
		match &self.player.current {
			None => "Rien en cours de lecture.".into(),
			Some(t) => {
				let pos = fmt_duration(self.player.position());
				let progress = match t.info.duration {
					Some(d) => format!("{} / {}", pos, fmt_duration(d)),
					None => pos,
				};
				let state = if self.player.paused { "⏸ En pause" } else { "▶ En cours" };
				let title = match &t.info.link {
					Some(l) => format!("[URL={}]{}[/URL]", crate::text::escape_url(l), escape(&t.info.title)),
					None => escape(&t.info.title),
				};
				format!(
					"[b]{} :[/b] {} — {} — demandé par {} — {} titre(s) en attente",
					state,
					title,
					progress,
					escape(&t.requested_by),
					self.player.queue.len()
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

pub(super) fn help_text(p: &str) -> String {
	format!(
		"[b]Commandes du bot musique[/b]\n\
		 {p}play <lien ou recherche> — joue / ajoute à la file (YouTube, Spotify, SoundCloud…)\n\
		 {p}playnext <lien ou recherche> — ajoute en tête de file\n\
		 {p}skip [n] — passe au titre suivant (ou saute n titres)\n\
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
