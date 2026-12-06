//! Blind test glue: drives the game engine from the bot loop and answers in the chat.

use super::*;

/// Time allowed to prepare a blind test excerpt (search, details, duration).
const PREPARE_TIMEOUT: Duration = Duration::from_secs(60);

impl Bot {
	/// Game in progress (engine lock released immediately).
	pub(super) fn blind_running(&self) -> bool {
		self.blind.lock().is_running()
	}

	/// Summary of the game in progress.
	pub(super) fn blind_brief(&self) -> Option<Brief> {
		self.blind.lock().brief()
	}

	/// Advances the blind test (every 100 ms) then runs its effects. `None`: connection lost
	/// (automatic reconnection in progress).
	pub(super) fn blind_tick(&mut self, con: Option<&mut Connection>) {
		let connected = con.as_deref().is_some_and(|c| c.get_state().is_ok());
		let uids = con.as_deref().map(uids_in_bot_channel).unwrap_or_default();
		// During an outage, excerpt events wait for the connection to come back.
		let mut events = Vec::new();
		if connected {
			events = self.player.take_excerpt_events();
			events.append(&mut self.blind_events);
		}
		let input = TickInput { connected, listeners: self.listeners, uids_in_channel: &uids, excerpt_events: events };
		let fx = self.blind.lock().tick(Instant::now(), now_ms(), input);
		if !fx.is_empty() {
			self.blind_effects(con, fx, false);
		}
	}

	/// Runs the engine's effects (lock released). `shutdown`: the bot is shutting down, the game is
	/// recorded right away and the queue is not restarted.
	pub(super) fn blind_effects(&mut self, mut con: Option<&mut Connection>, fx: Vec<Effect>, shutdown: bool) {
		for f in fx {
			match f {
				Effect::Prepare { game, slot, candidate, round_secs, reveal_secs } => {
					let tools = self.cfg.resolved_tools();
					let tmp = self.blind_tmp.clone();
					let tx = self.internal_tx.clone();
					tokio::spawn(async move {
						let job = prepare::prepare(candidate, tools, round_secs, reveal_secs, tmp, game, slot);
						let result = match time::timeout(PREPARE_TIMEOUT, job).await {
							Ok(r) => r,
							// Only logged (debug level), like every preparation error.
							Err(_) => Err("preparation took too long".to_string()),
						};
						let _ = tx.send(Internal::BlindPrepared { game, slot, result });
					});
				}
				Effect::SpawnExcerpt(plan) => self.player.spawn_excerpt(plan),
				Effect::StartExcerpt { slot } => {
					// Excerpt lost in the meantime: the round will be revealed on the next tick.
					if !self.player.play_excerpt(slot) {
						self.blind_events.push((slot, ExcerptEvent::Ended));
					}
				}
				Effect::FadeOut => self.player.fade_out(),
				Effect::DropExcerpt { game, slot } => {
					self.player.drop_excerpt(slot);
					let path = prepare::info_json_path(&self.blind_tmp, game, slot);
					if shutdown {
						let _ = std::fs::remove_file(path);
					} else {
						tokio::task::spawn_blocking(move || {
							let _ = std::fs::remove_file(path);
						});
					}
				}
				Effect::Say(text) => {
					if let Some(c) = con.as_deref_mut() {
						self.say(c, ReplyTo::Channel, &text);
					}
				}
				Effect::Record(r) => {
					if shutdown {
						self.blind_store.append_blocking(&r);
					} else {
						self.blind_store.append(r);
					}
				}
				Effect::Restore { game } => {
					if !shutdown {
						self.player.end_blind();
					}
					let tmp = self.blind_tmp.clone();
					if shutdown {
						prepare::clean_tmp(&tmp, Some(game));
					} else {
						tokio::task::spawn_blocking(move || prepare::clean_tmp(&tmp, Some(game)));
					}
				}
			}
		}
	}

	/// An excerpt has been prepared. If the engine no longer expects it (game over, track skipped
	/// during its preparation), its info file is deleted.
	pub(super) fn on_blind_prepared(
		&mut self,
		con: Option<&mut Connection>,
		game: u64,
		slot: u64,
		result: std::result::Result<prepare::Prepared, String>,
	) {
		let file = result.as_ref().ok().and_then(|p| p.info_json.clone());
		let fx = self.blind.lock().on_prepared(game, slot, result, Instant::now(), now_ms());
		let used = fx.iter().any(|f| matches!(f, Effect::SpawnExcerpt(plan) if plan.slot == slot));
		if let (false, Some(path)) = (used, file) {
			tokio::task::spawn_blocking(move || {
				let _ = std::fs::remove_file(path);
			});
		}
		self.blind_effects(con, fx, false);
	}

	/// Bot shutting down during a game: the result is recorded right away, then the interrupted
	/// track is put back so that `stop()` records it with the right number of seconds.
	pub(super) fn end_blind_for_shutdown(&mut self, con: Option<&mut Connection>) {
		let reason = tr!(self.lang(), en: "The bot is shutting down.", fr: "Arrêt du bot.");
		let fx = self.blind.lock().abort(reason, Instant::now(), now_ms());
		self.blind_effects(con, fx, true);
		self.player.abandon_blind();
	}

	/// Reply to a command during a blind test (`None`: no game, or the command is handled
	/// normally).
	pub(super) fn blind_reply(&self, cmd: &str) -> Option<String> {
		let brief = self.blind_brief()?;
		let waiting = self.player.len();
		blind_command_reply(cmd, &brief, waiting, self.lang())
	}

	/// Who is asking to skip a round or stop the game (administrator right read from the current
	/// configuration; a password session has every right).
	pub(super) fn blind_actor(&self, by: &Requester, key: blind::PlayerKey, name: String) -> Actor {
		let owner = by.uid.is_none();
		Actor { key, name, is_admin: owner || self.is_admin(by.uid.as_deref()), is_owner: owner }
	}
}

/// During a blind test, nothing reveals the excerpt or the set-aside queue (which may contain
/// the tracks of the playlist being played): only the number of tracks and their duration stay visible.
/// `l`: bot language (the Snapshot is shared by every viewer).
pub(super) fn mask_for_blind(s: &mut Snapshot, brief: Option<&Brief>, player: &Player, l: Lang) {
	let title = match brief {
		Some(b) => format!("Blind test — {}", b.stage(l)),
		None => "Blind test".to_string(),
	};
	s.current = Some(TrackView {
		id: 0,
		title,
		link: None,
		duration: brief.map(|b| b.round_secs),
		requested_by: "Blind test".into(),
		playlist: None,
	});
	let playing = brief.is_some_and(|b| matches!(b.phase, "round" | "reveal"));
	s.position = if playing { player.excerpt_position_ms().unwrap_or(0) / 1000 } else { 0 };
	s.paused = false;
	s.seeking = false;
	s.queue = Vec::new();
	s.queue_hidden = true;
	let stash = player.stash();
	s.queue_len = stash.map_or(0, |st| st.queue.len());
	s.queue_duration = stash.map_or(0, |st| st.queue.iter().filter_map(|t| t.info.duration).sum());
	if let Some(st) = stash {
		s.loop_mode = loop_name(st.loop_mode);
	}
}

/// Dashboard commands refused during a game, with the refusal message (in `l`, the request
/// language).
pub(super) fn refused_during_game(cmd: &WebCmd, l: Lang) -> Option<&'static str> {
	match cmd {
		WebCmd::BlindStart { .. } => Some(blind::msg_already(l)),
		WebCmd::Add { .. }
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
		| WebCmd::JoinChannel(_)
		| WebCmd::PlayTracks { .. }
		| WebCmd::SaveQueue(_) => Some(blind::msg_running(l)),
		_ => None,
	}
}

/// Reply to a TeamSpeak command during a blind test; `waiting`: tracks that will resume
/// afterwards. `None`: the command is handled normally (volume, import, statistics…).
pub(super) fn blind_command_reply(cmd: &str, brief: &Brief, waiting: usize, l: Lang) -> Option<String> {
	let stage = brief.stage(l);
	if is_cmd(&[CMD_PLAY, CMD_PLAYNEXT, CMD_PLAYLIST], cmd) {
		Some(tr!(l,
			en: format!("[color=orange]Blind test running[/color] ({}): requests will resume after the game.", stage),
			fr: format!(
				"[color=orange]Blind test en cours[/color] ({}) : les demandes reprendront à la fin de la partie.",
				stage
			),
		))
	} else if is_cmd(
		&[CMD_SKIP, CMD_DISLIKE, CMD_PAUSE, CMD_RESUME, CMD_STOP, CMD_CLEAR, CMD_SHUFFLE, CMD_REMOVE, CMD_LOOP, CMD_JOIN],
		cmd,
	) {
		Some(
			tr!(l,
				en: "[color=orange]Blind test running[/color]: the game is run from the dashboard (Blind test page).",
				fr: "[color=orange]Blind test en cours[/color] : la partie se pilote depuis le tableau de bord (page Blind test).",
			)
			.into(),
		)
	} else if CMD_NP.contains(&cmd) {
		Some(tr!(l,
			en: format!("Blind test running: {}. Answer on the dashboard (Blind test page).", stage),
			fr: format!("Blind test en cours : {}. Réponds sur le tableau de bord (page Blind test).", stage),
		))
	} else if CMD_QUEUE.contains(&cmd) {
		Some(tr!(l,
			en: format!(
				"Blind test running ({}): {} queued {} will play afterwards.",
				stage,
				waiting,
				l.plural(waiting as u64, "track", "tracks")
			),
			fr: format!("Blind test en cours ({}) : {} titre(s) reprendront ensuite.", stage, waiting),
		))
	} else if CMD_LYRICS.contains(&cmd) {
		Some(blind::msg_no_lyrics(l).into())
	} else {
		None
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::i18n::tests::assert_english;

	fn brief(phase: &'static str, round: u32) -> Brief {
		Brief { phase, round, rounds: 10, launcher: "Arthur".into(), players: 2, playlists: vec![], round_secs: 30 }
	}

	/// Chat replies during a game, in English.
	#[test]
	fn english_replies() {
		let b = brief("round", 3);
		let reply = |cmd: &str, waiting: usize| blind_command_reply(cmd, &b, waiting, Lang::En).unwrap();
		assert_eq!(
			reply(CMD_PLAY[0], 0),
			"[color=orange]Blind test running[/color] (round 3/10): requests will resume after the game."
		);
		assert_eq!(
			reply(CMD_SKIP[0], 0),
			"[color=orange]Blind test running[/color]: the game is run from the dashboard (Blind test page)."
		);
		assert_eq!(reply(CMD_NP[0], 0), "Blind test running: round 3/10. Answer on the dashboard (Blind test page).");
		assert_eq!(reply(CMD_QUEUE[0], 12), "Blind test running (round 3/10): 12 queued tracks will play afterwards.");
		assert_eq!(reply(CMD_QUEUE[0], 1), "Blind test running (round 3/10): 1 queued track will play afterwards.");
		assert_eq!(reply(CMD_LYRICS[0], 0), "No lyrics during a blind test.");
		let lobby = blind_command_reply(CMD_PLAY[0], &brief("lobby", 0), 0, Lang::En).unwrap();
		assert_eq!(lobby, "[color=orange]Blind test running[/color] (lobby): requests will resume after the game.");
		for c in [CMD_PLAY[0], CMD_SKIP[0], CMD_NP[0], CMD_QUEUE[0], CMD_LYRICS[0]] {
			assert_english(&reply(c, 2));
		}
		assert_english(&lobby);
	}

	/// The masked state uses the language it is given (the bot language).
	#[test]
	fn english_mask() {
		let (tx, _rx) = mpsc::unbounded_channel();
		let mut player = Player::new(crate::config::AudioConfig::default(), crate::config::ToolsConfig::default(), tx).unwrap();
		player.begin_blind();
		let mut s = Snapshot::default();
		mask_for_blind(&mut s, Some(&brief("round", 3)), &player, Lang::En);
		assert_eq!(s.current.as_ref().unwrap().title, "Blind test — round 3/10");
		mask_for_blind(&mut s, Some(&brief("lobby", 0)), &player, Lang::En);
		assert_eq!(s.current.as_ref().unwrap().title, "Blind test — lobby");
		mask_for_blind(&mut s, Some(&brief("lobby", 0)), &player, Lang::Fr);
		assert_eq!(s.current.as_ref().unwrap().title, "Blind test — salle d'attente");
	}
}
