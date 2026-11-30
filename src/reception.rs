//! Detecting a per-listener mute of the bot.
//!
//! In TeamSpeak, anyone can mute another client for themselves only (`clientmute` command): the
//! server then stops sending them that client's voice, without telling the muted client. So while
//! the bot is playing, it asks the server from time to time how many voice packets it sent to
//! each listener (`getconnectioninfo`) and compares that to what the bot sent over the same
//! period. The counter also includes the voice of the other people in the channel: the bot
//! receives and counts it too, to take it into account. When the others talked about as much as
//! the bot played, the period is inconclusive and the previous decision stands.
//!
//! The TeamSpeak 6 server answers in two steps: first the counters taken at the previous
//! request, then, right after the acknowledgement, the current ones. They are therefore read on
//! the next second, once both have arrived.
//!
//! Requests are spaced out (at most one per second, each listener about every 5 s) so as never
//! to trigger the server's anti-flood protection. If the server refuses or does not answer,
//! everybody is counted as before.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tsclientlib::{ClientId, MessageHandle};

/// Tolerated gap (as a % of the packets sent by the bot) between what a listener received and
/// what it should have received (the bot's and the server's counters are not read at the same instant).
pub const TOLERANCE_PCT: u64 = 20;
/// Packets sent by the bot (20 ms each) below which a period is too short to judge: one second
/// of sound.
pub const MIN_SENT: u64 = 50;
/// Minimum delay between two requests, across all clients.
const GAP: Duration = Duration::from_millis(900);
/// Minimum delay between two measurements of the same client (5 s, minus loop jitter).
const PER_CLIENT: Duration = Duration::from_millis(4_900);
/// An answer is expected within this delay.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Delay between the server's acknowledgement and reading the counters.
const READ_DELAY: Duration = Duration::from_millis(300);
/// Consecutive failures (no answer, missing data) before giving up for a while: about thirty
/// seconds, more than enough for a silent server to drop the connection (which resets this
/// count).
const MAX_FAILURES: u32 = 6;
/// After a refusal or repeated failures: silently try again after this delay.
const RETRY_AFTER: Duration = Duration::from_secs(600);
/// Maximum number of tracked listeners (crowded channel): the others are counted unchecked.
pub const MAX_FOLLOWED: usize = 30;

/// Counters taken at the same instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
	/// Voice packets received by the listener since it connected (server counter).
	pub received: u64,
	/// Voice packets sent by the bot (bot counter).
	pub sent: u64,
	/// Voice packets from other people received by the bot, except the listener's own (the server
	/// does not send anyone their own voice): what the listener may have received on top of the bot.
	pub others: u64,
}

/// What is known about whether a person receives the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reception {
	/// No measurement yet, or measurement impossible: the person is counted.
	#[default]
	Unknown,
	/// Does receive the bot's voice.
	Receives,
	/// Does not receive the bot's voice: the bot is muted for that person only.
	Blocked,
}

impl Reception {
	/// The person counts as a listener (absent proof to the contrary).
	pub fn counts(self) -> bool {
		self != Reception::Blocked
	}
}

/// Decides reception from two successive readings (`prev`, then `cur`); `last` is the previous
/// decision.
///
/// - No reading (missing data): unknown, the person is counted.
/// - First reading: it serves as the baseline, the previous decision stands.
/// - Listener counter went down (new connection): unknown.
/// - The bot sent too little over the period (or its counter was reset): the previous decision
///   stands.
/// - Otherwise, over the period, the bot sent `sent` packets and the other people `others`.
///   Someone who receives the bot got at least `sent` (plus all or part of the others' voice, if
///   they did not mute them); someone who muted the bot got at most `others`. Within
///   `TOLERANCE_PCT` % of `sent`:
///   - at least `sent` and more than `others`: receives;
///   - at most `others` and less than `sent`: muted;
///   - both at once (the others talked about as much as the bot): impossible to tell, the
///     previous decision stands;
///   - neither (partial reception): receives if it got at least the average of the two.
///
/// Without anyone else's voice, this amounts to receiving at least half of the bot's packets.
pub fn judge(prev: Option<Sample>, cur: Option<Sample>, last: Reception) -> Reception {
	let Some(cur) = cur else { return Reception::Unknown };
	let Some(prev) = prev else { return last };
	if cur.received < prev.received {
		return Reception::Unknown;
	}
	if cur.sent < prev.sent {
		return last;
	}
	let sent = cur.sent - prev.sent;
	if sent < MIN_SENT {
		return last;
	}
	// In hundredths of a packet, on 128 bits: no overflow.
	let received = u128::from(cur.received - prev.received) * 100;
	let others = u128::from(cur.others.saturating_sub(prev.others)) * 100;
	let sent = u128::from(sent) * 100;
	let tol = sent / 100 * u128::from(TOLERANCE_PCT);
	let like_bot = received + tol >= sent;
	let within_others = received <= others + tol;
	match (like_bot, within_others) {
		(true, false) => Reception::Receives,
		(false, true) => Reception::Blocked,
		(true, true) => last,
		(false, false) if received * 2 >= sent + others => Reception::Receives,
		(false, false) => Reception::Blocked,
	}
}

/// What the bot state yields for the queried person, once the answer has arrived.
#[derive(Debug)]
pub enum Reading {
	/// Counter of voice packets received by the person (None: missing from the answer) and how
	/// long it has been connected in milliseconds, which changes with every answer: if identical to
	/// the previous time, the answer has not been read yet and the counters are the old ones.
	Data(Option<u64>, Option<i128>),
	/// The person left the server in the meantime.
	Gone,
}

/// Refusal from the server.
#[derive(Debug)]
pub struct Refusal {
	/// Error text.
	pub error: String,
	/// Lack of permissions (otherwise: some other error, for example a person who already left).
	pub permission: bool,
	/// Id of the missing permission, if the server provides it.
	pub missing: Option<u32>,
	/// The queried person is no longer on the server.
	pub gone: bool,
}

#[derive(Debug, Default)]
struct Follow {
	sample: Option<Sample>,
	stamp: Option<i128>,
	verdict: Reception,
	asked: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
struct Pending {
	handle: MessageHandle,
	id: ClientId,
	at: Instant,
	/// Acknowledged by the server: packets sent by the bot and voice of the others (see
	/// `Sample::others`) at that moment, and the instant.
	confirmed: Option<(u64, u64, Instant)>,
}

/// Listener tracking (one per bot connection).
#[derive(Debug, Default)]
pub struct MuteWatch {
	/// Voice packets sent by the bot since it started.
	pub sent: u64,
	sent_at_update: u64,
	/// Voice packets received by the bot since it started, in total and per person.
	voice: u64,
	voice_from: HashMap<ClientId, u64>,
	clients: HashMap<ClientId, Follow>,
	pending: Option<Pending>,
	last_request: Option<Instant>,
	failures: u32,
	paused_until: Option<Instant>,
	warned: bool,
	warning: Option<String>,
}

impl MuteWatch {
	/// New connection to the server: client ids are no longer meaningful.
	pub fn reset(&mut self) {
		self.clients.clear();
		self.voice_from.clear();
		self.pending = None;
		self.failures = 0;
		self.sent_at_update = self.sent;
	}

	/// Voice packet from another person in the channel, received by the bot.
	pub fn heard(&mut self, from: ClientId) {
		self.voice += 1;
		*self.voice_from.entry(from).or_default() += 1;
	}

	/// Voice of the others received by the bot, except that of `id`.
	fn others(&self, id: ClientId) -> u64 {
		self.voice - self.voice_from.get(&id).copied().unwrap_or(0)
	}

	/// The person counts as a listener.
	pub fn counts(&self, id: ClientId) -> bool {
		self.clients.get(&id).is_none_or(|f| f.verdict.counts())
	}

	/// Called every second, after `read`: `online` = clients present on the server,
	/// `candidates` = people in the bot's channel who would hear it (sound not muted, not away).
	/// Returns the person to query now, if any.
	pub fn update(&mut self, now: Instant, online: &[ClientId], candidates: &[ClientId]) -> Option<ClientId> {
		// The bot has actually sent sound since last time.
		let sending = self.sent > self.sent_at_update;
		self.sent_at_update = self.sent;
		if let Some(p) = self.pending {
			match p.confirmed {
				None if now.duration_since(p.at) >= TIMEOUT => {
					self.pending = None;
					self.failed(now, "le serveur TeamSpeak ne répond pas aux demandes d'informations de connexion");
				}
				// Never read (should not happen): move on.
				Some((_, _, at)) if now.duration_since(at) >= TIMEOUT => self.pending = None,
				_ => {}
			}
		}
		if self.paused_until.is_some_and(|t| now >= t) {
			self.paused_until = None;
		}
		self.clients.retain(|id, _| online.contains(id));
		self.voice_from.retain(|id, _| online.contains(id));
		for (id, f) in self.clients.iter_mut() {
			// Between two readings, the whole period must be spent "listening" while the bot plays.
			if !sending || !candidates.contains(id) {
				f.sample = None;
			}
		}
		if !sending || self.pending.is_some() || self.paused_until.is_some() {
			return None;
		}
		if self.last_request.is_some_and(|t| now.duration_since(t) < GAP) {
			return None;
		}
		let mut followed: Vec<ClientId> = candidates.to_vec();
		followed.sort_by_key(|id| id.0);
		followed.dedup();
		followed.truncate(MAX_FOLLOWED);
		// The person queried the longest time ago (never queried first).
		followed
			.into_iter()
			.map(|id| (id, self.clients.get(&id).and_then(|f| f.asked)))
			.filter(|(_, asked)| asked.is_none_or(|t| now.duration_since(t) >= PER_CLIENT))
			.min_by_key(|(_, asked)| *asked)
			.map(|(id, _)| id)
	}

	/// The request for `id` has been sent.
	pub fn asked(&mut self, handle: MessageHandle, id: ClientId, now: Instant) {
		self.pending = Some(Pending { handle, id, at: now, confirmed: None });
		self.last_request = Some(now);
		self.clients.entry(id).or_default().asked = Some(now);
	}

	/// The acknowledgement `handle` answers our pending request.
	pub fn is_ours(&self, handle: MessageHandle) -> bool {
		self.pending.is_some_and(|p| p.handle == handle && p.confirmed.is_none())
	}

	/// Acknowledgement (or refusal) from the server for request `handle`; ignored if it is no
	/// longer expected.
	pub fn confirmed(&mut self, handle: MessageHandle, result: Result<(), Refusal>, now: Instant) {
		if !self.is_ours(handle) {
			return;
		}
		let others = self.pending.map_or(0, |p| self.others(p.id));
		let Some(p) = self.pending.as_mut() else { return };
		match result {
			Ok(()) => p.confirmed = Some((self.sent, others, now)),
			Err(r) => {
				self.pending = None;
				if r.permission || r.missing.is_some() {
					let what = match r.missing {
						Some(id) => format!("{}, permission manquante n° {}", r.error, id),
						None => r.error,
					};
					self.disable(
						now,
						&format!("le serveur TeamSpeak refuse au bot les informations de connexion des clients ({})", what),
					);
				} else if !r.gone {
					tracing::debug!("Connection info refused: {}", r.error);
					self.failed(now, "le serveur TeamSpeak refuse les demandes d'informations de connexion");
				}
			}
		}
	}

	/// Person whose answer has arrived and can be read from the bot state (the current counters
	/// follow the acknowledgement shortly).
	pub fn to_read(&self, now: Instant) -> Option<ClientId> {
		self.pending.filter(|p| p.confirmed.is_some_and(|(_, _, at)| now.duration_since(at) >= READ_DELAY)).map(|p| p.id)
	}

	/// Reads the expected answer (see `to_read`).
	pub fn read(&mut self, reading: Reading, now: Instant) {
		let Some(Pending { id, confirmed: Some((sent, others, _)), .. }) = self.pending else { return };
		self.pending = None;
		let stale = |f: &Follow, stamp: Option<i128>| stamp.is_some() && f.stamp == stamp;
		let reading = match reading {
			Reading::Data(Some(_), stamp) if self.clients.get(&id).is_some_and(|f| stale(f, stamp)) => Reading::Data(None, None),
			r => r,
		};
		match reading {
			Reading::Gone => {}
			Reading::Data(None, _) => {
				if let Some(f) = self.clients.get_mut(&id) {
					f.sample = None;
					f.verdict = Reception::Unknown;
				}
				self.failed(now, "le serveur TeamSpeak ne donne pas au bot le nombre de paquets de voix reçus par chacun");
			}
			Reading::Data(Some(received), stamp) => {
				self.failures = 0;
				let f = self.clients.entry(id).or_default();
				f.stamp = stamp;
				let cur = Sample { received, sent, others };
				let verdict = judge(f.sample, Some(cur), f.verdict);
				if let Some(prev) = f.sample {
					tracing::debug!(
						"Client {}: {} voice packets received for {} sent ({} from other people)",
						id.0,
						cur.received.wrapping_sub(prev.received),
						cur.sent.wrapping_sub(prev.sent),
						cur.others.wrapping_sub(prev.others)
					);
				}
				if verdict != f.verdict {
					tracing::debug!("Bot reception by client {}: {:?}", id.0, verdict);
				}
				f.verdict = verdict;
				f.sample = Some(cur);
			}
		}
	}

	/// Message to write to the log (only once since the bot started).
	pub fn take_warning(&mut self) -> Option<String> {
		self.warning.take()
	}

	fn failed(&mut self, now: Instant, why: &str) {
		self.failures += 1;
		if self.failures >= MAX_FAILURES {
			self.disable(now, why);
		}
	}

	/// No more checks for a while: everybody is counted.
	fn disable(&mut self, now: Instant, why: &str) {
		self.failures = 0;
		self.clients.clear();
		self.pending = None;
		self.paused_until = Some(now + RETRY_AFTER);
		if !self.warned {
			self.warned = true;
			self.warning = Some(format!(
				"Sourdine du bot pour une seule personne non détectée : {}. Ce temps compte donc comme écoute dans les \
				 statistiques. Pour la détecter, le groupe serveur du bot doit avoir le droit de voir les informations \
				 de connexion des clients (commande getconnectioninfo, permise aux invités par défaut) : lui donner la \
				 permission TeamSpeak indiquée par le serveur. Nouvel essai toutes les {} min.",
				why,
				RETRY_AFTER.as_secs() / 60
			));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn s(received: u64, sent: u64) -> Option<Sample> {
		Some(Sample { received, sent, others: 0 })
	}
	fn so(received: u64, sent: u64, others: u64) -> Option<Sample> {
		Some(Sample { received, sent, others })
	}

	#[test]
	fn judge_compares_deltas() {
		use Reception::*;
		// 250 packets sent over the period, 250 received: receives.
		assert_eq!(judge(s(1000, 500), s(1250, 750), Unknown), Receives);
		// Exactly at the threshold: receives; just below: muted.
		assert_eq!(judge(s(0, 0), s(125, 250), Unknown), Receives);
		assert_eq!(judge(s(0, 0), s(124, 250), Receives), Blocked);
		// Frozen counter: bot muted.
		assert_eq!(judge(s(631, 1000), s(631, 1250), Receives), Blocked);
		// Others' voice on top of the bot's: receives.
		assert_eq!(judge(so(0, 0, 0), so(400, 250, 150), Blocked), Receives);
		// No longer muted: received again.
		assert_eq!(judge(s(631, 1250), s(881, 1500), Blocked), Receives);
	}

	#[test]
	fn judge_removes_the_voice_of_others() {
		use Reception::*;
		// Bot muted, someone talks as much as it does: impossible to know whether the listener muted
		// the bot or that person. The previous decision stands, whatever it is.
		assert_eq!(judge(so(0, 0, 0), so(250, 250, 250), Blocked), Blocked);
		assert_eq!(judge(so(0, 0, 0), so(215, 250, 215), Blocked), Blocked);
		assert_eq!(judge(so(0, 0, 0), so(250, 250, 250), Receives), Receives);
		// Bot muted, the other one talks 3 s out of 5: the voice received is theirs, muted.
		assert_eq!(judge(so(0, 0, 0), so(150, 250, 150), Receives), Blocked);
		assert_eq!(judge(so(0, 0, 0), so(100, 250, 100), Receives), Blocked);
		// The chatterbox is muted, not the bot: the bot is received.
		assert_eq!(judge(so(0, 0, 0), so(250, 250, 150), Blocked), Receives);
		// Two people talk a lot, one of them is muted: impossible to know.
		assert_eq!(judge(so(0, 0, 0), so(450, 250, 400), Blocked), Blocked);
		assert_eq!(judge(so(0, 0, 0), so(450, 250, 400), Receives), Receives);
		// Bot muted while several people talk a little: muted.
		assert_eq!(judge(so(0, 0, 0), so(60, 250, 60), Receives), Blocked);
		// Normal listening while the other one talks: bot and other voice both received.
		assert_eq!(judge(so(1000, 500, 40), so(1500, 750, 290), Blocked), Receives);
		// The others' counter is a counter: only the difference matters.
		assert_eq!(judge(so(0, 0, 9000), so(250, 250, 9000), Blocked), Receives);
	}

	#[test]
	fn judge_edge_cases() {
		use Reception::*;
		// No reading: counted.
		assert_eq!(judge(s(0, 0), None, Blocked), Unknown);
		assert_eq!(judge(None, None, Receives), Unknown);
		// First reading: baseline, the previous decision stands.
		assert_eq!(judge(None, s(10, 10), Unknown), Unknown);
		assert_eq!(judge(None, s(10, 10), Blocked), Blocked);
		// Listener counter reset (reconnection): unknown.
		assert_eq!(judge(s(5000, 100), s(20, 400), Blocked), Unknown);
		// Bot counter went down: the previous decision stands.
		assert_eq!(judge(s(0, 900), s(0, 100), Receives), Receives);
		// Too little sent to judge (less than a second): the previous decision stands.
		assert_eq!(judge(s(0, 0), s(0, MIN_SENT - 1), Receives), Receives);
		assert_eq!(judge(s(0, 0), s(0, MIN_SENT - 1), Blocked), Blocked);
		assert_eq!(judge(s(0, 0), s(0, MIN_SENT), Receives), Blocked);
		// No overflow.
		assert_eq!(judge(s(0, 0), s(u64::MAX, u64::MAX), Unknown), Receives);
		assert!(Unknown.counts() && Receives.counts() && !Blocked.counts());
	}

	fn handle(n: u16) -> MessageHandle {
		MessageHandle(n)
	}

	/// Acknowledgement, then reading of the counters.
	fn reply(w: &mut MuteWatch, h: MessageHandle, received: Option<u64>, stamp: Option<i128>, now: Instant) {
		w.confirmed(h, Ok(()), now);
		w.read(Reading::Data(received, stamp), now);
	}

	fn refusal(error: &str, permission: bool) -> Refusal {
		Refusal { error: error.into(), permission, missing: permission.then_some(4352), gone: false }
	}

	/// Sends one second of sound (50 packets).
	fn play(w: &mut MuteWatch) {
		w.sent += 50;
	}

	/// Simulated server.
	#[derive(Default)]
	struct Server {
		received: HashMap<ClientId, u64>,
		next: u16,
	}

	impl Server {
		fn hear(&mut self, id: ClientId, packets: u64) {
			*self.received.entry(id).or_default() += packets;
		}

		/// Request and answer for `id`.
		fn ask(&mut self, w: &mut MuteWatch, id: ClientId, now: Instant) {
			let received = self.received.get(&id).copied().unwrap_or(0);
			self.next += 1;
			w.asked(handle(self.next), id, now);
			reply(w, handle(self.next), Some(received), None, now);
		}
	}

	#[test]
	fn polls_spread_and_detects() {
		let t0 = Instant::now();
		let at = |s: u64| t0 + Duration::from_secs(s);
		let (a, b) = (ClientId(7), ClientId(9));
		let mut w = MuteWatch::default();
		let mut srv = Server::default();
		// Nothing is playing: no request.
		assert_eq!(w.update(at(0), &[a, b], &[a, b]), None);
		let mut asked = Vec::new();
		let mut blocked_at = None;
		let mut back_at = None;
		for sec in 1..=60u64 {
			play(&mut w);
			// a receives everything; b mutes the bot from 20 to 40 s.
			srv.hear(a, 50);
			if !(20..40).contains(&sec) {
				srv.hear(b, 50);
			}
			if let Some(id) = w.update(at(sec), &[a, b], &[a, b]) {
				asked.push((sec, id));
				srv.ask(&mut w, id, at(sec));
			}
			assert!(w.counts(a), "{} s", sec);
			if !w.counts(b) && blocked_at.is_none() {
				blocked_at = Some(sec);
			}
			if blocked_at.is_some() && w.counts(b) && back_at.is_none() {
				back_at = Some(sec);
			}
		}
		// At most one request per second, each person at most every 5 s.
		for pair in asked.windows(2) {
			assert!(pair[1].0 > pair[0].0);
		}
		for id in [a, b] {
			let times: Vec<u64> = asked.iter().filter(|(_, i)| *i == id).map(|(s, _)| *s).collect();
			assert!(times.windows(2).all(|p| p[1] - p[0] >= 5), "{:?}", times);
			assert!(times.len() >= 10, "{:?}", times);
		}
		// Mute detected with a delay, end of mute with the same delay: 20 s not counted.
		let (from, to) = (blocked_at.unwrap(), back_at.unwrap());
		assert!((20..=30).contains(&from), "detected at {} s", from);
		assert_eq!(to - from, 20);
		// Person gone: forgotten.
		w.update(at(61), &[a], &[a]);
		assert!(w.counts(b));
	}

	#[test]
	fn chatty_neighbour_does_not_hide_a_mute() {
		let t0 = Instant::now();
		let at = |s: u64| t0 + Duration::from_secs(s);
		// a listens, b mutes the bot from 20 to 60 s, c talks now and then (6 s out of 10).
		let (a, b, c) = (ClientId(7), ClientId(9), ClientId(11));
		let all = [a, b, c];
		let mut w = MuteWatch::default();
		let mut srv = Server::default();
		let mut b_counted = 0;
		for sec in 1..=80u64 {
			play(&mut w);
			srv.hear(a, 50);
			srv.hear(c, 50);
			if !(20..60).contains(&sec) {
				srv.hear(b, 50);
			}
			if sec % 10 < 6 {
				for _ in 0..50 {
					w.heard(c);
				}
				srv.hear(a, 50);
				srv.hear(b, 50);
			}
			if let Some(id) = w.update(at(sec), &all, &all) {
				srv.ask(&mut w, id, at(sec));
			}
			assert!(w.counts(a) && w.counts(c), "{} s", sec);
			if w.counts(b) {
				b_counted += 1;
			}
		}
		// 40 s of mute, detected with a 5 to 10 s delay at each end.
		assert!((32..=52).contains(&b_counted), "b counted {} s out of 80", b_counted);
		// The person who left is forgotten, their voice stays counted for the others.
		w.update(at(81), &[a, b], &[a, b]);
		assert!(!w.voice_from.contains_key(&c));
		assert_eq!(w.others(a), w.voice);
	}

	#[test]
	fn first_answer_only_sets_the_baseline() {
		let t0 = Instant::now();
		let a = ClientId(3);
		let mut w = MuteWatch::default();
		let mut srv = Server::default();
		// Receives nothing from the start: two answers are needed to decide.
		let mut verdicts = Vec::new();
		for sec in 0..=15u64 {
			play(&mut w);
			let t = t0 + Duration::from_secs(sec);
			if let Some(id) = w.update(t, &[a], &[a]) {
				srv.ask(&mut w, id, t);
				verdicts.push((sec, w.counts(a)));
			}
		}
		assert_eq!(verdicts, [(0, true), (5, false), (10, false), (15, false)]);

		// The answer is only read once acknowledged; packets sent count up to the
		// acknowledgement.
		let mut w = MuteWatch { sent: 100, ..MuteWatch::default() };
		w.update(t0, &[a], &[a]);
		w.asked(handle(1), a, t0);
		assert_eq!(w.to_read(t0 + READ_DELAY), None);
		w.read(Reading::Data(Some(0), None), t0);
		assert!(w.clients[&a].sample.is_none(), "reading before confirmation ignored");
		w.sent = 130;
		w.confirmed(handle(1), Ok(()), t0);
		w.sent = 160;
		assert_eq!(w.to_read(t0), None, "current counters not received yet");
		assert_eq!(w.to_read(t0 + READ_DELAY), Some(a));
		w.read(Reading::Data(Some(0), None), t0);
		assert_eq!(w.clients[&a].sample, Some(Sample { received: 0, sent: 130, others: 0 }));
		assert_eq!(w.to_read(t0 + READ_DELAY), None);
	}

	#[test]
	fn pause_and_candidates_reset_baseline() {
		let t0 = Instant::now();
		let at = |s: u64| t0 + Duration::from_secs(s);
		let a = ClientId(3);
		let mut w = MuteWatch::default();
		let mut srv = Server::default();
		let tick = |w: &mut MuteWatch, srv: &mut Server, sec: u64, playing: bool, candidate: bool, received: u64| {
			if playing {
				play(w);
			}
			srv.hear(a, received);
			let cands: &[ClientId] = if candidate { &[a] } else { &[] };
			if let Some(id) = w.update(at(sec), &[a], cands) {
				srv.ask(w, id, at(sec));
			}
		};
		for sec in 0..12 {
			tick(&mut w, &mut srv, sec, true, true, 50);
		}
		assert!(w.counts(a));
		// 20 s pause: others talk (the counter goes up), no request.
		for sec in 12..32 {
			tick(&mut w, &mut srv, sec, false, true, 50);
		}
		assert!(w.clients[&a].sample.is_none());
		// Playback resumes, then the bot is muted: detected without relying on pre-pause readings.
		for sec in 32..60 {
			tick(&mut w, &mut srv, sec, true, true, 0);
		}
		assert!(!w.counts(a), "counter frozen while the bot plays");
		// No longer a candidate (sound muted): not queried, the decision stands.
		for sec in 60..70 {
			tick(&mut w, &mut srv, sec, true, false, 0);
		}
		assert!(!w.counts(a));
		assert!(w.clients[&a].sample.is_none());
	}

	#[test]
	fn refusal_and_silence_fall_back_to_counting() {
		let t0 = Instant::now();
		let a = ClientId(3);
		let mut w = MuteWatch::default();
		w.clients.insert(a, Follow { verdict: Reception::Blocked, ..Follow::default() });
		play(&mut w);
		let id = w.update(t0, &[a], &[a]).unwrap();
		w.asked(handle(1), id, t0);
		// Answer to another request: ignored.
		w.confirmed(handle(2), Err(refusal("x", true)), t0);
		assert!(w.is_ours(handle(1)));
		w.confirmed(handle(1), Err(refusal("insufficient client permissions", true)), t0);
		assert!(w.counts(a), "refusal: everyone counts");
		let msg = w.take_warning().unwrap();
		assert!(msg.contains("permission manquante n° 4352") && msg.contains("getconnectioninfo"), "{}", msg);
		assert_eq!(w.take_warning(), None);
		// No more requests before the next attempt.
		play(&mut w);
		assert_eq!(w.update(t0 + Duration::from_secs(60), &[a], &[a]), None);

		// No answer: give up after a few attempts, without a second message.
		let mut w = MuteWatch { warned: true, ..MuteWatch::default() };
		let mut t = t0;
		let mut tries = 0u16;
		loop {
			play(&mut w);
			let Some(id) = w.update(t, &[a], &[a]) else { break };
			w.asked(handle(tries), id, t);
			tries += 1;
			t += TIMEOUT;
		}
		assert_eq!(u32::from(tries), MAX_FAILURES);
		assert!(w.paused_until.is_some());
		assert_eq!(w.take_warning(), None);
		// A late answer is ignored.
		reply(&mut w, handle(0), Some(1), None, t);
		assert!(w.counts(a));
		assert!(w.clients.is_empty());
		// New attempt later.
		play(&mut w);
		assert_eq!(w.update(t + RETRY_AFTER, &[a], &[a]), Some(a));
	}

	#[test]
	fn other_errors_are_not_a_refusal() {
		let t0 = Instant::now();
		let a = ClientId(3);
		let mut w = MuteWatch::default();
		let mut t = t0;
		for n in 0..10u16 {
			play(&mut w);
			let id = w.update(t, &[a], &[a]).unwrap();
			w.asked(handle(n), id, t);
			// Person left just before the request: no consequence.
			w.confirmed(handle(n), Err(Refusal { gone: true, ..refusal("invalid clientID", false) }), t);
			t += PER_CLIENT;
		}
		assert!(w.paused_until.is_none());
		assert_eq!(w.take_warning(), None);
		// Other repeated error: give up for a while, with the message.
		for n in 0..MAX_FAILURES as u16 {
			play(&mut w);
			let id = w.update(t, &[a], &[a]).unwrap();
			w.asked(handle(20 + n), id, t);
			w.confirmed(handle(20 + n), Err(refusal("database error", false)), t);
			t += PER_CLIENT;
		}
		assert!(w.paused_until.is_some());
		assert!(w.take_warning().is_some());
	}

	#[test]
	fn missing_or_stale_data_counts() {
		let t0 = Instant::now();
		let a = ClientId(3);
		let mut w = MuteWatch::default();
		w.clients.insert(a, Follow { verdict: Reception::Blocked, ..Follow::default() });
		play(&mut w);
		w.update(t0, &[a], &[a]);
		w.asked(handle(1), a, t0);
		reply(&mut w, handle(1), None, None, t0);
		assert!(w.counts(a));
		assert_eq!(w.take_warning(), None, "a single miss is not enough for a message");

		// Unread answer: the counters (and the connection duration) are those of the previous time.
		let mut t = t0 + Duration::from_secs(10);
		for n in 0..3u16 {
			for _ in 0..5 {
				play(&mut w);
			}
			assert_eq!(w.update(t, &[a], &[a]), Some(a));
			w.asked(handle(10 + n), a, t);
			let stamp = Some(40_000);
			reply(&mut w, handle(10 + n), Some(100), stamp, t);
			assert!(w.counts(a), "reply {}", n);
			t += Duration::from_secs(5);
		}
		assert!(w.counts(a), "stale counters: no mute");
		assert_eq!(w.clients[&a].sample, None);
	}

	#[test]
	fn crowded_channel_is_capped() {
		let t0 = Instant::now();
		let ids: Vec<ClientId> = (1..=100).map(ClientId).collect();
		let mut w = MuteWatch::default();
		let mut seen = std::collections::HashSet::new();
		for sec in 0..200u64 {
			play(&mut w);
			let t = t0 + Duration::from_secs(sec);
			if let Some(id) = w.update(t, &ids, &ids) {
				seen.insert(id);
				w.asked(handle(sec as u16), id, t);
				reply(&mut w, handle(sec as u16), Some(sec * 50), None, t);
			}
			assert!(w.counts(ClientId(1)));
		}
		assert_eq!(seen.len(), MAX_FOLLOWED);
	}
}
