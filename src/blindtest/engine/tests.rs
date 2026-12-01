use super::*;
use crate::blindtest::meta::Answer;
use crate::resolve::Source;

const UID_A: &str = "uidArthur=";
const UID_M: &str = "uidMerlin=";
const UID_P: &str = "uidPerceval=";

fn candidate(i: usize) -> Candidate {
	let title = format!("Artiste {} - Titre {}", i, i);
	Candidate {
		playlist_name: "Années 80".into(),
		info: TrackInfo {
			title: title.clone(),
			source: Source::Url(format!("https://exemple.fr/{}.mp3", i)),
			duration: Some(240),
			link: Some(format!("https://exemple.fr/{}", i)),
			meta: None,
		},
		key: format!("titre {}|artiste {}", i, i),
	}
}

fn settings(rounds: u32, lobby_secs: u64) -> Settings {
	Settings {
		playlists: vec![("0123456789ab".into(), "Années 80".into())],
		source_urls: vec!["https://open.spotify.com/playlist/abc".into()],
		rounds,
		round_secs: 30,
		reveal_secs: 5,
		lobby_secs,
	}
}

fn launcher(uid: &str, name: &str) -> Launcher {
	Launcher { key: PlayerKey::Uid(uid.into()), name: name.into() }
}

fn answer(title: &str, artist: &str, feats: &[&str]) -> Answer {
	Answer {
		title: title.into(),
		artist: Some(artist.into()),
		artist_alt: vec![],
		feats: feats.iter().map(|s| s.to_string()).collect(),
	}
}

fn prepared(a: Answer) -> Prepared {
	Prepared {
		url: "https://exemple.fr/x.mp3".into(),
		info_json: None,
		start: 40,
		answer: a,
		duration: 240,
		link: Some("https://exemple.fr/secret-link".into()),
	}
}

/// Test game: simulated clock, presence in the channel, collected effects.
struct T {
	e: Engine,
	now: Instant,
	t0: Instant,
	in_channel: HashSet<String>,
	listeners: Option<u32>,
	connected: bool,
	events: Vec<(u64, ExcerptEvent)>,
	fx: Vec<Effect>,
	/// Excerpts to prepare: (slot, answer).
	answers: VecDeque<Answer>,
}

impl T {
	fn new() -> Self {
		let now = Instant::now();
		// The engine speaks French in these tests: they check the French texts byte for byte
		// (`english_game` covers English).
		let mut e = Engine::default();
		e.set_lang(Lang::Fr);
		Self {
			e,
			now,
			t0: now,
			in_channel: [UID_A, UID_M, UID_P].iter().map(|s| s.to_string()).collect(),
			listeners: Some(3),
			connected: true,
			events: Vec::new(),
			fx: Vec::new(),
			answers: VecDeque::new(),
		}
	}

	fn wall(&self) -> u64 {
		1_700_000_000_000 + self.now.duration_since(self.t0).as_millis() as u64
	}

	fn start(&mut self, rounds: u32, lobby: u64, pool: usize) -> u32 {
		let pool = (0..pool).map(candidate).collect();
		let (now, wall) = (self.now, self.wall());
		let (n, fx) = self.e.start(settings(rounds, lobby), pool, launcher(UID_A, "Arthur"), now, wall, Lang::Fr).unwrap();
		self.fx.extend(fx);
		n
	}

	fn advance(&mut self, ms: u64) {
		self.now += Duration::from_millis(ms);
	}

	fn tick(&mut self) {
		let input = TickInput {
			connected: self.connected,
			listeners: self.listeners,
			uids_in_channel: &self.in_channel,
			excerpt_events: std::mem::take(&mut self.events),
		};
		let fx = self.e.tick(self.now, self.wall(), input);
		self.fx.extend(fx);
	}

	/// Advances in 100 ms steps, polling for the given players.
	fn run(&mut self, ms: u64, polling: &[PlayerKey]) {
		let mut left = ms;
		while left > 0 {
			let step = left.min(100);
			self.advance(step);
			left -= step;
			for k in polling {
				self.poll(k);
			}
			self.tick();
		}
	}

	fn poll(&mut self, k: &PlayerKey) -> View {
		let v = Viewer { key: k.clone(), can_play: true, is_admin: false, is_owner: false, suggested_name: "x".into() };
		let (now, wall) = (self.now, self.wall());
		self.e.poll(&v, now, wall, Lang::Fr)
	}

	fn take(&mut self) -> Vec<Effect> {
		std::mem::take(&mut self.fx)
	}

	/// Answers the requested preparations and makes the excerpts ready.
	fn serve(&mut self) {
		while self.fx.iter().any(|f| matches!(f, Effect::Prepare { .. } | Effect::SpawnExcerpt(_))) {
			self.serve_once();
		}
	}

	fn serve_once(&mut self) {
		let fx = self.take();
		let mut keep = Vec::new();
		for f in fx {
			match f {
				Effect::Prepare { game, slot, .. } => {
					let a = self.answers.pop_front().unwrap_or_else(|| answer("Get Lucky", "Daft Punk", &["Pharrell Williams"]));
					let (now, wall) = (self.now, self.wall());
					let more = self.e.on_prepared(game, slot, Ok(prepared(a)), now, wall);
					self.fx.extend(more);
				}
				Effect::SpawnExcerpt(plan) => self.events.push((plan.slot, ExcerptEvent::Ready)),
				other => keep.push(other),
			}
		}
		self.fx.extend(keep);
	}

	fn phase(&self) -> &'static str {
		self.e.game.as_ref().map_or("idle", |g| g.phase.name())
	}

	fn guess(&mut self, k: &PlayerKey, text: &str) -> Result<GuessResult, WebError> {
		let (now, wall) = (self.now, self.wall());
		self.e.guess(k, text, now, wall, Lang::Fr)
	}

	fn join(&mut self, k: &PlayerKey, name: &str) -> Result<String, WebError> {
		let (now, wall) = (self.now, self.wall());
		self.e.join(k, name, &[], now, wall, Lang::Fr)
	}

	fn says(&self) -> Vec<String> {
		self.fx.iter().filter_map(|f| if let Effect::Say(s) = f { Some(s.clone()) } else { None }).collect()
	}

	fn has(&self, pred: impl Fn(&Effect) -> bool) -> bool {
		self.fx.iter().any(pred)
	}

	/// Plays until phase `phase` (60 s at most).
	fn until(&mut self, phase: &str, polling: &[PlayerKey]) {
		for _ in 0..3000 {
			if self.phase() == phase {
				return;
			}
			self.serve();
			self.run(100, polling);
		}
		panic!("phase \"{}\" never reached in 5 minutes (current: {})", phase, self.phase());
	}
}

fn arthur() -> PlayerKey {
	PlayerKey::Uid(UID_A.into())
}
fn merlin() -> PlayerKey {
	PlayerKey::Uid(UID_M.into())
}
fn perceval() -> PlayerKey {
	PlayerKey::Uid(UID_P.into())
}

fn actor(key: PlayerKey, admin: bool, owner: bool) -> Actor {
	Actor { key, name: "Quelqu'un".into(), is_admin: admin, is_owner: owner }
}

#[test]
fn full_game() {
	let mut t = T::new();
	assert_eq!(t.start(2, 120, 10), 2);
	// Opening: two preparations, announcement.
	let prepares = t.fx.iter().filter(|f| matches!(f, Effect::Prepare { .. })).count();
	assert_eq!(prepares, 2, "rounds 1 and 2 prepared during the lobby");
	assert!(t.says()[0].starts_with("[b]Blind test dans 2 minutes ![/b] 2 manche(s) de 30 s, lancé par Arthur."));
	assert_eq!(t.phase(), "lobby");
	let b = t.e.brief().unwrap();
	assert_eq!((b.phase, b.round, b.rounds, b.players, b.stage(Lang::Fr)), ("lobby", 0, 2, 1, "salle d'attente".to_string()));
	t.serve();
	t.tick();
	assert!(t.poll(&arthur()).first_ready);
	// Automatic start at the end of the lobby.
	t.run(120_000, &[arthur()]);
	assert_eq!(t.phase(), "countdown");
	t.take();
	t.run(3_000, &[arthur()]);
	assert_eq!(t.phase(), "round");
	assert!(t.has(|f| matches!(f, Effect::StartExcerpt { .. })));
	assert_eq!(t.e.brief().unwrap().stage(Lang::Fr), "manche 1/2");
	t.take();
	// Ends when time runs out.
	t.run(30_000, &[arthur()]);
	assert_eq!(t.phase(), "reveal");
	let say = t.says();
	assert_eq!(say[0], "Manche 1/2 : [b]Daft Punk — Get Lucky[/b] (feat. Pharrell Williams).");
	t.take();
	// Fade-out 0.8 s before the end of the reveal.
	t.run(4_100, &[arthur()]);
	assert!(!t.has(|f| matches!(f, Effect::FadeOut)));
	t.run(100, &[arthur()]);
	assert!(t.has(|f| matches!(f, Effect::FadeOut)), "fade at ends − 0.8 s");
	assert_eq!(t.phase(), "reveal");
	t.take();
	t.run(800, &[arthur()]);
	assert!(t.has(|f| matches!(f, Effect::DropExcerpt { .. })));
	assert_eq!(t.phase(), "countdown");
	assert!(t.poll(&arthur()).previous_reveal.is_some(), "previous round during the countdown");
	t.until("round", &[arthur()]);
	t.take();
	t.run(30_000, &[arthur()]);
	t.run(5_000, &[arthur()]);
	// End of the game.
	assert_eq!(t.phase(), "idle");
	assert!(t.has(|f| matches!(f, Effect::FadeOut)));
	assert!(t.has(|f| matches!(f, Effect::Restore { .. })));
	let record = t.fx.iter().find_map(|f| if let Effect::Record(r) = f { Some(r.clone()) } else { None }).unwrap();
	assert_eq!((record.played, record.rounds, record.aborted), (2, 2, false));
	assert_eq!(record.players.len(), 1);
	assert_eq!(record.players[0].key, format!("uid:{}", UID_A));
	assert_eq!(record.tracks.len(), 2);
	let v = t.poll(&arthur());
	assert_eq!(v.phase, "finished");
	let last = v.last_result.unwrap();
	assert_eq!(last.rounds.len(), 2);
	assert!(last.standings[0].is_me);
	assert!(t.says().iter().any(|s| s == "[b]Fin du blind test ![/b] Personne n'a marqué de point."), "{:?}", t.says());
	// Result kept for 10 minutes.
	t.run(600_100, &[]);
	assert_eq!(t.poll(&arthur()).phase, "idle");
}

#[test]
fn no_lobby_and_early_go() {
	let mut t = T::new();
	t.start(3, 0, 10);
	assert_eq!(t.phase(), "loading");
	assert!(t.says()[0].starts_with("[b]Blind test ![/b] 3 manche(s)"));
	t.serve();
	t.tick();
	assert_eq!(t.phase(), "countdown");

	// "C'est parti" before the excerpt is ready: loading.
	let mut t = T::new();
	t.start(3, 60, 10);
	let (now, wall) = (t.now, t.wall());
	let (msg, _) = t.e.skip(&actor(arthur(), false, false), &SkipAt::default(), now, wall, Lang::Fr).unwrap();
	assert_eq!(msg, "C'est parti !");
	assert_eq!(t.phase(), "loading");
	t.serve();
	t.tick();
	assert_eq!(t.phase(), "countdown");
	// "dans 30 secondes" announcement.
	let mut t = T::new();
	t.e.start(settings(3, 30), (0..5).map(candidate).collect(), launcher(UID_A, "Arthur"), t.now, 0, Lang::Fr)
		.map(|(_, fx)| t.fx.extend(fx))
		.unwrap();
	assert!(t.says()[0].starts_with("[b]Blind test dans 30 secondes ![/b]"));
}

#[test]
fn early_end_when_engaged_players_found_everything() {
	let mut t = T::new();
	t.start(3, 0, 10);
	t.join(&merlin(), "Merlin").unwrap();
	t.join(&perceval(), "Perceval").unwrap();
	t.until("round", &[arthur(), merlin(), perceval()]);
	// Perceval has joined but never answers: he does not prevent the early end.
	t.run(1_000, &[arthur(), merlin(), perceval()]);
	let r = t.guess(&arthur(), "daft punk get lucky").unwrap();
	assert_eq!(r.found.len(), 2);
	assert!(!r.round_done);
	t.run(600, &[arthur(), merlin(), perceval()]);
	assert_eq!(t.guess(&arthur(), "pharrell williams").unwrap().found.len(), 1);
	let r = t.guess(&merlin(), "get lucky daft punk").unwrap();
	assert!(!r.round_done);
	t.run(600, &[arthur(), merlin(), perceval()]);
	let r = t.guess(&merlin(), "pharrell williams").unwrap();
	assert!(r.round_done);
	t.run(100, &[arthur(), merlin(), perceval()]);
	assert_eq!(t.phase(), "reveal");
}

#[test]
fn skip_in_each_phase() {
	let mut t = T::new();
	t.start(4, 60, 10);
	t.serve();
	t.tick();
	let owner = actor(PlayerKey::Session("s1".into()), true, true);
	let skip = |t: &mut T, a: &Actor| {
		let (now, wall) = (t.now, t.wall());
		t.e.skip(a, &SkipAt::default(), now, wall, Lang::Fr).map(|(msg, fx)| {
			t.fx.extend(fx);
			msg
		})
	};
	// Lobby: start (excerpt ready → countdown).
	assert_eq!(skip(&mut t, &owner).unwrap(), "C'est parti !");
	assert_eq!(t.phase(), "countdown");
	// Countdown: the round starts right away.
	assert_eq!(skip(&mut t, &owner).unwrap(), "La manche commence.");
	assert_eq!(t.phase(), "round");
	// Too early for the launcher, allowed for the password session.
	let e = skip(&mut t, &actor(arthur(), false, false)).unwrap_err();
	assert_eq!((e.status, e.code), (StatusCode::CONFLICT, Some("too_early")));
	assert!(t.poll(&arthur()).skip_available_at.is_some());
	t.run(5_000, &[arthur()]);
	assert!(t.poll(&arthur()).skip_available_at.is_none());
	assert_eq!(skip(&mut t, &actor(arthur(), false, false)).unwrap(), "Manche passée.");
	assert_eq!(t.phase(), "reveal");
	assert!(t.says().iter().any(|s| s.ends_with(" Manche passée par Arthur.")), "{:?}", t.says());
	assert!(t.poll(&arthur()).feed.iter().any(|f| f.text == "Manche passée par Arthur."));
	assert_eq!(t.poll(&arthur()).reveal.unwrap().skipped_by.as_deref(), Some("Arthur"));
	// Click targeting round 1, arriving during its reveal: refused, the reveal goes on.
	let late = SkipAt { round: Some(1), phase: Some("round".into()) };
	let (now, wall) = (t.now, t.wall());
	let e = t.e.skip(&owner, &late, now, wall, Lang::Fr).unwrap_err();
	assert_eq!((e.status, e.code), (StatusCode::CONFLICT, Some("phase_changed")));
	let e = t.e.skip(&owner, &SkipAt { round: Some(2), phase: Some("reveal".into()) }, now, wall, Lang::Fr).unwrap_err();
	assert_eq!(e.code, Some("phase_changed"), "other round");
	assert_eq!(t.phase(), "reveal");
	assert_eq!(t.poll(&arthur()).round, 1);
	// Reveal: immediate fade-out and next round.
	t.take();
	let (msg, fx) = t.e.skip(&owner, &SkipAt { round: Some(1), phase: Some("reveal".into()) }, now, wall, Lang::Fr).unwrap();
	t.fx.extend(fx);
	assert_eq!(msg, "Manche suivante.");
	assert!(t.has(|f| matches!(f, Effect::FadeOut)));
	assert!(t.has(|f| matches!(f, Effect::DropExcerpt { .. })));
	assert!(matches!(t.phase(), "countdown" | "loading"));
	// Password session: no 5 s delay.
	t.until("round", &[arthur()]);
	assert!(skip(&mut t, &owner).is_ok());
	assert_eq!(t.phase(), "reveal");
	// An ordinary player cannot skip, an administrator can.
	t.join(&merlin(), "Merlin").unwrap();
	assert_eq!(skip(&mut t, &actor(merlin(), false, false)).unwrap_err().code, Some("forbidden"));
	assert!(skip(&mut t, &actor(merlin(), true, false)).is_ok());
}

#[test]
fn skip_while_loading() {
	let prepares = |fx: &[Effect]| -> Vec<(u64, u64)> {
		fx.iter().filter_map(|f| if let Effect::Prepare { game, slot, .. } = f { Some((*game, *slot)) } else { None }).collect()
	};
	let mut t = T::new();
	t.start(10, 0, 20);
	assert_eq!(t.phase(), "loading");
	let first = prepares(&t.take());
	assert_eq!(first.len(), PREPARE_AHEAD);
	// Preparations that never answer: each "Passer" (skip) removes the head excerpt, but its
	// preparation goes on and keeps its place under the cap.
	let mut fx = Vec::new();
	for _ in 0..6 {
		let (now, wall) = (t.now, t.wall());
		let (msg, more) = t.e.skip(&actor(arthur(), false, false), &SkipAt::default(), now, wall, Lang::Fr).unwrap();
		assert_eq!(msg, "Titre suivant.");
		fx.extend(more);
	}
	assert!(prepares(&fx).is_empty(), "never more than {} preparations in progress", PREPARE_AHEAD);
	assert_eq!(t.phase(), "loading");
	let g = t.e.game.as_ref().unwrap();
	assert_eq!(g.failures_in_row, 0, "a skip is not a failure");
	assert_eq!(g.preparing(), PREPARE_AHEAD);
	// Result of an abandoned preparation: ignored, the next candidate takes its place.
	let (game, slot) = first[0];
	let p = Prepared { info_json: Some("/tmp/x.json".into()), ..prepared(answer("A", "B", &[])) };
	let fx = t.e.on_prepared(game, slot, Ok(p), t.now, 0);
	assert_eq!(prepares(&fx).len(), 1, "next candidate");
	assert!(fx.iter().any(|f| matches!(f, Effect::DropExcerpt { slot: s, .. } if *s == slot)), "info file deleted");
	assert!(!fx.iter().any(|f| matches!(f, Effect::SpawnExcerpt(_))));
	t.fx.extend(fx.into_iter().filter(|f| matches!(f, Effect::Prepare { .. })));
	let fx = t.e.on_prepared(game, first[1].1, Err("trop long".into()), t.now, 0);
	assert_eq!(prepares(&fx).len(), 1);
	let g = t.e.game.as_ref().unwrap();
	assert_eq!((g.preparing(), g.failures_in_row), (PREPARE_AHEAD, 0));
	// The game resumes normally with the new candidates.
	t.fx.extend(fx);
	t.until("round", &[arthur()]);
}

#[test]
fn stop_and_no_game() {
	let mut t = T::new();
	let (now, wall) = (t.now, t.wall());
	assert_eq!(
		t.e.skip(&actor(arthur(), true, false), &SkipAt::default(), now, wall, Lang::Fr).unwrap_err().code,
		Some("no_game")
	);
	assert_eq!(t.e.stop(&actor(arthur(), true, false), now, wall, Lang::Fr).unwrap_err().code, Some("no_game"));
	t.start(3, 0, 10);
	t.until("round", &[arthur()]);
	t.run(30_000, &[arthur()]);
	t.take();
	let (now, wall) = (t.now, t.wall());
	let fx = t.e.stop(&actor(arthur(), false, false), now, wall, Lang::Fr).unwrap();
	assert!(matches!(fx[0], Effect::FadeOut));
	let rec = fx.iter().find_map(|f| if let Effect::Record(r) = f { Some(r) } else { None }).unwrap();
	assert!(rec.aborted);
	assert_eq!(rec.played, 1);
	assert!(fx.iter().any(|f| matches!(f, Effect::Restore { .. })));
	assert!(!t.e.is_running());
	let v = t.poll(&arthur());
	assert_eq!(v.last_result.unwrap().reason.as_deref(), Some("Partie arrêtée par Arthur."));
	// Stopped before any reveal: nothing is recorded.
	let mut t = T::new();
	t.start(3, 0, 10);
	let fx = t.e.abort("Arrêt du bot.", t.now, 0);
	assert!(!fx.iter().any(|f| matches!(f, Effect::Record(_))));
	assert!(fx.iter().any(|f| matches!(f, Effect::Restore { .. })));
}

#[test]
fn preparation_failures() {
	let mut t = T::new();
	t.start(3, 0, 20);
	// Failure: next candidate.
	let fx = t.take();
	let slots: Vec<(u64, u64)> =
		fx.iter().filter_map(|f| if let Effect::Prepare { game, slot, .. } = f { Some((*game, *slot)) } else { None }).collect();
	let (game, first) = slots[0];
	let more = t.e.on_prepared(game, first, Err("introuvable".into()), t.now, 0);
	assert_eq!(more.iter().filter(|f| matches!(f, Effect::Prepare { .. })).count(), 1);
	assert!(t.poll(&arthur()).feed.iter().any(|f| f.text == "Un titre illisible a été remplacé."));
	// Wrong game or unknown excerpt: ignored.
	assert!(t.e.on_prepared(game + 1, slots[1].1, Err("x".into()), t.now, 0).is_empty());
	// Five failures in a row: stop.
	let mut pending: Vec<u64> =
		more.iter().filter_map(|f| if let Effect::Prepare { slot, .. } = f { Some(*slot) } else { None }).collect();
	pending.push(slots[1].1);
	let mut all = Vec::new();
	for _ in 0..4 {
		let s = pending.remove(0);
		let fx = t.e.on_prepared(game, s, Err("illisible".into()), t.now, 0);
		pending.extend(fx.iter().filter_map(|f| if let Effect::Prepare { slot, .. } = f { Some(*slot) } else { None }));
		all.extend(fx);
	}
	assert!(!t.e.is_running());
	assert!(all.iter().any(|f| matches!(f, Effect::Restore { .. })));
	assert!(t.poll(&arthur()).last_result.unwrap().reason.unwrap().starts_with("Plus assez de titres lisibles"));

	// Excerpt not ready 45 s after decoding started: failure.
	let mut t = T::new();
	t.start(3, 0, 20);
	let fx = t.take();
	for f in fx {
		if let Effect::Prepare { game, slot, .. } = f {
			let p = prepared(answer("Toxic", "Britney Spears", &[]));
			let more = t.e.on_prepared(game, slot, Ok(p), t.now, 0);
			assert!(
				matches!(&more[0], Effect::SpawnExcerpt(s) if s.slot == slot && s.secs == 36 && s.ready_frames == 1750 && s.min_frames == 1600)
			);
		}
	}
	t.run(45_100, &[arthur()]);
	assert!(t.has(|f| matches!(f, Effect::DropExcerpt { .. })));
	assert_eq!(t.e.game.as_ref().unwrap().failures_in_row, 2);
}

#[test]
fn pool_exhausted_ends_normally() {
	let mut t = T::new();
	// 3 tracks, 3 rounds, but the last one cannot be prepared.
	t.start(3, 0, 3);
	t.until("round", &[arthur()]);
	let fx = t.take();
	for f in fx {
		if let Effect::Prepare { game, slot, .. } = f {
			let more = t.e.on_prepared(game, slot, Err("x".into()), t.now, 0);
			t.fx.extend(more);
		}
	}
	t.serve();
	t.run(36_000, &[arthur()]);
	t.until("idle", &[arthur()]);
	let v = t.poll(&arthur());
	let last = v.last_result.unwrap();
	assert!(!last.aborted);
	assert_eq!(last.reason.as_deref(), Some("Plus de titres disponibles : la partie s'arrête après 2 manche(s)."));
}

#[test]
fn empty_channel_and_disconnection() {
	let mut t = T::new();
	t.start(3, 120, 10);
	t.listeners = None;
	t.run(40_000, &[arthur()]);
	assert!(t.e.is_running(), "listeners None: no decision");
	t.listeners = Some(0);
	t.run(30_000, &[arthur()]);
	assert!(t.e.is_running());
	t.run(200, &[arthur()]);
	assert!(!t.e.is_running());
	assert_eq!(t.poll(&arthur()).message.as_deref(), Some("Plus personne dans le canal du bot."));

	// 4 s outage: deadlines shifted.
	let mut t = T::new();
	t.start(3, 120, 10);
	let ends = t.poll(&arthur()).phase_ends_at.unwrap();
	t.connected = false;
	t.run(4_000, &[]);
	assert!(t.e.is_running());
	t.connected = true;
	t.run(100, &[arthur()]);
	let v = t.poll(&arthur());
	assert!(v.phase_ends_at.unwrap() >= ends + 4_000, "time given back");
	assert!(v.feed.iter().any(|f| f.text == "Coupure TeamSpeak de 4 s : le temps a été rendu."));
	// 11 s outage: stop.
	t.connected = false;
	t.run(11_000, &[]);
	assert!(!t.e.is_running());
	assert_eq!(t.poll(&arthur()).message.as_deref(), Some(msg_disconnected(Lang::Fr)));
}

#[test]
fn launcher_absence() {
	// TeamSpeak launcher out of the channel for 60 s.
	let mut t = T::new();
	t.start(3, 300, 10);
	t.join(&merlin(), "Merlin").unwrap();
	assert!(!t.poll(&merlin()).can_control);
	t.in_channel.remove(UID_A);
	t.run(59_000, &[merlin()]);
	assert!(!t.poll(&merlin()).can_control);
	t.run(1_100, &[merlin()]);
	let v = t.poll(&merlin());
	assert!(v.can_control);
	assert!(v.feed.iter().any(|f| f.text == msg_launcher_gone(Lang::Fr)));
	let (now, wall) = (t.now, t.wall());
	assert!(t.e.skip(&actor(merlin(), false, false), &SkipAt::default(), now, wall, Lang::Fr).is_ok());
	// The launcher comes back.
	t.in_channel.insert(UID_A.into());
	t.tick();
	assert!(!t.poll(&merlin()).can_control);

	// Password launcher that has not polled for 60 s.
	let mut t = T::new();
	let owner = PlayerKey::Session("abcd".into());
	let l = Launcher { key: owner.clone(), name: "Admin".into() };
	let (_, fx) = t.e.start(settings(3, 300), (0..10).map(candidate).collect(), l, t.now, 0, Lang::Fr).unwrap();
	t.fx.extend(fx);
	t.join(&merlin(), "Merlin").unwrap();
	t.run(30_000, &[owner.clone(), merlin()]);
	assert!(!t.poll(&merlin()).can_control);
	t.run(60_100, &[merlin()]);
	assert!(t.poll(&merlin()).can_control);
}

#[test]
fn registration_rules() {
	let mut t = T::new();
	let others = vec![fold("Lancelot")];
	assert_eq!(t.e.join(&merlin(), "Merlin", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("no_game"));
	t.start(3, 60, 10);
	// The launcher is registered by `start`.
	assert_eq!(t.poll(&arthur()).me.unwrap().name, "Arthur");
	assert_eq!(t.e.join(&merlin(), "  ARTHUR ", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("name_taken"));
	assert_eq!(t.e.join(&merlin(), "lancelot", &others, t.now, 0, Lang::Fr).unwrap_err().message, msg_name_other(Lang::Fr));
	assert_eq!(t.e.join(&merlin(), "", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("invalid"));
	assert_eq!(t.e.join(&merlin(), "---", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("invalid"));
	assert_eq!(t.e.join(&merlin(), &"x".repeat(25), &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("invalid"));
	assert_eq!(t.e.join(&merlin(), "Mer\u{7}lin", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("invalid"));
	assert_eq!(
		t.e.join(&merlin(), "Merlin   l'Enchanteur", &[], t.now, 0, Lang::Fr).unwrap(),
		"Tu joues sous le nom « Merlin l'Enchanteur »."
	);
	// Nickname change before round 1.
	assert!(t.e.join(&merlin(), "Merlin", &[], t.now, 0, Lang::Fr).is_ok());
	assert_eq!(t.e.brief().unwrap().players, 2);
	t.until("round", &[arthur(), merlin()]);
	assert_eq!(t.e.join(&merlin(), "Myrddin", &[], t.now, 0, Lang::Fr).unwrap_err().code, Some("already_joined"));
	assert!(t.e.join(&merlin(), "merlin", &[], t.now, 0, Lang::Fr).is_ok(), "same nickname: nothing changes");
	// Joining during a round: the round counts.
	t.join(&perceval(), "Perceval").unwrap();
	let v = t.poll(&perceval());
	assert_eq!(v.players.iter().find(|p| p.is_me).unwrap().rounds_played, 1);
}

#[test]
fn guess_limits_and_errors() {
	let mut t = T::new();
	t.start(3, 60, 10);
	assert_eq!(t.guess(&merlin(), "x").unwrap_err().code, Some("not_player"));
	let e = t.guess(&arthur(), "get lucky").unwrap_err();
	assert_eq!((e.code, e.message.as_str()), (Some("not_round"), "Attends le début de la manche."));
	assert_eq!(t.guess(&arthur(), "").unwrap_err().code, Some("invalid"));
	assert_eq!(t.guess(&arthur(), &"a ".repeat(11)).unwrap_err().code, Some("invalid"));
	t.until("round", &[arthur()]);
	assert!(t.guess(&arthur(), "rien").unwrap().found.is_empty());
	let e = t.guess(&arthur(), "rien").unwrap_err();
	assert_eq!((e.status, e.code, e.message.as_str()), (StatusCode::TOO_MANY_REQUESTS, Some("rate_limited"), "Doucement !"));
	for _ in 0..19 {
		t.advance(500);
		assert!(t.guess(&arthur(), "rien").is_ok());
	}
	t.advance(500);
	let e = t.guess(&arthur(), "get lucky").unwrap_err();
	assert_eq!(e.message, "Plus d'essais pour cette manche.");
	assert!(e.retry_in.is_some());
	// 10 s have elapsed since the start of the round.
	t.run(20_000, &[arthur()]);
	assert_eq!(t.phase(), "reveal");
	assert_eq!(t.guess(&arthur(), "get lucky").unwrap_err().message, "La manche est terminée.");
}

#[test]
fn scoring_and_frozen_n() {
	let mut t = T::new();
	t.start(4, 0, 10);
	t.join(&merlin(), "Merlin").unwrap();
	t.join(&perceval(), "Perceval").unwrap();
	let all = [arthur(), merlin(), perceval()];
	t.until("round", &all);
	// Round 1: all active players count (N = 3).
	assert_eq!(t.e.game.as_ref().unwrap().current.as_ref().unwrap().n, 3);
	t.run(6_000, &all);
	let r = t.guess(&arthur(), "get lucky").unwrap();
	// t ≈ 0.2 → 90 points; first out of 3 → +33.
	assert_eq!((r.found[0].time_points, r.found[0].bonus, r.found[0].rank, r.found[0].points), (90, 33, 1, 123));
	// Tie within 150 ms.
	t.advance(100);
	let r = t.guess(&merlin(), "get lucky").unwrap();
	assert_eq!(r.found[0].rank, 1);
	assert_eq!(r.found[0].bonus, 33);
	t.advance(100);
	let r = t.guess(&perceval(), "get lucky").unwrap();
	assert_eq!(r.found[0].rank, 3);
	assert_eq!(r.found[0].bonus, 0);
	// Already found: nothing new, but reported.
	t.advance(600);
	let r = t.guess(&arthur(), "daft punk get lucky").unwrap();
	assert_eq!(r.found.len(), 1);
	assert_eq!(r.found[0].kind, Kind::Artist);
	assert_eq!(r.already.len(), 1);
	assert_eq!(r.already[0].kind, Kind::Title);
	// During the round, nothing reveals the answer: neither to a spectator, nor to the players
	// beyond what they have found.
	let json = serde_json::to_string(&t.poll(&PlayerKey::Uid("spectateur".into()))).unwrap();
	for secret in ["Get Lucky", "Daft Punk", "Pharrell", "secret-link", "exemple.fr"] {
		assert!(!json.contains(secret), "{} visible during the round: {}", secret, json);
	}
	let json = serde_json::to_string(&t.poll(&merlin())).unwrap();
	for secret in ["Daft Punk", "Pharrell", "secret-link"] {
		assert!(!json.contains(secret), "{} visible during the round: {}", secret, json);
	}
	// Merlin sees the title he found, not the rest.
	let v = t.poll(&merlin());
	assert_eq!(v.slots[0].label.as_deref(), Some("Get Lucky"));
	assert!(v.slots[1].label.is_none());
	assert_eq!(v.slots[0].finders, 3);
	let arthur_view = v.players.iter().find(|p| p.name == "Arthur").unwrap();
	assert_eq!(arthur_view.round_found, vec![Kind::Title, Kind::Artist]);
	// Nor does the Snapshot brief.
	let brief = serde_json::to_string(&t.e.brief()).unwrap();
	assert!(!brief.contains("Lucky") && !brief.contains("round_secs"));
	// 6.8 s elapsed: the round ends at 30 s.
	t.run(23_200, &all);
	assert_eq!(t.phase(), "reveal");
	let json = serde_json::to_string(&t.poll(&merlin())).unwrap();
	for secret in ["Daft Punk", "Pharrell Williams", "Get Lucky", "secret-link"] {
		assert!(json.contains(secret), "{} missing from the reveal", secret);
	}
	// Round 2: everyone answered in round 1.
	t.until("round", &all);
	assert_eq!(t.e.game.as_ref().unwrap().current.as_ref().unwrap().n, 3);
	t.run(31_000, &all);
	t.until("round", &all);
	// Round 3: Merlin and Perceval only answered in round 1 (two rounds earlier): counted.
	assert_eq!(t.e.game.as_ref().unwrap().current.as_ref().unwrap().n, 3);
	t.run(31_000, &all);
	t.until("round", &all);
	// Round 4: nobody answered during rounds 2 and 3; N is at least 1.
	assert_eq!(t.e.game.as_ref().unwrap().current.as_ref().unwrap().n, 1);
}

#[test]
fn silent_player_does_not_raise_bonus() {
	let mut t = T::new();
	t.start(3, 0, 10);
	t.join(&merlin(), "Merlin").unwrap();
	let all = [arthur(), merlin()];
	t.until("round", &all);
	t.run(1_000, &all);
	t.guess(&arthur(), "get lucky").unwrap();
	t.run(30_000, &all);
	t.until("round", &all);
	// Merlin, registered and active, never answered: only Arthur counts, no bonus.
	assert_eq!(t.e.game.as_ref().unwrap().current.as_ref().unwrap().n, 1);
	t.run(1_000, &all);
	let r = t.guess(&arthur(), "get lucky").unwrap();
	assert_eq!(r.found[0].bonus, 0);
}

#[test]
fn idle_rounds_stop_the_game() {
	let mut t = T::new();
	t.start(10, 0, 20);
	t.until("idle", &[]);
	let v = t.poll(&arthur());
	assert_eq!(v.message.as_deref(), Some("Plus aucun joueur."));
	assert_eq!(v.last_result.unwrap().rounds_played, 2, "stopped after two rounds without an active player");
}

#[test]
fn interrupted_excerpt_reveals() {
	let mut t = T::new();
	t.start(3, 0, 10);
	t.until("round", &[arthur()]);
	let slot = t.e.game.as_ref().unwrap().current.as_ref().unwrap().slot;
	t.run(2_000, &[arthur()]);
	t.events.push((slot, ExcerptEvent::Ended));
	t.tick();
	assert_eq!(t.phase(), "reveal");
	assert!(t.poll(&arthur()).feed.iter().any(|f| f.text == "L'extrait s'est interrompu : réponse révélée."));
}

#[test]
fn final_podium_only_when_someone_scored() {
	let mut t = T::new();
	t.start(1, 0, 10);
	t.until("round", &[arthur()]);
	assert!(t.guess(&arthur(), "get lucky").unwrap().ok);
	t.until("idle", &[arthur()]);
	let says = t.says();
	let end = says.iter().find(|s| s.starts_with("[b]Fin du blind test ![/b]")).expect("annonce de fin");
	assert!(end.contains(" 1. Arthur (") && end.ends_with("Classement complet sur le tableau de bord."), "{}", end);
}

#[test]
fn say_texts_are_escaped() {
	let mut t = T::new();
	let l = launcher(UID_A, "[URL=http://x]Arthur[/URL]");
	let (_, fx) = t.e.start(settings(3, 0), (0..10).map(candidate).collect(), l, t.now, 0, Lang::Fr).unwrap();
	t.fx.extend(fx);
	t.answers.push_back(answer("[b]Titre[/b]", "[color=red]Moi[/color]", &["[i]Invité[/i]"]));
	t.until("round", &[arthur()]);
	t.run(30_000, &[arthur()]);
	assert_eq!(t.phase(), "reveal");
	let fx = t.e.abort("Arrêt [b]du bot[/b].", t.now, 0);
	t.fx.extend(fx);
	let says = t.says();
	assert!(says.len() >= 3, "{:?}", says);
	for s in &says {
		for injected in ["[URL", "[color=red]Moi", "[b]Titre", "[i]Invit", "[b]du bot"] {
			assert!(!s.contains(injected), "{}", s);
		}
	}
	assert!(says[0].contains("(URL=http://x)Arthur(/URL)"));
	assert!(says.iter().any(|s| s.contains("(b)Titre(/b)") && s.contains("(color=red)Moi(/color)")));
}

#[test]
fn locks_and_brief() {
	let mut t = T::new();
	assert!(!t.e.playlist_locked("0123456789ab", None));
	t.start(3, 0, 10);
	assert!(t.e.playlist_locked("0123456789ab", None));
	assert!(t.e.playlist_locked("ffffffffffff", Some("https://open.spotify.com/playlist/abc")));
	assert!(!t.e.playlist_locked("ffffffffffff", Some("")));
	assert!(t.e.uses_source("https://open.spotify.com/playlist/abc"));
	assert!(!t.e.uses_source("https://open.spotify.com/playlist/xyz"));
	assert_eq!(t.e.brief().unwrap().playlists, vec!["0123456789ab".to_string()]);
	// Second launch refused.
	let e =
		t.e.start(settings(3, 0), (0..10).map(candidate).collect(), launcher(UID_M, "Merlin"), t.now, 0, Lang::Fr).unwrap_err();
	assert_eq!((e.code, e.message.as_str()), (Some("blindtest_running"), msg_already(Lang::Fr)));
	// Pool too small; number of rounds reduced.
	let mut e2 = Engine::default();
	assert_eq!(
		e2.start(settings(3, 0), (0..2).map(candidate).collect(), launcher(UID_M, "M"), t.now, 0, Lang::Fr).unwrap_err().code,
		Some("invalid")
	);
	assert_eq!(
		e2.start(settings(10, 0), (0..7).map(candidate).collect(), launcher(UID_M, "M"), t.now, 0, Lang::Fr).unwrap().0,
		7
	);
}

#[test]
fn formatting() {
	assert_eq!(fmt_points(1240, Lang::Fr), "1 240");
	assert_eq!(fmt_points(980, Lang::Fr), "980");
	assert_eq!(fmt_points(1_000_000, Lang::Fr), "1 000 000");
	assert_eq!(fmt_wait(120, Lang::Fr), "2 minutes");
	assert_eq!(fmt_wait(60, Lang::Fr), "1 minute");
	assert_eq!(fmt_wait(30, Lang::Fr), "30 secondes");
	assert_eq!(fmt_wait(90, Lang::Fr), "1 min 30");
	assert_eq!(fmt_points(1_000_000, Lang::En), "1,000,000");
	assert_eq!(fmt_points(980, Lang::En), "980");
	assert_eq!(fmt_wait(30, Lang::En), "30 seconds");
	assert_eq!(fmt_wait(1, Lang::En), "1 second");
	assert_eq!(fmt_wait(120, Lang::En), "2 minutes");
	assert_eq!(fmt_wait(90, Lang::En), "1 min 30");
	let en: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101, 111].iter().map(|&r| ordinal(r, Lang::En)).collect();
	assert_eq!(en, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "101st", "111th"]);
	assert_eq!((ordinal(1, Lang::Fr), ordinal(2, Lang::Fr)), ("1er".to_string(), "2e".to_string()));
	assert_eq!(kind_label(Kind::Feat, Lang::Fr), "un featuring");
	assert_eq!(kind_label(Kind::Feat, Lang::En), "a featured artist");
}

/// The engine in English: chat lines, feed and end of game in the bot language, answers to
/// requests in the request language. Every text is checked against French words.
#[test]
fn english_game() {
	use crate::i18n::tests::assert_english;
	let mut t = T::new();
	t.e.set_lang(Lang::En);
	let pool = (0..10).map(candidate).collect();
	let (now, wall) = (t.now, t.wall());
	let (_, fx) = t.e.start(settings(2, 90), pool, launcher(UID_A, "Arthur"), now, wall, Lang::En).unwrap();
	t.fx.extend(fx);
	assert_eq!(
		t.says()[0],
		"[b]Blind test in 1 min 30![/b] 2 rounds of 30 s, started by Arthur. Join the game on the dashboard, \"Blind test\" \
		 page. The music will resume afterwards."
	);
	let mut texts: Vec<String> = Vec::new();
	let joined = t.e.join(&merlin(), "Merlin", &[], now, wall, Lang::En).unwrap();
	assert_eq!(joined, "You are playing as \"Merlin\".");
	texts.push(joined);
	let err = |r: Result<String, WebError>| r.unwrap_err().message;
	texts.push(err(t.e.join(&perceval(), "merlin", &[], now, wall, Lang::En)));
	texts.push(err(t.e.join(&perceval(), "lancelot", &[fold("Lancelot")], now, wall, Lang::En)));
	texts.push(err(t.e.join(&perceval(), "", &[], now, wall, Lang::En)));
	texts.push(t.e.guess(&perceval(), "x", now, wall, Lang::En).unwrap_err().message);
	texts.push(t.e.guess(&merlin(), "x", now, wall, Lang::En).unwrap_err().message);
	let merlin_skip = |t: &mut T| {
		let (now, wall) = (t.now, t.wall());
		t.e.skip(&actor(merlin(), false, false), &SkipAt::default(), now, wall, Lang::En).unwrap_err().message
	};
	texts.push(merlin_skip(&mut t));
	texts.push(t.e.stop(&actor(merlin(), false, false), now, wall, Lang::En).unwrap_err().message);
	let stale = SkipAt { round: Some(3), phase: None };
	texts.push(t.e.skip(&actor(arthur(), false, false), &stale, now, wall, Lang::En).unwrap_err().message);
	assert_eq!(t.e.brief().unwrap().stage(Lang::En), "lobby");
	let (msg, fx) = t.e.skip(&actor(arthur(), false, false), &SkipAt::default(), now, wall, Lang::En).unwrap();
	assert_eq!(msg, "Here we go!");
	t.fx.extend(fx);
	t.until("round", &[arthur(), merlin()]);
	assert_eq!(t.e.brief().unwrap().stage(Lang::En), "round 1/2");
	let (now, wall) = (t.now, t.wall());
	texts.push(t.e.skip(&actor(arthur(), false, false), &SkipAt::default(), now, wall, Lang::En).unwrap_err().message);
	assert!(t.e.guess(&merlin(), "daft punk", now, wall, Lang::En).unwrap().ok);
	texts.push(t.e.guess(&merlin(), "?!", now, wall, Lang::En).unwrap_err().message);
	texts.push(t.e.guess(&merlin(), "lucky", now, wall, Lang::En).unwrap_err().message);
	t.run(30_000, &[arthur(), merlin()]);
	assert_eq!(t.phase(), "reveal");
	let (now, wall) = (t.now, t.wall());
	texts.push(t.e.guess(&merlin(), "get lucky", now, wall, Lang::En).unwrap_err().message);
	let reveal = t.says().into_iter().find(|s| s.starts_with("Round 1/2")).unwrap();
	assert!(
		reveal.starts_with("Round 1/2: [b]Daft Punk — Get Lucky[/b] (feat. Pharrell Williams). Leading: Merlin ("),
		"{}",
		reveal
	);
	let feed: Vec<String> = t.poll(&arthur()).feed.into_iter().map(|f| f.text).collect();
	assert_eq!(feed[0], "Game started by Arthur.");
	assert!(feed.contains(&"Merlin joined the game.".to_string()), "{:?}", feed);
	assert!(feed.contains(&"Arthur started the game.".to_string()), "{:?}", feed);
	assert!(feed.contains(&"Merlin found the artist (1st).".to_string()), "{:?}", feed);
	let fx = t.e.stop(&actor(arthur(), false, false), now, wall, Lang::En).unwrap();
	t.fx.extend(fx);
	let end = t.says().into_iter().find(|s| s.starts_with("[b]Blind test stopped.[/b]")).unwrap();
	assert!(end.starts_with("[b]Blind test stopped.[/b] Game stopped by Arthur. 1. Merlin ("), "{}", end);
	assert!(end.ends_with("Full leaderboard on the dashboard."), "{}", end);
	let v = t.poll(&arthur());
	assert_eq!(v.last_result.unwrap().reason.as_deref(), Some("Game stopped by Arthur."));
	texts.extend(t.says());
	texts.extend(feed);
	texts.extend(
		[
			msg_running(Lang::En),
			msg_already(Lang::En),
			msg_no_lyrics(Lang::En),
			msg_no_game(Lang::En),
			msg_disconnected(Lang::En),
			msg_import_locked(Lang::En),
			msg_name_taken(Lang::En),
			msg_name_other(Lang::En),
			msg_launcher_gone(Lang::En),
		]
		.map(String::from),
	);
	for s in &texts {
		assert_english(s);
	}
	assert!(texts.contains(&"Only the host and the bot administrators can skip the round.".to_string()));
	assert!(texts.contains(&"Wait a few seconds before skipping the round.".to_string()));
	assert!(texts.contains(&"The round is over.".to_string()));
}

/// End reasons decided by the engine itself, in English.
#[test]
fn english_endings() {
	use crate::i18n::tests::assert_english;
	let mut t = T::new();
	t.e.set_lang(Lang::En);
	t.start(3, 0, 10);
	t.listeners = Some(0);
	t.run(31_000, &[arthur()]);
	let v = t.poll(&arthur());
	assert_eq!(v.message.as_deref(), Some("Nobody is left in the bot's channel."));
	let end = t.says().into_iter().find(|s| s.starts_with("[b]Blind test stopped")).unwrap();
	assert_eq!(end, "[b]Blind test stopped.[/b] Nobody is left in the bot's channel.");
	assert_english(&end);
	// Language changed during a game: the next lines follow it.
	let mut t = T::new();
	t.start(3, 60, 10);
	t.e.set_lang(Lang::En);
	let (now, wall) = (t.now, t.wall());
	t.e.join(&merlin(), "Merlin", &[], now, wall, Lang::Fr).unwrap();
	let feed: Vec<String> = t.poll(&arthur()).feed.into_iter().map(|f| f.text).collect();
	assert_eq!(feed, ["Partie lancée par Arthur.", "Merlin joined the game."]);
}

/// A game started, skipped and stopped by a password session (stored name
/// `access::OWNER_NAME`): its name is translated in English texts, unchanged in French.
#[test]
fn owner_name_is_shown_translated() {
	use crate::access::OWNER_NAME;
	use crate::i18n::tests::assert_english;
	let owner = PlayerKey::Session("owner-session".into());
	let owner_actor = Actor { key: owner.clone(), name: OWNER_NAME.into(), is_admin: true, is_owner: true };
	for l in [Lang::En, Lang::Fr] {
		let mut t = T::new();
		t.e.set_lang(l);
		let pool = (0..10).map(candidate).collect();
		let (now, wall) = (t.now, t.wall());
		let start = Launcher { key: owner.clone(), name: OWNER_NAME.into() };
		let (_, fx) = t.e.start(settings(3, 60), pool, start, now, wall, l).unwrap();
		t.fx.extend(fx);
		t.e.skip(&owner_actor, &SkipAt::default(), now, wall, l).unwrap();
		t.until("round", std::slice::from_ref(&owner));
		t.run(30_000, std::slice::from_ref(&owner));
		let feed: Vec<String> = t.poll(&owner).feed.into_iter().map(|f| f.text).collect();
		let (now, wall) = (t.now, t.wall());
		let fx = t.e.stop(&owner_actor, now, wall, l).unwrap();
		t.fx.extend(fx);
		let says = t.says();
		let reason = t.poll(&owner).last_result.unwrap().reason.unwrap();
		match l {
			Lang::En => {
				assert!(says[0].contains("started by Administrator."), "{}", says[0]);
				assert_eq!(feed[..2], ["Game started by Administrator.", "Administrator started the game."]);
				assert_eq!(reason, "Game stopped by Administrator.");
				for text in says.iter().chain(&feed).chain([&reason]) {
					assert_english(text);
				}
			}
			Lang::Fr => {
				assert!(says[0].contains("lancé par Administrateur."), "{}", says[0]);
				assert_eq!(feed[..2], ["Partie lancée par Administrateur.", "Administrateur lance la partie."]);
				assert_eq!(reason, "Partie arrêtée par Administrateur.");
			}
		}
	}
}
