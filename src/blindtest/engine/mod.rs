//! Blind test game engine: lobby, rounds, reveals, scores.
//!
//! The engine is pure: no I/O, the time is passed in as an argument (`now` for deadlines,
//! `wall` in Unix milliseconds for display). It returns `Effect`s that the bot carries out once
//! the engine lock is released.

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use serde::Serialize;

use super::answer::{self, Kind, Target};
use super::prepare::Prepared;
use super::score;
use super::store::{GameRecord, RecordPlayer, RecordTrack};
use crate::i18n::{shown_name, Lang};
use crate::player::{ExcerptEvent, ExcerptSpec};
use crate::resolve::TrackInfo;
use crate::text::{escape, fold};
use crate::web::WebError;

mod format;
mod game;
mod view;

pub use self::format::*;
use self::game::*;
pub use self::view::*;

/// Countdown before each round.
const COUNTDOWN: Duration = Duration::from_secs(3);
/// Excerpts ready or being prepared beyond the current round.
const PREPARE_AHEAD: usize = 2;
/// Time allowed for an excerpt to be decoded after its preparation.
const DECODE_TIMEOUT: Duration = Duration::from_secs(45);
/// Maximum wait for an excerpt before the game is abandoned.
const LOADING_TIMEOUT: Duration = Duration::from_secs(180);
/// Tolerated TeamSpeak outage (below this, the lost time is given back).
const DISCONNECT_LIMIT: Duration = Duration::from_secs(10);
/// Tolerated time with the bot's channel empty.
const EMPTY_LIMIT: Duration = Duration::from_secs(30);
/// Consecutive rounds without an active player before the game stops.
const IDLE_ROUNDS_LIMIT: u32 = 2;
/// Launcher absence after which any present player may skip or stop.
const LAUNCHER_ABSENCE: Duration = Duration::from_secs(60);
/// A player is active if they polled the game or answered less than 10 s ago.
const ACTIVE_WINDOW: Duration = Duration::from_secs(10);
/// "Passer" (skip) is refused during the first seconds of a round.
const SKIP_DELAY: Duration = Duration::from_secs(5);
/// The fade-out starts 0.8 s before the end of the reveal.
const FADE_LEAD: Duration = Duration::from_millis(800);
/// An excerpt that stops before `ends − 1 s` is considered interrupted.
const INTERRUPT_MARGIN: Duration = Duration::from_secs(1);
/// Consecutive preparation failures before the game stops.
const MAX_FAILURES_IN_ROW: u32 = 5;
/// How long the result of a game stays displayed.
const RESULT_KEEP: Duration = Duration::from_secs(10 * 60);
/// Events kept in the game feed.
const MAX_FEED: usize = 30;
/// Minimum delay between two guesses from a player.
const GUESS_INTERVAL: Duration = Duration::from_millis(500);
/// Guesses per player per round.
const MAX_GUESSES: u32 = 20;
/// Maximum number of players in a game.
const MAX_PLAYERS: usize = 64;
/// Maximum length of an in-game nickname.
const MAX_NAME_CHARS: usize = 24;
/// Audio frames per second.
const FRAMES_PER_SEC: u64 = 50;

pub fn msg_running(l: Lang) -> &'static str {
	tr!(l,
		en: "A blind test is running: try again after the game.",
		fr: "Blind test en cours : réessaie à la fin de la partie.",
	)
}

pub fn msg_already(l: Lang) -> &'static str {
	tr!(l, en: "A blind test is already running.", fr: "Un blind test est déjà en cours.")
}

pub fn msg_no_lyrics(l: Lang) -> &'static str {
	tr!(l, en: "No lyrics during a blind test.", fr: "Pas de paroles pendant un blind test.")
}

pub fn msg_no_game(l: Lang) -> &'static str {
	tr!(l, en: "No blind test game is running.", fr: "Aucune partie de blind test en cours.")
}

pub fn msg_disconnected(l: Lang) -> &'static str {
	tr!(l, en: "The bot was disconnected from TeamSpeak.", fr: "Le bot a été déconnecté de TeamSpeak.")
}

pub fn msg_import_locked(l: Lang) -> &'static str {
	tr!(l,
		en: "This playlist is used by the running blind test: try again after the game.",
		fr: "Cette playlist est utilisée par le blind test en cours : réessaie à la fin de la partie.",
	)
}

pub fn msg_name_taken(l: Lang) -> &'static str {
	tr!(l, en: "This nickname is already taken in the game.", fr: "Ce pseudo est déjà pris dans la partie.")
}

pub fn msg_name_other(l: Lang) -> &'static str {
	tr!(l,
		en: "This nickname belongs to someone else on the server.",
		fr: "Ce pseudo est celui de quelqu'un d'autre sur le serveur.",
	)
}

pub fn msg_launcher_gone(l: Lang) -> &'static str {
	tr!(l,
		en: "The host left: any player present can skip or stop the game.",
		fr: "Le lanceur est parti : tout joueur présent peut passer ou arrêter la partie.",
	)
}

/// Player: a person logged in through TeamSpeak (even on two devices), or a password
/// session.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlayerKey {
	Uid(String),
	Session(String),
}

/// Track drawn at random from the game's playlists.
#[derive(Debug, Clone)]
pub struct Candidate {
	pub playlist_name: String,
	pub info: TrackInfo,
	/// Deduplication key (`meta::dedupe_key`).
	pub key: String,
}

/// Game settings (bounds checked by the route).
#[derive(Debug, Clone, Default)]
pub struct Settings {
	/// (id, name) of the playlists.
	pub playlists: Vec<(String, String)>,
	/// Canonical `source_url`s of the playlists (play and import lock).
	pub source_urls: Vec<String>,
	pub rounds: u32,
	pub round_secs: u64,
	pub reveal_secs: u64,
	pub lobby_secs: u64,
}

/// Who started the game (registered as a player at launch). Their rights are checked again on
/// each request (`Actor`).
#[derive(Debug, Clone)]
pub struct Launcher {
	pub key: PlayerKey,
	pub name: String,
}

/// Who asks to skip a round or to stop the game.
#[derive(Debug, Clone)]
pub struct Actor {
	pub key: PlayerKey,
	/// Name to show if they are not playing.
	pub name: String,
	pub is_admin: bool,
	pub is_owner: bool,
}

/// Round and phase seen by the person who clicks "Passer" (skip) (absent: the current phase is
/// skipped, whatever it is).
#[derive(Debug, Clone, Default)]
pub struct SkipAt {
	pub round: Option<u32>,
	pub phase: Option<String>,
}

/// Action the bot carries out for the engine, with the lock released.
#[derive(Debug)]
pub enum Effect {
	/// Start the preparation task of a candidate (resolution, metadata and start offset).
	Prepare {
		game: u64,
		slot: u64,
		candidate: Candidate,
		round_secs: u64,
		reveal_secs: u64,
	},
	/// Preparation succeeded: start decoding the excerpt in the player.
	SpawnExcerpt(ExcerptSpec),
	StartExcerpt {
		slot: u64,
	},
	/// 0.8 s fade-out in the player, then cut.
	FadeOut,
	/// Excerpt dropped: decoding stopped, info file deleted.
	DropExcerpt {
		game: u64,
		slot: u64,
	},
	/// Message in the channel (ignored if public messages are disabled). Text already escaped.
	Say(String),
	Record(GameRecord),
	/// End of the game: bring back the queue that was set aside.
	Restore {
		game: u64,
	},
}

/// What the bot knows at the time of a tick.
pub struct TickInput<'a> {
	pub connected: bool,
	/// `None`: not measured yet, no "empty channel" decision.
	pub listeners: Option<u32>,
	/// UIDs present in the bot's channel.
	pub uids_in_channel: &'a HashSet<String>,
	pub excerpt_events: Vec<(u64, ExcerptEvent)>,
}

/// Summary published in the Snapshot (banners, disabling controls).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Brief {
	/// "lobby" | "loading" | "countdown" | "round" | "reveal"
	pub phase: &'static str,
	/// 0 in the lobby.
	pub round: u32,
	pub rounds: u32,
	pub launcher: String,
	pub players: usize,
	/// Playlists in use (locked).
	pub playlists: Vec<String>,
	#[serde(skip)]
	pub round_secs: u64,
}

impl Brief {
	/// "round 3/10" or "lobby" (en); "manche 3/10" or "salle d'attente" (fr).
	pub fn stage(&self, l: Lang) -> String {
		if self.phase == "lobby" {
			tr!(l, en: "lobby", fr: "salle d'attente").to_string()
		} else {
			tr!(l,
				en: format!("round {}/{}", self.round, self.rounds),
				fr: format!("manche {}/{}", self.round, self.rounds),
			)
		}
	}
}

/// Who is watching the game.
#[derive(Debug, Clone)]
pub struct Viewer {
	pub key: PlayerKey,
	/// May start, join and answer (in the bot's channel, or with the password).
	pub can_play: bool,
	pub is_admin: bool,
	pub is_owner: bool,
	pub suggested_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuessFound {
	pub kind: Kind,
	pub index: u8,
	pub label: String,
	pub points: u32,
	pub time_points: u32,
	pub bonus: u32,
	pub rank: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SlotRef {
	pub kind: Kind,
	pub index: u8,
}

/// Response to a guess.
#[derive(Debug, Clone, Serialize)]
pub struct GuessResult {
	pub ok: bool,
	pub found: Vec<GuessFound>,
	pub already: Vec<SlotRef>,
	pub score: u32,
	pub round_done: bool,
}

/// The engine: at most one game at a time.
#[derive(Debug, Default)]
pub struct Engine {
	game: Option<Game>,
	last: Option<FinalResult>,
	next_slot: u64,
	/// UIDs present in the bot's channel at the last tick.
	in_channel: HashSet<String>,
	/// Bot language: texts the engine stores or announces on its own (feed, chat, end of game).
	/// Answers to a request use the language passed to the method instead.
	lang: Lang,
}

impl Engine {
	/// Sets the bot language (at startup and whenever the settings change). A running game
	/// writes its next feed and chat lines in the new language.
	pub fn set_lang(&mut self, l: Lang) {
		self.lang = l;
		if let Some(g) = self.game.as_mut() {
			g.lang = l;
		}
	}

	pub fn is_running(&self) -> bool {
		self.game.is_some()
	}

	/// Summary for the Snapshot (`None` when no game is running).
	pub fn brief(&self) -> Option<Brief> {
		let g = self.game.as_ref()?;
		Some(Brief {
			phase: g.phase.name(),
			round: g.phase.round(),
			rounds: g.settings.rounds,
			launcher: g.launcher.name.clone(),
			players: g.players.len(),
			playlists: g.settings.playlists.iter().map(|(id, _)| id.clone()).collect(),
			round_secs: g.settings.round_secs,
		})
	}

	/// Playlist `id` (or a playlist with the same canonical `source_url`) is used by the game.
	pub fn playlist_locked(&self, id: &str, canonical_source: Option<&str>) -> bool {
		let Some(g) = &self.game else { return false };
		g.settings.playlists.iter().any(|(p, _)| p == id)
			|| canonical_source.is_some_and(|s| !s.is_empty() && g.settings.source_urls.iter().any(|u| u == s))
	}

	/// A playlist of the game has this canonical `source_url`.
	pub fn uses_source(&self, canonical: &str) -> bool {
		self.playlist_locked("", Some(canonical))
	}

	/// Starts a game; the launcher is registered automatically (their nickname was checked by the
	/// route). Returns the number of rounds and the effects.
	pub fn start(
		&mut self,
		mut settings: Settings,
		pool: Vec<Candidate>,
		launcher: Launcher,
		now: Instant,
		wall: u64,
		l: Lang,
	) -> Result<(u32, Vec<Effect>), WebError> {
		if self.game.is_some() {
			return Err(WebError::blindtest_running(msg_already(l)));
		}
		if pool.len() < 3 {
			return Err(WebError::new(
				StatusCode::BAD_REQUEST,
				"invalid",
				tr!(l,
					en: "The chosen playlists need at least 3 different tracks.",
					fr: "Il faut au moins 3 titres différents dans les playlists choisies.",
				),
			));
		}
		settings.rounds = settings.rounds.min(pool.len() as u32).max(1);
		let id = loop {
			let id = rand::random::<u64>() & 0xffff_ffff;
			if id != 0 {
				break id;
			}
		};
		let phase = if settings.lobby_secs > 0 {
			Phase::Lobby { ends: now + Duration::from_secs(settings.lobby_secs) }
		} else {
			Phase::Loading { round: 1, since: now }
		};
		let mut game = Game {
			id,
			phase,
			phase_since: now,
			players: vec![Player::new(launcher.key.clone(), launcher.name.clone(), now)],
			launcher,
			pool: pool.into(),
			slots: VecDeque::new(),
			abandoned: Vec::new(),
			current: None,
			history: Vec::new(),
			tracks: Vec::new(),
			feed: VecDeque::new(),
			failures_in_row: 0,
			rounds_started: 0,
			launcher_absent_since: None,
			launcher_gone: false,
			empty_since: None,
			idle_rounds: 0,
			disconnected_since: None,
			ending: None,
			settings,
			lang: self.lang,
		};
		let in_channel = HashSet::new();
		let mut cx = Ctx { now, wall, in_channel: &in_channel, next_slot: &mut self.next_slot, fx: Vec::new() };
		game.refill(&mut cx);
		let mut fx = cx.fx;
		let s = &game.settings;
		let bl = self.lang;
		let head = match (s.lobby_secs, bl) {
			(0, Lang::En) => "[b]Blind test![/b]".to_string(),
			(0, Lang::Fr) => "[b]Blind test ![/b]".to_string(),
			(secs, Lang::En) => format!("[b]Blind test in {}![/b]", fmt_wait(secs, bl)),
			(secs, Lang::Fr) => format!("[b]Blind test dans {} ![/b]", fmt_wait(secs, bl)),
		};
		let launcher_name = escape(shown_name(&game.launcher.name, bl));
		fx.push(Effect::Say(tr!(bl,
			en: format!(
				"{} {} {} of {} s, started by {}. Join the game on the dashboard, \"Blind test\" page. The music \
				 will resume afterwards.",
				head,
				s.rounds,
				bl.plural(u64::from(s.rounds), "round", "rounds"),
				s.round_secs,
				launcher_name
			),
			fr: format!(
				"{} {} manche(s) de {} s, lancé par {}. Rejoins la partie sur le tableau de bord, page « Blind test ». La \
				 musique reprendra ensuite.",
				head,
				s.rounds,
				s.round_secs,
				launcher_name
			),
		)));
		let launcher_name = shown_name(&game.launcher.name, bl).to_string();
		game.feed(
			wall,
			tr!(bl, en: format!("Game started by {}.", launcher_name), fr: format!("Partie lancée par {}.", launcher_name)),
		);
		let rounds = game.settings.rounds;
		self.game = Some(game);
		self.last = None;
		Ok((rounds, fx))
	}

	/// Result of a preparation (ignored if the game or the excerpt no longer exists).
	pub fn on_prepared(
		&mut self,
		game: u64,
		slot: u64,
		result: Result<Prepared, String>,
		now: Instant,
		wall: u64,
	) -> Vec<Effect> {
		let Engine { game: g, next_slot, in_channel, .. } = self;
		let Some(g) = g.as_mut().filter(|g| g.id == game) else { return Vec::new() };
		let mut cx = Ctx { now, wall, in_channel, next_slot, fx: Vec::new() };
		let l = g.settings.round_secs + g.settings.reveal_secs;
		let min_frames = (g.settings.round_secs + 2) * FRAMES_PER_SEC;
		if let Some(i) = g.abandoned.iter().position(|&id| id == slot) {
			// Excerpt removed in the meantime: result ignored, its place goes to the next
			// candidate.
			g.abandoned.swap_remove(i);
			if result.is_ok_and(|p| p.info_json.is_some()) {
				cx.fx.push(Effect::DropExcerpt { game, slot });
			}
			g.refill(&mut cx);
			let mut fx = cx.fx;
			self.finish_if_ending(now, wall, &mut fx);
			return fx;
		}
		let Some(s) = g.slots.iter_mut().find(|s| s.id == slot && matches!(s.state, SlotState::Preparing)) else {
			return Vec::new();
		};
		match result {
			Ok(p) => {
				cx.fx.push(Effect::SpawnExcerpt(ExcerptSpec {
					slot,
					url: p.url.clone(),
					info_json: p.info_json.clone(),
					start: p.start,
					secs: l + 1,
					ready_frames: l * FRAMES_PER_SEC,
					min_frames,
				}));
				s.state = SlotState::Decoding(p);
				s.since = now;
			}
			Err(e) => {
				// Debug level only: the regular log must never reveal the track.
				tracing::debug!("Excerpt {} not prepared: {}", slot, e);
				g.fail_slot(slot, &mut cx);
			}
		}
		let mut fx = cx.fx;
		self.finish_if_ending(now, wall, &mut fx);
		fx
	}

	/// Advances the game (every 100 ms).
	pub fn tick(&mut self, now: Instant, wall: u64, input: TickInput) -> Vec<Effect> {
		self.in_channel.clone_from(input.uids_in_channel);
		if self.last.as_ref().is_some_and(|l| now.saturating_duration_since(l.ended) > RESULT_KEEP) {
			self.last = None;
		}
		let Engine { game, next_slot, in_channel, .. } = self;
		let Some(g) = game.as_mut() else { return Vec::new() };
		let mut cx = Ctx { now, wall, in_channel, next_slot, fx: Vec::new() };
		if !input.connected {
			// Audio suspended: nothing moves on; beyond 10 s, the game stops.
			let since = *g.disconnected_since.get_or_insert(now);
			if now.saturating_duration_since(since) > DISCONNECT_LIMIT {
				g.end(true, Some(msg_disconnected(self.lang).into()));
			}
		} else {
			if let Some(since) = g.disconnected_since.take() {
				let gap = now.saturating_duration_since(since).as_secs().max(1);
				g.shift(now.saturating_duration_since(since));
				let text = tr!(g.lang,
					en: format!("TeamSpeak was down for {} s: the lost time was added back.", gap),
					fr: format!("Coupure TeamSpeak de {} s : le temps a été rendu.", gap),
				);
				g.feed(wall, text);
			}
			for (slot, ev) in input.excerpt_events {
				g.excerpt_event(slot, ev, &mut cx);
			}
			match input.listeners {
				Some(0) => {
					let since = *g.empty_since.get_or_insert(now);
					if now.saturating_duration_since(since) > EMPTY_LIMIT {
						let reason =
							tr!(g.lang, en: "Nobody is left in the bot's channel.", fr: "Plus personne dans le canal du bot.");
						g.end(true, Some(reason.into()));
					}
				}
				Some(_) => g.empty_since = None,
				None => {}
			}
			g.check_launcher(&cx);
			if g.ending.is_none() {
				g.step(&mut cx);
			}
		}
		let mut fx = cx.fx;
		self.finish_if_ending(now, wall, &mut fx);
		fx
	}

	fn finish_if_ending(&mut self, now: Instant, wall: u64, fx: &mut Vec<Effect>) {
		let ending = self.game.as_ref().and_then(|g| g.ending.clone());
		if let Some(e) = ending {
			fx.extend(self.finish(e.aborted, e.reason, now, wall));
		}
	}

	/// Stops the game on the bot's initiative (disconnection, shutdown, new settings).
	pub fn abort(&mut self, reason: &str, now: Instant, wall: u64) -> Vec<Effect> {
		if self.game.is_none() {
			return Vec::new();
		}
		self.finish(true, Some(reason.to_string()), now, wall)
	}

	/// End of the game: fade-out, record (if at least one round was revealed), queue restored,
	/// podium in the channel.
	fn finish(&mut self, aborted: bool, reason: Option<String>, now: Instant, wall: u64) -> Vec<Effect> {
		let Some(g) = self.game.take() else { return Vec::new() };
		let mut fx = vec![Effect::FadeOut];
		let order = standings_order(&g.players);
		let game_id = format!("{:08x}", g.id);
		if !g.history.is_empty() {
			fx.push(Effect::Record(GameRecord {
				v: 1,
				t: wall / 1000,
				id: game_id.clone(),
				by: g.launcher.name.clone(),
				rounds: g.settings.rounds,
				played: g.history.len() as u32,
				round_secs: g.settings.round_secs,
				aborted,
				playlists: g.settings.playlists.iter().map(|(_, n)| n.clone()).collect(),
				players: order
					.iter()
					.filter(|(i, _)| g.players[*i].rounds_played > 0)
					.map(|&(i, rank)| {
						let p = &g.players[i];
						RecordPlayer {
							key: p.record_key(),
							name: p.name.clone(),
							points: p.score,
							rank,
							rounds: p.rounds_played,
							titles: p.found_titles,
							artists: p.found_artists,
							feats: p.found_feats,
						}
					})
					.collect(),
				tracks: g.tracks.clone(),
			}));
		}
		fx.push(Effect::Restore { game: g.id });
		let bl = self.lang;
		let mut text = match aborted {
			true => tr!(bl, en: "[b]Blind test stopped.[/b]", fr: "[b]Blind test arrêté.[/b]").to_string(),
			false => tr!(bl, en: "[b]Blind test over![/b]", fr: "[b]Fin du blind test ![/b]").to_string(),
		};
		if let Some(r) = &reason {
			text.push(' ');
			text.push_str(&escape(r));
		}
		let podium: Vec<String> = order
			.iter()
			.filter(|(i, _)| g.players[*i].rounds_played > 0)
			.take(3)
			.map(|&(i, rank)| {
				format!("{}. {} ({})", rank, escape(shown_name(&g.players[i].name, bl)), fmt_points(g.players[i].score, bl))
			})
			.collect();
		if g.players.iter().all(|p| p.score == 0) {
			// Everyone tied first at 0: no podium.
			if !g.history.is_empty() {
				text.push_str(tr!(bl, en: " Nobody scored a point.", fr: " Personne n'a marqué de point."));
			}
		} else if !g.history.is_empty() && !podium.is_empty() {
			let podium = podium.join(" · ");
			text.push_str(&tr!(bl,
				en: format!(" {}. Full leaderboard on the dashboard.", podium),
				fr: format!(" {}. Classement complet sur le tableau de bord.", podium),
			));
		}
		fx.push(Effect::Say(text));
		let standings: Vec<(PlayerKey, StandingView)> = order
			.iter()
			.map(|&(i, rank)| {
				let p = &g.players[i];
				(
					p.key.clone(),
					StandingView {
						id: p.id.clone(),
						name: p.name.clone(),
						score: p.score,
						rank,
						titles: p.found_titles,
						artists: p.found_artists,
						feats: p.found_feats,
						rounds_played: p.rounds_played,
						is_me: false,
					},
				)
			})
			.collect();
		let (keys, standings): (Vec<_>, Vec<_>) = standings.into_iter().unzip();
		self.last = Some(FinalResult {
			ended: now,
			keys,
			view: FinalView {
				game_id,
				ended_at: wall,
				aborted,
				reason,
				rounds_played: g.history.len() as u32,
				standings,
				rounds: g.history,
			},
		});
		fx
	}

	/// Registration (or nickname change before the first round). `others`: folded nicknames of
	/// the other people connected to the TeamSpeak server.
	pub fn join(
		&mut self,
		key: &PlayerKey,
		name: &str,
		others: &[String],
		now: Instant,
		wall: u64,
		l: Lang,
	) -> Result<String, WebError> {
		let g = self.game.as_mut().ok_or_else(|| no_game(l))?;
		let name = clean_player_name(name, l)?;
		let folded = fold(&name);
		let me = g.player_index(key);
		if let Some(i) = me {
			let p = &g.players[i];
			if fold(&p.name) == folded {
				g.players[i].last_seen = now;
				return Ok(playing_as(&g.players[i].name, l));
			}
			if !g.before_first_round() {
				return Err(WebError::new(
					StatusCode::CONFLICT,
					"already_joined",
					tr!(l,
						en: format!("You are already playing as \"{}\".", shown_name(&p.name, l)),
						fr: format!("Tu joues déjà sous le nom « {} ».", shown_name(&p.name, l)),
					),
				));
			}
		}
		if g.players.iter().enumerate().any(|(i, p)| Some(i) != me && fold(&p.name) == folded) {
			return Err(name_taken(msg_name_taken(l)));
		}
		if others.contains(&folded) {
			return Err(name_taken(msg_name_other(l)));
		}
		match me {
			Some(i) => {
				let old = std::mem::replace(&mut g.players[i].name, name.clone());
				g.players[i].last_seen = now;
				if g.launcher.key == *key {
					g.launcher.name = name.clone();
				}
				let (gl, shown_old) = (g.lang, shown_name(&old, g.lang));
				let text = tr!(gl,
					en: format!("{} is now called {}.", shown_old, shown_name(&name, gl)),
					fr: format!("{} s'appelle maintenant {}.", shown_old, shown_name(&name, gl)),
				);
				g.feed(wall, text);
			}
			None => {
				if g.players.len() >= MAX_PLAYERS {
					return Err(WebError::new(
						StatusCode::BAD_REQUEST,
						"invalid",
						tr!(l,
							en: format!("The game is full ({} players).", MAX_PLAYERS),
							fr: format!("La partie est complète ({} joueurs).", MAX_PLAYERS),
						),
					));
				}
				let mut p = Player::new(key.clone(), name.clone(), now);
				// Registered during a round: they play it.
				if let Phase::Round { round, .. } = g.phase {
					p.count_round(round);
				}
				g.players.push(p);
				let shown = shown_name(&name, g.lang);
				let text = tr!(g.lang, en: format!("{} joined the game.", shown), fr: format!("{} rejoint la partie.", shown));
				g.feed(wall, text);
			}
		}
		Ok(playing_as(&name, l))
	}

	/// A player's guess, received at `received` (measured before taking the lock).
	pub fn guess(&mut self, key: &PlayerKey, text: &str, received: Instant, wall: u64, l: Lang) -> Result<GuessResult, WebError> {
		let in_channel = &self.in_channel;
		let g = self.game.as_mut().ok_or_else(|| no_game(l))?;
		let pi = g.player_index(key).ok_or_else(|| {
			WebError::new(
				StatusCode::FORBIDDEN,
				"not_player",
				tr!(l, en: "Join the game to answer.", fr: "Rejoins la partie pour répondre."),
			)
		})?;
		answer::check_guess(text, l).map_err(|e| WebError::new(StatusCode::BAD_REQUEST, "invalid", e))?;
		let (round, started, ends) = match g.phase {
			Phase::Round { round, started, ends } if received < ends => (round, started, ends),
			Phase::Round { .. } | Phase::Reveal { .. } => {
				return Err(WebError::new(
					StatusCode::CONFLICT,
					"not_round",
					tr!(l, en: "The round is over.", fr: "La manche est terminée."),
				));
			}
			_ => {
				return Err(WebError::new(
					StatusCode::CONFLICT,
					"not_round",
					tr!(l, en: "Wait for the round to start.", fr: "Attends le début de la manche."),
				))
			}
		};
		{
			let p = &mut g.players[pi];
			p.last_seen = p.last_seen.max(received);
			if p.last_guess.is_some_and(|t| received.saturating_duration_since(t) < GUESS_INTERVAL) {
				return Err(WebError::new(
					StatusCode::TOO_MANY_REQUESTS,
					"rate_limited",
					tr!(l, en: "Slow down!", fr: "Doucement !"),
				)
				.retry_in(1));
			}
			if p.guesses_this_round >= MAX_GUESSES {
				let left = ends.saturating_duration_since(received).as_secs() + 1;
				return Err(WebError::new(
					StatusCode::TOO_MANY_REQUESTS,
					"rate_limited",
					tr!(l, en: "No guesses left for this round.", fr: "Plus d'essais pour cette manche."),
				)
				.retry_in(left));
			}
			p.guesses_this_round += 1;
			p.last_guess = Some(received);
			if !p.guessed_in(round) {
				p.guessed_in_round.push(round);
				if p.guessed_in_round.len() > 3 {
					p.guessed_in_round.remove(0);
				}
			}
			p.count_round(round);
		}
		let cur = g.current.as_mut().expect("a round is running");
		let gl = g.lang;
		let already: Vec<usize> = cur.finds.iter().filter(|f| f.player == pi).map(|f| f.target).collect();
		let outcome = answer::matches(text, &cur.targets, &already);
		let elapsed = received.saturating_duration_since(started).as_millis() as u64;
		let round_ms = g.settings.round_secs * 1000;
		let feats = cur.prepared.answer.feats.len();
		let mut found = Vec::new();
		let mut feed = Vec::new();
		for &t in &outcome.found {
			let target = &cur.targets[t];
			let base = base_points(target.kind, feats);
			let mut times: Vec<u64> = cur.finds.iter().filter(|f| f.target == t).map(|f| f.ms).collect();
			times.push(elapsed);
			let rank = *score::ranks_with_ties(&times, score::TIE_WINDOW_MS).last().expect("at least one time");
			let time_points = score::time_points(base, elapsed, round_ms);
			let bonus = score::rank_bonus(base, rank, cur.n);
			let points = time_points + bonus;
			cur.finds.push(Find { player: pi, target: t, ms: elapsed, points, rank });
			let p = &mut g.players[pi];
			p.score += points;
			match target.kind {
				Kind::Title => p.found_titles += 1,
				Kind::Artist => p.found_artists += 1,
				Kind::Feat => p.found_feats += 1,
			}
			let (what, rank_text) = (kind_label(target.kind, gl), ordinal(rank, gl));
			feed.push(tr!(gl,
				en: format!("{} found {} ({}).", shown_name(&p.name, gl), what, rank_text),
				fr: format!("{} a trouvé {} ({}).", shown_name(&p.name, gl), what, rank_text),
			));
			found.push(GuessFound {
				kind: target.kind,
				index: target.index,
				label: target.display.clone(),
				points,
				time_points,
				bonus,
				rank,
			});
		}
		let already_refs =
			outcome.covered_already.iter().map(|&t| SlotRef { kind: cur.targets[t].kind, index: cur.targets[t].index }).collect();
		for f in feed {
			g.feed(wall, f);
		}
		let score = g.players[pi].score;
		let round_done = g.all_engaged_done(received, in_channel);
		tracing::debug!("Player guess: {} item(s) found", found.len());
		Ok(GuessResult { ok: true, found, already: already_refs, score, round_done })
	}

	/// "Passer" (skip): lobby → start; round → reveal; reveal → next round; loading → next
	/// candidate. If the game has already left the phase targeted by `at`, the click is refused
	/// (409 `phase_changed`): it must not skip the following phase.
	pub fn skip(
		&mut self,
		actor: &Actor,
		at: &SkipAt,
		now: Instant,
		wall: u64,
		l: Lang,
	) -> Result<(String, Vec<Effect>), WebError> {
		let Engine { game, next_slot, in_channel, .. } = self;
		let g = game.as_mut().ok_or_else(|| no_game(l))?;
		let mut cx = Ctx { now, wall, in_channel, next_slot, fx: Vec::new() };
		if !g.may_control(&actor.key, actor.is_admin, actor.is_owner, now, cx.in_channel) {
			return Err(WebError::forbidden(tr!(l,
				en: "Only the host and the bot administrators can skip the round.",
				fr: "Seuls le lanceur et les administrateurs du bot peuvent passer la manche.",
			)));
		}
		let moved = at.phase.as_deref().is_some_and(|p| p != g.phase.name()) || at.round.is_some_and(|r| r != g.phase.round());
		if moved {
			return Err(WebError::new(
				StatusCode::CONFLICT,
				"phase_changed",
				tr!(l, en: "The game has already moved on.", fr: "La partie a déjà avancé."),
			));
		}
		let name = g.player_index(&actor.key).map_or_else(|| actor.name.clone(), |i| g.players[i].name.clone());
		let gl = g.lang;
		let msg = match g.phase {
			Phase::Lobby { .. } => {
				let shown = shown_name(&name, gl);
				g.feed(wall, tr!(gl, en: format!("{} started the game.", shown), fr: format!("{} lance la partie.", shown)));
				g.prepare_round(1, now);
				tr!(l, en: "Here we go!", fr: "C'est parti !")
			}
			Phase::Loading { round, .. } => {
				if let Some(s) = g.slots.pop_front() {
					if matches!(s.state, SlotState::Preparing) {
						g.abandoned.push(s.id);
					} else {
						cx.fx.push(Effect::DropExcerpt { game: g.id, slot: s.id });
					}
				}
				g.refill(&mut cx);
				g.prepare_round(round, now);
				tr!(l, en: "Next track.", fr: "Titre suivant.")
			}
			Phase::Countdown { round, .. } => {
				g.start_round(round, &mut cx);
				tr!(l, en: "The round begins.", fr: "La manche commence.")
			}
			Phase::Round { started, .. } => {
				let interrupted = g.current.as_ref().is_some_and(|c| c.interrupted);
				if now.saturating_duration_since(started) < SKIP_DELAY && !actor.is_owner && !interrupted {
					return Err(WebError::new(
						StatusCode::CONFLICT,
						"too_early",
						tr!(l,
							en: "Wait a few seconds before skipping the round.",
							fr: "Attends quelques secondes avant de passer la manche.",
						),
					));
				}
				if let Some(c) = g.current.as_mut() {
					c.skipped_by = Some(name.clone());
				}
				g.feed(wall, round_skipped_by(&name, gl));
				g.reveal(&mut cx);
				tr!(l, en: "Round skipped.", fr: "Manche passée.")
			}
			Phase::Reveal { round, faded, .. } => {
				if !faded {
					cx.fx.push(Effect::FadeOut);
				}
				g.after_reveal(round, &mut cx);
				tr!(l, en: "Next round.", fr: "Manche suivante.")
			}
		};
		let mut fx = cx.fx;
		self.finish_if_ending(now, wall, &mut fx);
		Ok((msg.to_string(), fx))
	}

	/// Stop requested from the dashboard.
	pub fn stop(&mut self, actor: &Actor, now: Instant, wall: u64, l: Lang) -> Result<Vec<Effect>, WebError> {
		let g = self.game.as_ref().ok_or_else(|| no_game(l))?;
		if !g.may_control(&actor.key, actor.is_admin, actor.is_owner, now, &self.in_channel) {
			return Err(WebError::forbidden(tr!(l,
				en: "Only the host and the bot administrators can stop the game.",
				fr: "Seuls le lanceur et les administrateurs du bot peuvent arrêter la partie.",
			)));
		}
		let name = g.player_index(&actor.key).map_or_else(|| actor.name.clone(), |i| g.players[i].name.clone());
		// Stored with the result and announced in the channel: bot language.
		let name = shown_name(&name, self.lang);
		let reason = tr!(self.lang, en: format!("Game stopped by {}.", name), fr: format!("Partie arrêtée par {}.", name));
		Ok(self.finish(true, Some(reason), now, wall))
	}

	/// Game state for `v`, with the texts built for this request in `l` (the feed and the end
	/// reason keep the bot language they were written in). Polling counts as a sign of presence.
	pub fn poll(&mut self, v: &Viewer, now: Instant, wall: u64, l: Lang) -> View {
		if let Some(g) = self.game.as_mut() {
			if let Some(i) = g.player_index(&v.key) {
				g.players[i].last_seen = now;
			}
		}
		self.view(v, now, wall, l)
	}
}

#[cfg(test)]
mod tests;
