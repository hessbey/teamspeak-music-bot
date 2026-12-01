//! Internal state of a running game: phases, slots, rounds, players and the round steps.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
	Lobby { ends: Instant },
	Loading { round: u32, since: Instant },
	Countdown { round: u32, ends: Instant },
	Round { round: u32, started: Instant, ends: Instant },
	Reveal { round: u32, ends: Instant, faded: bool },
}

impl Phase {
	pub(super) fn name(&self) -> &'static str {
		match self {
			Phase::Lobby { .. } => "lobby",
			Phase::Loading { .. } => "loading",
			Phase::Countdown { .. } => "countdown",
			Phase::Round { .. } => "round",
			Phase::Reveal { .. } => "reveal",
		}
	}

	pub(super) fn round(&self) -> u32 {
		match *self {
			Phase::Lobby { .. } => 0,
			Phase::Loading { round, .. }
			| Phase::Countdown { round, .. }
			| Phase::Round { round, .. }
			| Phase::Reveal { round, .. } => round,
		}
	}

	pub(super) fn ends(&self) -> Option<Instant> {
		match *self {
			Phase::Lobby { ends } | Phase::Countdown { ends, .. } | Phase::Round { ends, .. } | Phase::Reveal { ends, .. } => {
				Some(ends)
			}
			Phase::Loading { .. } => None,
		}
	}

	pub(super) fn shift(&mut self, d: Duration) {
		match self {
			Phase::Lobby { ends } | Phase::Countdown { ends, .. } | Phase::Reveal { ends, .. } => *ends += d,
			Phase::Loading { since, .. } => *since += d,
			Phase::Round { started, ends, .. } => {
				*started += d;
				*ends += d;
			}
		}
	}
}

#[derive(Debug, Clone)]
pub(super) enum SlotState {
	Preparing,
	Decoding(Prepared),
	Ready(Prepared),
}

#[derive(Debug, Clone)]
pub(super) struct Slot {
	pub(super) id: u64,
	pub(super) candidate: Candidate,
	pub(super) state: SlotState,
	pub(super) since: Instant,
}

#[derive(Debug, Clone)]
pub(super) struct Find {
	pub(super) player: usize,
	pub(super) target: usize,
	pub(super) ms: u64,
	pub(super) points: u32,
	pub(super) rank: u32,
}

/// Current or revealed round (secret included).
#[derive(Debug, Clone)]
pub(super) struct RoundState {
	pub(super) round: u32,
	pub(super) slot: u64,
	pub(super) candidate: Candidate,
	pub(super) prepared: Prepared,
	pub(super) targets: Vec<Target>,
	/// Players counted for the rank bonus (frozen at the start of the round).
	pub(super) n: u32,
	pub(super) finds: Vec<Find>,
	pub(super) skipped_by: Option<String>,
	pub(super) interrupted: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Player {
	pub(super) id: String,
	pub(super) key: PlayerKey,
	pub(super) name: String,
	pub(super) score: u32,
	pub(super) rounds_played: u32,
	pub(super) found_titles: u32,
	pub(super) found_artists: u32,
	pub(super) found_feats: u32,
	pub(super) last_seen: Instant,
	/// Rounds in which they sent at least one guess.
	pub(super) guessed_in_round: Vec<u32>,
	pub(super) guesses_this_round: u32,
	pub(super) last_guess: Option<Instant>,
	/// Last round counted in `rounds_played`.
	pub(super) counted_round: u32,
}

impl Player {
	pub(super) fn new(key: PlayerKey, name: String, now: Instant) -> Self {
		Self {
			id: random_hex(12),
			key,
			name,
			score: 0,
			rounds_played: 0,
			found_titles: 0,
			found_artists: 0,
			found_feats: 0,
			last_seen: now,
			guessed_in_round: Vec::new(),
			guesses_this_round: 0,
			last_guess: None,
			counted_round: 0,
		}
	}

	pub(super) fn count_round(&mut self, round: u32) {
		if self.counted_round != round {
			self.counted_round = round;
			self.rounds_played += 1;
		}
	}

	pub(super) fn guessed_in(&self, round: u32) -> bool {
		round > 0 && self.guessed_in_round.contains(&round)
	}

	pub(super) fn record_key(&self) -> String {
		match &self.key {
			PlayerKey::Uid(u) => format!("uid:{}", u),
			PlayerKey::Session(_) => format!("nom:{}", fold(&self.name)),
		}
	}
}

/// End of game decided while processing.
#[derive(Debug, Clone)]
pub(super) struct Ending {
	pub(super) aborted: bool,
	pub(super) reason: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Game {
	pub(super) id: u64,
	pub(super) settings: Settings,
	pub(super) phase: Phase,
	pub(super) phase_since: Instant,
	pub(super) launcher: Launcher,
	pub(super) pool: VecDeque<Candidate>,
	/// Upcoming excerpts (prepared or being prepared), in play order.
	pub(super) slots: VecDeque<Slot>,
	/// Excerpts removed by "Passer" (skip) during their preparation: it carries on in the bot and
	/// counts towards the `PREPARE_AHEAD` cap until its result arrives.
	pub(super) abandoned: Vec<u64>,
	pub(super) current: Option<RoundState>,
	pub(super) players: Vec<Player>,
	pub(super) history: Vec<RevealView>,
	pub(super) tracks: Vec<RecordTrack>,
	pub(super) feed: VecDeque<FeedItem>,
	pub(super) failures_in_row: u32,
	/// Rounds whose excerpt has started.
	pub(super) rounds_started: u32,
	pub(super) launcher_absent_since: Option<Instant>,
	pub(super) launcher_gone: bool,
	pub(super) empty_since: Option<Instant>,
	pub(super) idle_rounds: u32,
	pub(super) disconnected_since: Option<Instant>,
	pub(super) ending: Option<Ending>,
	/// Bot language: feed, chat lines and end reasons (follows `Engine::set_lang`).
	pub(super) lang: Lang,
}

/// Result of the last game (podium).
#[derive(Debug, Clone)]
pub(super) struct FinalResult {
	pub(super) ended: Instant,
	pub(super) view: FinalView,
	/// Key of each row of `view.standings`.
	pub(super) keys: Vec<PlayerKey>,
}

/// What a game step needs: the time, presence in the channel, the excerpt counter and the
/// effects produced.
pub(super) struct Ctx<'a> {
	pub(super) now: Instant,
	pub(super) wall: u64,
	pub(super) in_channel: &'a HashSet<String>,
	pub(super) next_slot: &'a mut u64,
	pub(super) fx: Vec<Effect>,
}

impl Game {
	pub(super) fn feed(&mut self, wall: u64, text: impl Into<String>) {
		self.feed.push_back(FeedItem { t: wall, text: text.into() });
		while self.feed.len() > MAX_FEED {
			self.feed.pop_front();
		}
	}

	fn set_phase(&mut self, phase: Phase, now: Instant) {
		self.phase = phase;
		self.phase_since = now;
	}

	pub(super) fn end(&mut self, aborted: bool, reason: Option<String>) {
		if self.ending.is_none() {
			self.ending = Some(Ending { aborted, reason });
		}
	}

	pub(super) fn player_index(&self, key: &PlayerKey) -> Option<usize> {
		self.players.iter().position(|p| &p.key == key)
	}

	pub(super) fn is_active(&self, p: &Player, now: Instant, in_channel: &HashSet<String>) -> bool {
		now.saturating_duration_since(p.last_seen) < ACTIVE_WINDOW
			&& match &p.key {
				PlayerKey::Uid(u) => in_channel.contains(u),
				PlayerKey::Session(_) => true,
			}
	}

	/// Before the first round, a player may still change their nickname.
	pub(super) fn before_first_round(&self) -> bool {
		self.rounds_started == 0
	}

	/// Keeps up to `PREPARE_AHEAD` excerpts ready or being prepared beyond the current round,
	/// without ever exceeding `PREPARE_AHEAD` running preparations (abandoned ones included).
	pub(super) fn refill(&mut self, cx: &mut Ctx) {
		let remaining = self.settings.rounds.saturating_sub(self.rounds_started) as usize;
		let target = PREPARE_AHEAD.min(remaining);
		while self.slots.len() < target && self.preparing() < PREPARE_AHEAD {
			let Some(candidate) = self.pool.pop_front() else { break };
			*cx.next_slot += 1;
			let slot = *cx.next_slot;
			cx.fx.push(Effect::Prepare {
				game: self.id,
				slot,
				candidate: candidate.clone(),
				round_secs: self.settings.round_secs,
				reveal_secs: self.settings.reveal_secs,
			});
			self.slots.push_back(Slot { id: slot, candidate, state: SlotState::Preparing, since: cx.now });
		}
	}

	/// An upcoming excerpt is unusable: it is replaced by the next candidate.
	pub(super) fn fail_slot(&mut self, slot: u64, cx: &mut Ctx) {
		let Some(i) = self.slots.iter().position(|s| s.id == slot) else { return };
		let Some(s) = self.slots.remove(i) else { return };
		if !matches!(s.state, SlotState::Preparing) {
			cx.fx.push(Effect::DropExcerpt { game: self.id, slot });
		}
		self.failures_in_row += 1;
		let l = self.lang;
		self.feed(cx.wall, tr!(l, en: "An unreadable track was replaced.", fr: "Un titre illisible a été remplacé."));
		if self.failures_in_row >= MAX_FAILURES_IN_ROW {
			let reason = tr!(l,
				en: "Not enough readable tracks left (YouTube may be blocking the server).",
				fr: "Plus assez de titres lisibles (YouTube bloque peut-être le serveur).",
			);
			self.end(true, Some(reason.into()));
			return;
		}
		self.refill(cx);
	}

	/// Preparations running in the bot, including those of excerpts already removed.
	pub(super) fn preparing(&self) -> usize {
		self.slots.iter().filter(|s| matches!(s.state, SlotState::Preparing)).count() + self.abandoned.len()
	}

	pub(super) fn front_ready(&self) -> bool {
		self.slots.front().is_some_and(|s| matches!(s.state, SlotState::Ready(_)))
	}

	/// No more tracks to play: normal end.
	fn exhausted(&mut self) {
		let n = self.history.len();
		let l = self.lang;
		let reason = tr!(l,
			en: format!("No more tracks available: the game ends after {} {}.", n, l.plural(n as u64, "round", "rounds")),
			fr: format!("Plus de titres disponibles : la partie s'arrête après {} manche(s).", n),
		);
		self.end(false, Some(reason));
	}

	/// Round `round`: countdown if its excerpt is ready, otherwise loading.
	pub(super) fn prepare_round(&mut self, round: u32, now: Instant) {
		if self.slots.is_empty() && self.pool.is_empty() {
			self.exhausted();
		} else if self.front_ready() {
			self.set_phase(Phase::Countdown { round, ends: now + COUNTDOWN }, now);
		} else {
			self.set_phase(Phase::Loading { round, since: now }, now);
		}
	}

	/// Players counted for the rank bonus: active and, from round 2 on, having answered during one
	/// of the two previous rounds. At least 1.
	fn counted_players(&self, round: u32, now: Instant, in_channel: &HashSet<String>) -> u32 {
		let n = self
			.players
			.iter()
			.filter(|p| self.is_active(p, now, in_channel))
			.filter(|p| round <= 1 || p.guessed_in(round - 1) || p.guessed_in(round.saturating_sub(2)))
			.count();
		(n as u32).max(1)
	}

	/// Start of the round: the excerpt starts, N is frozen.
	pub(super) fn start_round(&mut self, round: u32, cx: &mut Ctx) {
		let now = cx.now;
		if !self.front_ready() {
			self.set_phase(Phase::Loading { round, since: now }, now);
			return;
		}
		let Some(Slot { id: slot, candidate, state: SlotState::Ready(prepared), .. }) = self.slots.pop_front() else {
			return;
		};
		cx.fx.push(Effect::StartExcerpt { slot });
		let n = self.counted_players(round, now, cx.in_channel);
		let active: Vec<bool> = self.players.iter().map(|p| self.is_active(p, now, cx.in_channel)).collect();
		for (p, active) in self.players.iter_mut().zip(active) {
			p.guesses_this_round = 0;
			if active {
				p.count_round(round);
			}
		}
		self.current = Some(RoundState {
			round,
			slot,
			targets: answer::targets(&prepared.answer),
			candidate,
			prepared,
			n,
			finds: Vec::new(),
			skipped_by: None,
			interrupted: false,
		});
		self.rounds_started = round;
		let ends = now + Duration::from_secs(self.settings.round_secs);
		self.set_phase(Phase::Round { round, started: now, ends }, now);
		self.refill(cx);
	}

	/// Every engaged player (active, and who answered during this round or the previous one) has
	/// found everything. At least one engaged player is required.
	pub(super) fn all_engaged_done(&self, now: Instant, in_channel: &HashSet<String>) -> bool {
		let Some(cur) = &self.current else { return false };
		let mut engaged = 0;
		for (i, p) in self.players.iter().enumerate() {
			if !self.is_active(p, now, in_channel) || !(p.guessed_in(cur.round) || p.guessed_in(cur.round - 1)) {
				continue;
			}
			engaged += 1;
			if cur.finds.iter().filter(|f| f.player == i).count() < cur.targets.len() {
				return false;
			}
		}
		engaged > 0
	}

	fn reveal_view(&self) -> Option<RevealView> {
		let cur = self.current.as_ref()?;
		let a = &cur.prepared.answer;
		Some(RevealView {
			round: cur.round,
			title: a.title.clone(),
			artist: a.artist.clone(),
			feats: a.feats.clone(),
			playlist: cur.candidate.playlist_name.clone(),
			link: cur.prepared.link.clone(),
			skipped_by: cur.skipped_by.clone(),
			finds: cur
				.finds
				.iter()
				.map(|f| {
					let p = &self.players[f.player];
					let t = &cur.targets[f.target];
					FindView {
						player_id: p.id.clone(),
						name: p.name.clone(),
						kind: t.kind,
						index: t.index,
						points: f.points,
						rank: f.rank,
						ms: f.ms,
					}
				})
				.collect(),
		})
	}

	/// Text of the reveal in the channel (everything is escaped).
	fn reveal_text(&self, view: &RevealView) -> String {
		let l = self.lang;
		let song = match &view.artist {
			Some(artist) => format!("{} — {}", escape(artist), escape(&view.title)),
			None => escape(&view.title),
		};
		let (round, rounds) = (view.round, self.settings.rounds);
		let mut text = tr!(l,
			en: format!("Round {}/{}: [b]{}[/b]", round, rounds, song),
			fr: format!("Manche {}/{} : [b]{}[/b]", round, rounds, song),
		);
		if !view.feats.is_empty() {
			let feats: Vec<String> = view.feats.iter().map(|f| escape(f)).collect();
			text.push_str(&format!(" (feat. {})", feats.join(", ")));
		}
		text.push('.');
		if let Some(&(i, _)) = standings_order(&self.players).first().filter(|(i, _)| self.players[*i].score > 0) {
			let p = &self.players[i];
			let (name, points) = (escape(shown_name(&p.name, l)), fmt_points(p.score, l));
			text.push_str(&tr!(l,
				en: format!(" Leading: {} ({} pts).", name, points),
				fr: format!(" En tête : {} ({} pts).", name, points),
			));
		}
		if let Some(by) = &view.skipped_by {
			text.push(' ');
			text.push_str(&round_skipped_by(&escape(by), l));
		}
		text
	}

	/// End of the round: the answer is revealed (the music keeps playing).
	pub(super) fn reveal(&mut self, cx: &mut Ctx) {
		let Some(view) = self.reveal_view() else { return };
		let round = view.round;
		let now = cx.now;
		let active = self.players.iter().any(|p| self.is_active(p, now, cx.in_channel) || p.guessed_in(round));
		self.idle_rounds = if active { 0 } else { self.idle_rounds + 1 };
		if let Some(cur) = &self.current {
			let a = &cur.prepared.answer;
			self.tracks.push(RecordTrack {
				k: cur.candidate.key.clone(),
				title: a.title.clone(),
				artist: a.artist.clone(),
				feats: a.feats.clone(),
			});
		}
		cx.fx.push(Effect::Say(self.reveal_text(&view)));
		self.history.push(view);
		let ends = now + Duration::from_secs(self.settings.reveal_secs);
		self.set_phase(Phase::Reveal { round, ends, faded: false }, now);
	}

	/// End of the reveal: next round, or end of the game.
	pub(super) fn after_reveal(&mut self, round: u32, cx: &mut Ctx) {
		if let Some(cur) = self.current.take() {
			cx.fx.push(Effect::DropExcerpt { game: self.id, slot: cur.slot });
		}
		if round >= self.settings.rounds {
			self.end(false, None);
		} else if self.idle_rounds >= IDLE_ROUNDS_LIMIT {
			self.end(true, Some(tr!(self.lang, en: "No players left.", fr: "Plus aucun joueur.").into()));
		} else {
			self.prepare_round(round + 1, cx.now);
		}
	}

	pub(super) fn shift(&mut self, d: Duration) {
		self.phase.shift(d);
		self.phase_since += d;
		for s in self.slots.iter_mut() {
			s.since += d;
		}
		for p in self.players.iter_mut() {
			p.last_seen += d;
		}
		if let Some(t) = self.launcher_absent_since.as_mut() {
			*t += d;
		}
		if let Some(t) = self.empty_since.as_mut() {
			*t += d;
		}
	}

	fn launcher_absent(&self, now: Instant, in_channel: &HashSet<String>) -> bool {
		match &self.launcher.key {
			PlayerKey::Uid(u) => !in_channel.contains(u),
			PlayerKey::Session(_) => self
				.player_index(&self.launcher.key)
				.is_none_or(|i| now.saturating_duration_since(self.players[i].last_seen) >= LAUNCHER_ABSENCE),
		}
	}

	pub(super) fn check_launcher(&mut self, cx: &Ctx) {
		if !self.launcher_absent(cx.now, cx.in_channel) {
			self.launcher_absent_since = None;
			self.launcher_gone = false;
			return;
		}
		let since = *self.launcher_absent_since.get_or_insert(cx.now);
		let gone = match self.launcher.key {
			PlayerKey::Uid(_) => cx.now.saturating_duration_since(since) >= LAUNCHER_ABSENCE,
			// Absence is already measured from the last poll.
			PlayerKey::Session(_) => true,
		};
		if gone && !self.launcher_gone {
			self.launcher_gone = true;
			self.feed(cx.wall, msg_launcher_gone(self.lang));
		}
	}

	/// Player `key` (or an administrator, or the password session) may skip or stop.
	pub(super) fn may_control(
		&self,
		key: &PlayerKey,
		is_admin: bool,
		is_owner: bool,
		now: Instant,
		in_channel: &HashSet<String>,
	) -> bool {
		is_owner
			|| is_admin
			|| self.launcher.key == *key
			|| (self.launcher_gone && self.player_index(key).is_some_and(|i| self.is_active(&self.players[i], now, in_channel)))
	}

	pub(super) fn excerpt_event(&mut self, slot: u64, ev: ExcerptEvent, cx: &mut Ctx) {
		let current = self.current.as_ref().is_some_and(|c| c.slot == slot);
		match ev {
			ExcerptEvent::Ready => {
				if let Some(s) = self.slots.iter_mut().find(|s| s.id == slot) {
					if let SlotState::Decoding(p) = &s.state {
						s.state = SlotState::Ready(p.clone());
						self.failures_in_row = 0;
					}
				}
			}
			ExcerptEvent::Failed if !current => self.fail_slot(slot, cx),
			ExcerptEvent::Failed | ExcerptEvent::Ended => {
				if let (true, Phase::Round { ends, .. }) = (current, self.phase) {
					if cx.now + INTERRUPT_MARGIN < ends {
						if let Some(c) = self.current.as_mut() {
							c.interrupted = true;
						}
						let text = tr!(self.lang,
							en: "The clip stopped: answer revealed.",
							fr: "L'extrait s'est interrompu : réponse révélée.",
						);
						self.feed(cx.wall, text);
						self.reveal(cx);
					}
				}
			}
		}
	}

	/// Advances the game by one step.
	pub(super) fn step(&mut self, cx: &mut Ctx) {
		let now = cx.now;
		// Excerpts taking too long to decode.
		let late: Vec<u64> = self
			.slots
			.iter()
			.filter(|s| matches!(s.state, SlotState::Decoding(_)) && now.saturating_duration_since(s.since) > DECODE_TIMEOUT)
			.map(|s| s.id)
			.collect();
		for slot in late {
			self.fail_slot(slot, cx);
		}
		if self.ending.is_some() {
			return;
		}
		match self.phase {
			Phase::Lobby { ends } => {
				if now >= ends {
					self.prepare_round(1, now);
				}
			}
			Phase::Loading { round, since } => {
				if self.front_ready() {
					self.set_phase(Phase::Countdown { round, ends: now + COUNTDOWN }, now);
				} else if self.slots.is_empty() && self.pool.is_empty() {
					self.exhausted();
				} else if now.saturating_duration_since(since) > LOADING_TIMEOUT {
					let reason = tr!(self.lang,
						en: "Could not prepare the next track (is YouTube answering?).",
						fr: "Impossible de préparer la suite (YouTube ne répond pas ?).",
					);
					self.end(true, Some(reason.into()));
				}
			}
			Phase::Countdown { round, ends } => {
				if now >= ends {
					self.start_round(round, cx);
				}
			}
			Phase::Round { ends, .. } => {
				if now >= ends || self.all_engaged_done(now, cx.in_channel) {
					self.reveal(cx);
				}
			}
			Phase::Reveal { round, ends, faded } => {
				if !faded && now + FADE_LEAD >= ends {
					cx.fx.push(Effect::FadeOut);
					self.phase = Phase::Reveal { round, ends, faded: true };
				}
				if now >= ends {
					self.after_reveal(round, cx);
				}
			}
		}
	}
}
