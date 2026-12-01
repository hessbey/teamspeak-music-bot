//! Dashboard login with a code received as a TeamSpeak private message: challenges, brute-force
//! and spam limits, nickname lookup.
//!
//! Nothing here reads the clock: the current time is always passed in. The state lives under a
//! single lock shared by the web server (codes requested from the site, verifications) and by the
//! bot (`!login`): a full verification (challenge lookup, attempt counted, comparison, failure
//! counted) happens in one go under that lock, so attempts made in parallel can never exceed the
//! number of allowed attempts.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::time::{Duration, Instant};

use subtle::ConstantTimeEq;

use crate::i18n::Lang;
use crate::web::{ClientInfo, IpKey};

/// How long a code stays valid.
pub const CODE_TTL: Duration = Duration::from_secs(5 * 60);
/// Attempts allowed for a single code.
pub const MAX_ATTEMPTS: u8 = 3;
/// Minimum delay between two code requests for the same person (from the same address, for the site).
pub const RESEND_AFTER: Duration = Duration::from_secs(30);
/// Maximum number of nicknames suggested by autocompletion.
pub const MAX_NAMES: usize = 8;

const MINUTE: Duration = Duration::from_secs(60);
const WINDOW: Duration = Duration::from_secs(15 * 60);
const DAY: Duration = Duration::from_secs(24 * 3600);
/// Wrong codes from one address (within 15 min) before the address is locked out.
const MAX_CODE_FAILURES: usize = 5;
/// Wrong codes on web challenges for the same person: 10 within 15 min trigger a lock (longer
/// each time), 30 within 24 h block until the rolling window drops back below that threshold.
const UID_FAILURES_BURST: usize = 10;
const UID_FAILURES_DAY: usize = 30;
/// Durations of successive locks for the same person over a rolling 24 h.
const UID_LOCKS: [Duration; 3] = [Duration::from_secs(15 * 60), Duration::from_secs(3600), DAY];
/// Code requests per 15 min: per (person, address), per person, per address.
const PAIR_REQUESTS: usize = 5;
const UID_REQUESTS: usize = 15;
const IP_REQUESTS: usize = 10;
/// Codes sent per minute across the whole server.
const GLOBAL_SENDS: usize = 6;
/// `!login`: 5 codes per 15 min per person, 30 s apart.
const TS_REQUESTS: usize = 5;
/// Maximum pending web challenges for the same person, and from the same address.
const WEB_PER_UID: usize = 3;
const WEB_PER_KEY: usize = 3;
const MAX_CHALLENGES: usize = 500;
/// Maximum entries in each rate-limit table.
const MAX_ENTRIES: usize = 1000;
/// Autocompletion: a burst of 20 requests, then 2 per second.
const NAMES_BURST: f64 = 20.0;
const NAMES_PER_SEC: f64 = 2.0;
const MIN_QUERY: usize = 2;
const MAX_QUERY: usize = 32;

/// 6-digit login code, as ASCII digits.
pub type Code = [u8; 6];

/// Code parsed as typed ("482 913", "482-913"): exactly 6 digits.
pub fn parse_code(s: &str) -> Option<Code> {
	let digits: Vec<u8> = s.bytes().filter(|b| *b != b' ' && *b != b'-').collect();
	if digits.len() != 6 || !digits.iter().all(u8::is_ascii_digit) {
		return None;
	}
	let mut code = [0u8; 6];
	code.copy_from_slice(&digits);
	Some(code)
}

/// Where a challenge comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
	/// Code requested from the site: only valid from the same address.
	Web { key: IpKey },
	/// Code requested by the person themselves with `!login`: not bound to an address.
	Ts,
}

#[derive(Debug, Clone)]
pub struct Challenge {
	/// Identifier sent back to the browser (32 hex digits).
	pub id: String,
	pub uid: String,
	/// Nickname at the time of the request.
	pub name: String,
	pub code: Code,
	pub origin: Origin,
	pub created: Instant,
	pub attempts: u8,
}

/// Refused request (429 response): stable code, message and delay before retrying.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
	pub code: &'static str,
	pub message: String,
	pub retry_in: u64,
}

/// Challenge created for a code requested from the site.
#[derive(Debug, Clone)]
pub struct Issued {
	pub id: String,
	pub code: String,
}

/// Refused `!login` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TsRefusal {
	/// Request too soon after the previous one: wait this long.
	Wait(Duration),
	/// Too many pending challenges on the server.
	Busy,
}

/// Challenge targeted by a verification.
#[derive(Debug, Clone, Copy)]
pub enum Target<'a> {
	/// Web challenge, by its identifier.
	Id(&'a str),
	/// This person's `!login` challenge (`None`: nickname not found).
	Uid(Option<&'a str>),
}

/// Private message to send to the person concerned after a verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
	/// Too many wrong codes typed on their behalf: code login from the site is locked for them.
	UidLocked { uid: String, lock: Duration },
	/// Their `!login` code was cancelled after 3 wrong attempts.
	TsCancelled { uid: String },
}

/// Outcome of a code verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
	/// Address locked out after too many wrong codes.
	LockedOut(Duration),
	/// Tables full: nothing can be counted, so the verification is refused.
	Busy,
	/// Challenge not found, from another address, expired or out of attempts.
	Expired,
	/// Code login from the site is locked for this person.
	UidLocked(Duration),
	/// Wrong code: attempts left on this challenge, wrong codes from the address, message to send.
	Wrong { left: u8, failures: usize, alert: Option<Alert> },
	/// Right code: the challenge is consumed.
	Right { uid: String, name: String },
}

/// Timestamps of a key's recent events, oldest first.
#[derive(Debug, Default, Clone)]
struct Log(VecDeque<Instant>);

impl Log {
	fn forget_older(&mut self, now: Instant, keep: Duration) {
		while self.0.front().is_some_and(|t| now.saturating_duration_since(*t) >= keep) {
			self.0.pop_front();
		}
	}

	fn within(&self, now: Instant, d: Duration) -> Vec<Instant> {
		self.0.iter().copied().filter(|t| now.saturating_duration_since(*t) < d).collect()
	}

	fn count(&self, now: Instant, d: Duration) -> usize {
		self.within(now, d).len()
	}

	/// Wait before another event is allowed: at most `max` per `window`, and `gap` between two.
	fn wait(&self, now: Instant, max: usize, window: Duration, gap: Duration) -> Option<Duration> {
		let mut wait = Duration::ZERO;
		let recent = self.within(now, window);
		if recent.len() >= max {
			// The oldest of the last `max` events has to leave the window.
			let t = recent[recent.len() - max];
			wait = wait.max(window.saturating_sub(now.saturating_duration_since(t)));
		}
		if let Some(last) = self.0.back() {
			wait = wait.max(gap.saturating_sub(now.saturating_duration_since(*last)));
		}
		(!wait.is_zero()).then_some(wait)
	}

	fn push(&mut self, now: Instant) {
		self.0.push_back(now)
	}

	fn is_empty(&self) -> bool {
		self.0.is_empty()
	}
}

/// Wrong codes typed for a person on web challenges, and the resulting locks.
#[derive(Debug, Default)]
struct UidGuard {
	/// Wrong codes (rolling 24 h).
	failures: Log,
	/// Start times of progressive locks (rolling 24 h).
	locks: Log,
	until: Option<Instant>,
}

impl UidGuard {
	/// Time left on the lock, if any (progressive lock or 24 h cap).
	fn locked(&self, now: Instant) -> Option<Duration> {
		let mut left = self.until.map_or(Duration::ZERO, |u| u.saturating_duration_since(now));
		let day = self.failures.within(now, DAY);
		if day.len() >= UID_FAILURES_DAY {
			let t = day[day.len() - UID_FAILURES_DAY];
			left = left.max(DAY.saturating_sub(now.saturating_duration_since(t)));
		}
		(!left.is_zero()).then_some(left)
	}

	/// Counts a wrong code. Returns the duration of the lock it triggers, if any.
	fn fail(&mut self, now: Instant) -> Option<Duration> {
		let was_locked = self.locked(now).is_some();
		self.failures.push(now);
		let progressive = self.until.is_some_and(|u| u > now);
		if !progressive && self.failures.count(now, WINDOW) >= UID_FAILURES_BURST {
			let previous = self.locks.count(now, DAY).min(UID_LOCKS.len() - 1);
			self.locks.push(now);
			self.until = Some(now + UID_LOCKS[previous]);
		}
		if was_locked {
			None
		} else {
			self.locked(now)
		}
	}

	fn prune(&mut self, now: Instant) {
		self.failures.forget_older(now, DAY);
		self.locks.forget_older(now, DAY);
		if self.until.is_some_and(|u| u <= now) {
			self.until = None;
		}
	}

	fn is_idle(&self) -> bool {
		self.failures.is_empty() && self.locks.is_empty() && self.until.is_none()
	}
}

/// Token bucket for autocompletion.
#[derive(Debug, Clone, Copy)]
struct Bucket {
	tokens: f64,
	at: Instant,
}

impl Bucket {
	fn level(&self, now: Instant) -> f64 {
		(self.tokens + now.saturating_duration_since(self.at).as_secs_f64() * NAMES_PER_SEC).min(NAMES_BURST)
	}
}

/// A new key only enters a table if there is room left: an entry is never evicted (it may carry
/// an active lock).
fn has_room<K: Eq + Hash, V>(map: &HashMap<K, V>, key: &K) -> bool {
	map.contains_key(key) || map.len() < MAX_ENTRIES
}

/// Whole seconds, rounded up (at least 1).
pub fn secs_up(d: Duration) -> u64 {
	(d.as_secs() + u64::from(d.subsec_nanos() > 0)).max(1)
}

/// "23 s", "4 minutes" ("4 minute(s)" in French).
pub fn wait_text(d: Duration, l: Lang) -> String {
	let s = secs_up(d);
	if s < 120 {
		format!("{} s", s)
	} else {
		let m = s.div_ceil(60);
		tr!(l,
			en: format!("{} {}", m, l.plural(m, "minute", "minutes")),
			fr: format!("{} minute(s)", m),
		)
	}
}

/// Lock duration for a message: "15 min", "1 h", "24 h" (the same in every language).
pub fn lock_text(d: Duration) -> String {
	let m = secs_up(d).div_ceil(60);
	if m < 60 {
		format!("{} min", m)
	} else {
		format!("{} h", (m + 30) / 60)
	}
}

/// The message does not state the duration: the dashboard shows a countdown based on
/// `retry_in`.
fn refusal(code: &'static str, message: String, wait: Duration) -> Refusal {
	Refusal { code, message, retry_in: secs_up(wait) }
}

fn msg_busy(l: Lang) -> &'static str {
	tr!(l, en: "Too many requests right now.", fr: "Trop de demandes en ce moment.")
}

/// Tables full: nothing can be counted.
pub fn busy(l: Lang) -> Refusal {
	refusal("rate_limited", msg_busy(l).into(), MINUTE)
}

/// Address locked out after too many wrong codes.
pub fn locked_out(left: Duration, l: Lang) -> Refusal {
	refusal("locked_out", tr!(l, en: "Too many attempts.", fr: "Trop d'essais.").into(), left)
}

/// Person for whom code login from the site is locked.
pub fn uid_locked(left: Duration, prefix: &str, l: Lang) -> Refusal {
	refusal(
		"locked_out",
		tr!(l,
			en: format!("Code login is blocked for this person. They can send {}login to the bot in a private message.", prefix),
			fr: format!("Connexion par code bloquée pour cette personne. Elle peut taper {}connexion au bot en message privé.", prefix),
		),
		left,
	)
}

/// Pending challenges, limits and locks of code login.
#[derive(Debug, Default)]
pub struct Login {
	challenges: HashMap<String, Challenge>,
	/// Wrong codes per address (they only lock code login, never password login).
	code_failures: HashMap<IpKey, Log>,
	uid_guards: HashMap<String, UidGuard>,
	pair_requests: HashMap<(String, IpKey), Log>,
	uid_requests: HashMap<String, Log>,
	ip_requests: HashMap<IpKey, Log>,
	sends: Log,
	ts_requests: HashMap<String, Log>,
	names: HashMap<IpKey, Bucket>,
}

impl Login {
	/// Drops expired challenges and stale entries from every table.
	fn prune(&mut self, now: Instant) {
		self.challenges.retain(|_, c| now.saturating_duration_since(c.created) < CODE_TTL);
		let forget = |l: &mut Log, keep: Duration| {
			l.forget_older(now, keep);
			!l.is_empty()
		};
		self.code_failures.retain(|_, l| forget(l, WINDOW));
		self.pair_requests.retain(|_, l| forget(l, WINDOW));
		self.uid_requests.retain(|_, l| forget(l, WINDOW));
		self.ip_requests.retain(|_, l| forget(l, WINDOW));
		self.ts_requests.retain(|_, l| forget(l, WINDOW));
		self.sends.forget_older(now, MINUTE);
		self.uid_guards.retain(|_, g| {
			g.prune(now);
			!g.is_idle()
		});
		self.names.retain(|_, b| b.level(now) < NAMES_BURST);
	}

	fn key_locked(&self, key: IpKey, now: Instant) -> Option<Duration> {
		self.code_failures.get(&key)?.wait(now, MAX_CODE_FAILURES, WINDOW, Duration::ZERO)
	}

	fn uid_lock(&self, uid: &str, now: Instant) -> Option<Duration> {
		self.uid_guards.get(uid)?.locked(now)
	}

	/// Nickname autocompletion: is the request allowed for this address?
	pub fn allow_names(&mut self, key: IpKey, now: Instant) -> bool {
		self.prune(now);
		if !has_room(&self.names, &key) {
			return false;
		}
		let b = self.names.entry(key).or_insert(Bucket { tokens: NAMES_BURST, at: now });
		let level = b.level(now);
		if level < 1.0 {
			return false;
		}
		*b = Bucket { tokens: level - 1.0, at: now };
		true
	}

	/// First step of a code request from the site, before the nickname is even looked up: checks
	/// whether the address is locked out or has made too many requests. The request is counted.
	/// Refusals are written in language `lang`.
	pub fn begin_request(&mut self, key: IpKey, now: Instant, lang: Lang) -> Result<(), Refusal> {
		self.prune(now);
		if let Some(left) = self.key_locked(key, now) {
			return Err(locked_out(left, lang));
		}
		let log = self.ip_requests.get(&key);
		if let Some(w) = log.and_then(|l| l.wait(now, IP_REQUESTS, WINDOW, Duration::ZERO)) {
			let msg = tr!(lang,
				en: "Too many code requests from this address.",
				fr: "Trop de demandes de code depuis cette adresse.",
			);
			return Err(refusal("rate_limited", msg.into(), w));
		}
		if !has_room(&self.ip_requests, &key) {
			return Err(busy(lang));
		}
		self.ip_requests.entry(key).or_default().push(now);
		Ok(())
	}

	/// Creates the challenge for a code requested from the site for person `uid` (nickname `name`),
	/// from address `key`. A previous challenge for the same (person, address) pair is replaced;
	/// those requested from other addresses are left alone. Refusals are written in language `lang`.
	pub fn issue_web(
		&mut self,
		uid: &str,
		name: &str,
		key: IpKey,
		now: Instant,
		prefix: &str,
		lang: Lang,
	) -> Result<Issued, Refusal> {
		self.prune(now);
		if let Some(left) = self.uid_lock(uid, now) {
			return Err(uid_locked(left, prefix, lang));
		}
		let pair = (uid.to_string(), key);
		if let Some(pair_log) = self.pair_requests.get(&pair) {
			if let Some(w) = pair_log.wait(now, usize::MAX, WINDOW, RESEND_AFTER) {
				let msg = tr!(lang,
					en: "A code was just sent: wait before asking for another one.",
					fr: "Un code vient d'être envoyé : attends avant d'en redemander un.",
				);
				return Err(refusal("rate_limited", msg.into(), w));
			}
			if let Some(w) = pair_log.wait(now, PAIR_REQUESTS, WINDOW, Duration::ZERO) {
				let msg = tr!(lang, en: "Too many code requests.", fr: "Trop de demandes de code.");
				return Err(refusal("rate_limited", msg.into(), w));
			}
		}
		if let Some(w) = self.uid_requests.get(uid).and_then(|l| l.wait(now, UID_REQUESTS, WINDOW, Duration::ZERO)) {
			let msg = tr!(lang,
				en: "Too many code requests for this person.",
				fr: "Trop de demandes de code pour cette personne.",
			);
			return Err(refusal("rate_limited", msg.into(), w));
		}
		let replaced = self.challenges.values().find(|c| c.uid == uid && c.origin == Origin::Web { key }).map(|c| c.id.clone());
		if replaced.is_none() {
			// Time until the oldest of the counted challenges expires.
			let expiry = |list: Vec<&Challenge>| {
				let oldest = list.iter().map(|c| c.created).min().unwrap_or(now);
				CODE_TTL.saturating_sub(now.saturating_duration_since(oldest))
			};
			let same_uid: Vec<&Challenge> =
				self.challenges.values().filter(|c| c.uid == uid && matches!(c.origin, Origin::Web { .. })).collect();
			if same_uid.len() >= WEB_PER_UID {
				let msg = tr!(lang,
					en: format!(
						"Too many pending code requests for this person. They can send {}login to the bot in a private message.",
						prefix
					),
					fr: format!(
						"Trop de demandes de code en cours pour cette personne. Elle peut taper {}connexion au bot en message privé.",
						prefix
					),
				);
				return Err(refusal("rate_limited", msg, expiry(same_uid)));
			}
			let same_key: Vec<&Challenge> = self.challenges.values().filter(|c| c.origin == Origin::Web { key }).collect();
			if same_key.len() >= WEB_PER_KEY {
				let msg = tr!(lang,
					en: "Too many pending code requests from this address.",
					fr: "Trop de demandes de code en cours depuis cette adresse.",
				);
				return Err(refusal("rate_limited", msg.into(), expiry(same_key)));
			}
			if self.challenges.len() >= MAX_CHALLENGES {
				return Err(busy(lang));
			}
		}
		if let Some(w) = self.sends.wait(now, GLOBAL_SENDS, MINUTE, Duration::ZERO) {
			return Err(refusal("rate_limited", msg_busy(lang).into(), w));
		}
		if !has_room(&self.pair_requests, &pair) || !has_room(&self.uid_requests, &uid.to_string()) {
			return Err(busy(lang));
		}
		self.pair_requests.entry(pair).or_default().push(now);
		self.uid_requests.entry(uid.to_string()).or_default().push(now);
		self.sends.push(now);
		if let Some(old) = replaced {
			self.challenges.remove(&old);
		}
		let code = crate::auth::random_code();
		let id = self.insert(uid, name, &code, Origin::Web { key }, now);
		Ok(Issued { id, code })
	}

	/// Code requested by the person themselves with `!login` (one challenge per person, replacing
	/// the previous one; not subject to the per-person lock). Returns the code to send them.
	pub fn issue_ts(&mut self, uid: &str, name: &str, now: Instant) -> Result<String, TsRefusal> {
		self.prune(now);
		if let Some(w) = self.ts_requests.get(uid).and_then(|l| l.wait(now, TS_REQUESTS, WINDOW, RESEND_AFTER)) {
			return Err(TsRefusal::Wait(w));
		}
		let previous = self.challenges.values().find(|c| c.uid == uid && c.origin == Origin::Ts).map(|c| c.id.clone());
		if (previous.is_none() && self.challenges.len() >= MAX_CHALLENGES) || !has_room(&self.ts_requests, &uid.to_string()) {
			return Err(TsRefusal::Busy);
		}
		self.ts_requests.entry(uid.to_string()).or_default().push(now);
		if let Some(old) = previous {
			self.challenges.remove(&old);
		}
		let code = crate::auth::random_code();
		self.insert(uid, name, &code, Origin::Ts, now);
		Ok(code)
	}

	fn insert(&mut self, uid: &str, name: &str, code: &str, origin: Origin, now: Instant) -> String {
		let id = crate::auth::random_token()[..32].to_string();
		let mut bytes = [0u8; 6];
		bytes.copy_from_slice(&code.as_bytes()[..6]);
		self.challenges.insert(
			id.clone(),
			Challenge { id: id.clone(), uid: uid.into(), name: name.into(), code: bytes, origin, created: now, attempts: 0 },
		);
		id
	}

	/// Removes a challenge (the code could not be sent).
	pub fn cancel(&mut self, id: &str) {
		self.challenges.remove(id);
	}

	/// Right code: wrong codes from this address are forgotten.
	pub fn clear_failures(&mut self, key: IpKey) {
		self.code_failures.remove(&key);
	}

	/// Checks a code typed from address `key`. The attempt is counted before the comparison, and a
	/// wrong code is counted (per address and per person) before returning.
	pub fn verify(&mut self, target: Target, code: &Code, key: IpKey, now: Instant) -> Verdict {
		self.prune(now);
		if let Some(left) = self.key_locked(key, now) {
			return Verdict::LockedOut(left);
		}
		if !has_room(&self.code_failures, &key) {
			return Verdict::Busy;
		}
		let id = match target {
			Target::Id(id) => match self.challenges.get(id) {
				Some(c) if c.origin == (Origin::Web { key }) => id.to_string(),
				_ => return Verdict::Expired,
			},
			Target::Uid(Some(uid)) => match self.challenges.values().find(|c| c.uid == uid && c.origin == Origin::Ts) {
				Some(c) => c.id.clone(),
				None => return Verdict::Expired,
			},
			Target::Uid(None) => return Verdict::Expired,
		};
		let (uid, web) = {
			let c = &self.challenges[&id];
			(c.uid.clone(), matches!(c.origin, Origin::Web { .. }))
		};
		if web {
			if let Some(left) = self.uid_lock(&uid, now) {
				return Verdict::UidLocked(left);
			}
			if !has_room(&self.uid_guards, &uid) {
				return Verdict::Busy;
			}
		}
		let Some(c) = self.challenges.get_mut(&id) else { return Verdict::Expired };
		if c.attempts >= MAX_ATTEMPTS {
			self.challenges.remove(&id);
			return Verdict::Expired;
		}
		c.attempts += 1;
		if bool::from(c.code.ct_eq(code)) {
			let c = self.challenges.remove(&id).expect("challenge present");
			return Verdict::Right { uid: c.uid, name: c.name };
		}
		let attempts = c.attempts;
		let failures = {
			let log = self.code_failures.entry(key).or_default();
			log.push(now);
			log.count(now, WINDOW)
		};
		let mut alert = None;
		if web {
			if let Some(lock) = self.uid_guards.entry(uid.clone()).or_default().fail(now) {
				alert = Some(Alert::UidLocked { uid: uid.clone(), lock });
			}
		}
		if attempts >= MAX_ATTEMPTS {
			self.challenges.remove(&id);
			if !web {
				alert = Some(Alert::TsCancelled { uid });
			}
		}
		Verdict::Wrong { left: MAX_ATTEMPTS - attempts, failures, alert }
	}

	#[cfg(test)]
	fn challenge(&self, id: &str) -> Option<&Challenge> {
		self.challenges.get(id)
	}

	/// Wrong codes counted for this address (last 15 minutes).
	#[cfg(test)]
	pub fn code_failures(&self, key: IpKey) -> usize {
		self.code_failures.get(&key).map_or(0, |l| l.count(Instant::now(), WINDOW))
	}

	#[cfg(test)]
	pub fn has_challenge(&self, id: &str) -> bool {
		self.challenges.contains_key(id)
	}
}

/// Client with this nickname: exact match first, otherwise a case- and accent-insensitive match
/// if it designates a single person.
pub fn find_client<'a>(clients: &'a [ClientInfo], name: &str) -> Option<&'a ClientInfo> {
	if let Some(c) = clients.iter().find(|c| c.name == name) {
		return Some(c);
	}
	let wanted = crate::text::fold(name);
	if wanted.is_empty() {
		return None;
	}
	let mut found = clients.iter().filter(|c| crate::text::fold(&c.name) == wanted);
	match (found.next(), found.next()) {
		(Some(c), None) => Some(c),
		_ => None,
	}
}

/// Nicknames starting with `q` (case- and accent-insensitive), or with a word starting with `q`.
/// Whole-nickname matches first, then alphabetical order; at most 8, no duplicates. Nothing for
/// queries shorter than 2 characters.
pub fn search_names(clients: &[ClientInfo], q: &str) -> Vec<String> {
	let q: String = q.chars().take(MAX_QUERY).collect();
	let q = crate::text::fold(&q);
	if q.chars().count() < MIN_QUERY {
		return Vec::new();
	}
	let mut found: Vec<(u8, String, String, &str)> = Vec::new();
	for c in clients {
		let folded = crate::text::fold(&c.name);
		let rank = if folded.starts_with(&q) {
			0
		} else if folded.match_indices(' ').any(|(i, _)| folded[i + 1..].starts_with(&q)) {
			1
		} else {
			continue;
		};
		if !found.iter().any(|(_, _, _, n)| *n == c.name) {
			found.push((rank, folded, c.name.to_lowercase(), &c.name));
		}
	}
	found.sort();
	found.into_iter().take(MAX_NAMES).map(|(_, _, _, n)| n.to_string()).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	const P: &str = "!";

	fn key(n: u32) -> IpKey {
		IpKey::V4(n)
	}

	fn issue(l: &mut Login, uid: &str, k: IpKey, now: Instant) -> Issued {
		l.issue_web(uid, "Arthur", k, now, P, Lang::Fr).unwrap()
	}

	fn code(s: &str) -> Code {
		parse_code(s).unwrap()
	}

	fn wrong(c: &str) -> Code {
		let mut w = code(c);
		w[0] = if w[0] == b'9' { b'0' } else { w[0] + 1 };
		w
	}

	#[test]
	fn codes_as_typed() {
		assert_eq!(parse_code("482 913"), Some(*b"482913"));
		assert_eq!(parse_code("482-913"), Some(*b"482913"));
		assert_eq!(parse_code("000123"), Some(*b"000123"));
		for bad in ["", "48291", "4829134", "48291a", "４８２９１３", "482_913"] {
			assert_eq!(parse_code(bad), None, "{:?}", bad);
		}
	}

	#[test]
	fn web_challenge_lifecycle() {
		let t0 = Instant::now();
		let mut l = Login::default();
		let a = issue(&mut l, "u1", key(1), t0);
		assert_eq!(a.id.len(), 32);
		assert!(a.id.bytes().all(|b| b.is_ascii_hexdigit()));
		assert_eq!(a.code.len(), 6);
		// Other address: refused like an unknown challenge, without using up an attempt.
		assert_eq!(l.verify(Target::Id(&a.id), &code(&a.code), key(2), t0), Verdict::Expired);
		assert_eq!(l.challenge(&a.id).unwrap().attempts, 0);
		// Right code: single use.
		assert_eq!(
			l.verify(Target::Id(&a.id), &code(&a.code), key(1), t0),
			Verdict::Right { uid: "u1".into(), name: "Arthur".into() }
		);
		assert_eq!(l.verify(Target::Id(&a.id), &code(&a.code), key(1), t0), Verdict::Expired);
		// Expires after 5 minutes.
		let b = issue(&mut l, "u1", key(1), t0 + RESEND_AFTER);
		let late = t0 + RESEND_AFTER + CODE_TTL;
		assert_eq!(l.verify(Target::Id(&b.id), &code(&b.code), key(1), late), Verdict::Expired);
		// Three attempts at most: the third wrong one deletes the challenge.
		let t1 = late + RESEND_AFTER;
		let c = issue(&mut l, "u1", key(1), t1);
		let bad = wrong(&c.code);
		assert!(matches!(l.verify(Target::Id(&c.id), &bad, key(1), t1), Verdict::Wrong { left: 2, failures: 1, alert: None }));
		assert!(matches!(l.verify(Target::Id(&c.id), &bad, key(1), t1), Verdict::Wrong { left: 1, failures: 2, .. }));
		assert!(matches!(l.verify(Target::Id(&c.id), &bad, key(1), t1), Verdict::Wrong { left: 0, failures: 3, .. }));
		assert_eq!(l.verify(Target::Id(&c.id), &code(&c.code), key(1), t1), Verdict::Expired, "exhausted");
		assert!(l.challenge(&c.id).is_none());
		// Right code: wrong codes from the address are forgotten.
		l.clear_failures(key(1));
		assert!(l.key_locked(key(1), t1).is_none());
	}

	#[test]
	fn replacement_and_active_limits() {
		let t0 = Instant::now();
		let mut l = Login::default();
		let a = issue(&mut l, "u1", key(1), t0);
		// Same (person, address) pair: the challenge is replaced.
		let a2 = issue(&mut l, "u1", key(1), t0 + RESEND_AFTER);
		assert!(l.challenge(&a.id).is_none());
		assert!(l.challenge(&a2.id).is_some());
		// Other address: the existing challenge is left alone.
		let b = issue(&mut l, "u1", key(2), t0 + RESEND_AFTER);
		assert!(l.challenge(&a2.id).is_some() && l.challenge(&b.id).is_some());
		// At most three web challenges for the same person.
		let _c = issue(&mut l, "u1", key(3), t0 + RESEND_AFTER);
		let e = l.issue_web("u1", "Arthur", key(4), t0 + RESEND_AFTER, P, Lang::Fr).unwrap_err();
		assert_eq!(e.code, "rate_limited");
		assert!(e.message.contains("!connexion"));
		assert!(e.retry_in > 0 && e.retry_in <= CODE_TTL.as_secs());
		// A !login challenge does not count towards them.
		assert!(l.issue_ts("u1", "Arthur", t0).is_ok());
		// At most three pending challenges from the same address.
		let t1 = t0 + MINUTE * 2;
		issue(&mut l, "v1", key(9), t1);
		issue(&mut l, "v2", key(9), t1);
		issue(&mut l, "v3", key(9), t1);
		assert_eq!(l.issue_web("v4", "Bob", key(9), t1, P, Lang::Fr).unwrap_err().code, "rate_limited");
		// Replacing one's own challenge from that address is still possible.
		assert!(l.issue_web("v1", "Bob", key(9), t1 + RESEND_AFTER, P, Lang::Fr).is_ok());
	}

	#[test]
	fn request_limits() {
		let t0 = Instant::now();
		let mut l = Login::default();
		// (Person, address) pair: 30 s between requests, 5 per 15 minutes.
		issue(&mut l, "u1", key(1), t0);
		let e = l.issue_web("u1", "Arthur", key(1), t0 + Duration::from_secs(10), P, Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.retry_in), ("rate_limited", 20));
		// The duration is not written in the message: the dashboard counts it down.
		assert!(!e.message.chars().any(|c| c.is_ascii_digit()), "{}", e.message);
		let mut t = t0;
		for _ in 1..PAIR_REQUESTS {
			t += RESEND_AFTER;
			issue(&mut l, "u1", key(1), t);
		}
		let e = l.issue_web("u1", "Arthur", key(1), t + RESEND_AFTER, P, Lang::Fr).unwrap_err();
		assert_eq!(e.code, "rate_limited");
		assert_eq!(e.retry_in, (WINDOW - (t + RESEND_AFTER - t0)).as_secs());
		assert!(l.issue_web("u1", "Arthur", key(1), t0 + WINDOW, P, Lang::Fr).is_ok(), "sliding window");

		// Per person, across all addresses: 15 per 15 minutes.
		let mut l = Login::default();
		for i in 0..UID_REQUESTS as u32 {
			let now = t0 + Duration::from_secs(u64::from(i));
			let c = l.issue_web("u1", "Arthur", key(100 + i), now, P, Lang::Fr).unwrap();
			l.cancel(&c.id);
			l.sends = Log::default();
		}
		let e = l.issue_web("u1", "Arthur", key(999), t0 + MINUTE, P, Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.retry_in), ("rate_limited", (WINDOW - MINUTE).as_secs()));
		assert!(e.message.contains("cette personne"));

		// Per address: 10 requests per 15 minutes, whether or not the nickname is found.
		let mut l = Login::default();
		for _ in 0..IP_REQUESTS {
			assert!(l.begin_request(key(1), t0, Lang::Fr).is_ok());
		}
		let e = l.begin_request(key(1), t0, Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.retry_in), ("rate_limited", WINDOW.as_secs()));
		assert!(l.begin_request(key(2), t0, Lang::Fr).is_ok(), "other address");
		assert!(l.begin_request(key(1), t0 + WINDOW, Lang::Fr).is_ok());

		// Whole server: 6 codes sent per minute.
		let mut l = Login::default();
		for i in 0..GLOBAL_SENDS as u32 {
			issue(&mut l, &format!("g{}", i), key(i), t0);
		}
		let e = l.issue_web("g9", "Zoé", key(50), t0 + Duration::from_secs(20), P, Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.retry_in), ("rate_limited", 40));
		assert_eq!(e.message, "Trop de demandes en ce moment.");
		assert!(l.issue_web("g9", "Zoé", key(50), t0 + MINUTE, P, Lang::Fr).is_ok());
	}

	#[test]
	fn address_lock_separate_from_uid() {
		let t0 = Instant::now();
		let mut l = Login::default();
		// 5 wrong codes from one address: it is locked out (codes only).
		let mut t = t0;
		for i in 0..MAX_CODE_FAILURES as u32 {
			let c = issue(&mut l, &format!("p{}", i), key(1), t);
			assert!(matches!(l.verify(Target::Id(&c.id), &wrong(&c.code), key(1), t), Verdict::Wrong { .. }));
			l.cancel(&c.id);
			t += Duration::from_secs(1);
		}
		let c = issue(&mut l, "p9", key(2), t);
		assert!(matches!(l.begin_request(key(1), t, Lang::Fr), Err(Refusal { code: "locked_out", .. })));
		assert!(matches!(l.verify(Target::Id(&c.id), &code(&c.code), key(1), t), Verdict::LockedOut(_)));
		// The other address is not affected.
		assert!(l.begin_request(key(2), t, Lang::Fr).is_ok());
		let e = locked_out(Duration::from_secs(14 * 60 + 5), Lang::Fr);
		assert_eq!((e.code, e.message.as_str(), e.retry_in), ("locked_out", "Trop d'essais.", 845));
	}

	/// `n` wrong codes on web challenges for `uid`, each from its own address.
	fn fail_uid(l: &mut Login, uid: &str, n: usize, start: Instant, step: Duration, next_key: &mut u32) -> Vec<Verdict> {
		let mut out = Vec::new();
		for i in 0..n {
			let now = start + step * i as u32;
			*next_key += 1;
			let k = key(*next_key);
			let c = l.issue_web(uid, "Arthur", k, now, P, Lang::Fr);
			let Ok(c) = c else {
				out.push(Verdict::Busy);
				continue;
			};
			out.push(l.verify(Target::Id(&c.id), &wrong(&c.code), k, now));
			// The challenge is removed so the person does not hit the limit (3 challenges at most).
			l.cancel(&c.id);
			// New addresses: only the per-person limits apply.
			l.uid_requests.remove(uid);
			l.sends = Log::default();
		}
		out
	}

	fn lock_of(v: &[Verdict]) -> Vec<Duration> {
		v.iter()
			.filter_map(|v| match v {
				Verdict::Wrong { alert: Some(Alert::UidLocked { lock, .. }), .. } => Some(*lock),
				_ => None,
			})
			.collect()
	}

	#[test]
	fn progressive_uid_lock() {
		let t0 = Instant::now();
		let mut l = Login::default();
		let mut k = 0;
		let v = fail_uid(&mut l, "u1", UID_FAILURES_BURST, t0, Duration::from_secs(1), &mut k);
		assert_eq!(lock_of(&v), [UID_LOCKS[0]], "10 wrong → 15 min (alert only once)");
		let t = t0 + Duration::from_secs(9);
		assert!(l.uid_lock("u1", t).is_some());
		// While locked: no more codes from the site, existing challenge refused.
		let e = l.issue_web("u1", "Arthur", key(5000), t, P, Lang::Fr).unwrap_err();
		assert_eq!(e.code, "locked_out");
		assert!(e.message.contains("!connexion"));
		// !login is not subject to the lock, and its wrong codes do not count against the person.
		let code_ts = l.issue_ts("u1", "Arthur", t).unwrap();
		assert!(matches!(l.verify(Target::Uid(Some("u1")), &wrong(&code_ts), key(6000), t), Verdict::Wrong { alert: None, .. }));
		assert_eq!(
			l.verify(Target::Uid(Some("u1")), &code(&code_ts), key(6000), t),
			Verdict::Right { uid: "u1".into(), name: "Arthur".into() }
		);
		// After expiry: 10 wrong codes → 1 h, then 24 h.
		let t1 = t + UID_LOCKS[0];
		assert!(l.uid_lock("u1", t1).is_none());
		let v = fail_uid(&mut l, "u1", UID_FAILURES_BURST, t1, Duration::from_secs(1), &mut k);
		assert_eq!(lock_of(&v), [UID_LOCKS[1]]);
		let t2 = t1 + Duration::from_secs(9) + UID_LOCKS[1];
		assert!(l.uid_lock("u1", t2).is_none());
		let v = fail_uid(&mut l, "u1", UID_FAILURES_BURST, t2, Duration::from_secs(1), &mut k);
		let locks = lock_of(&v);
		assert_eq!(locks.len(), 1);
		assert!(locks[0] >= UID_LOCKS[2] - Duration::from_secs(60), "{:?}", locks);
		// Another person is not affected.
		assert!(l.uid_lock("u2", t2).is_none());
	}

	#[test]
	fn daily_uid_cap() {
		// 30 wrong codes spread over 23 h (never 10 within 15 min): locked until the 24 h window drops
		// back below 30.
		let t0 = Instant::now();
		let mut l = Login::default();
		let mut k = 0;
		let step = Duration::from_secs(23 * 3600 / 29);
		let v = fail_uid(&mut l, "u1", UID_FAILURES_DAY, t0, step, &mut k);
		let locks = lock_of(&v);
		assert_eq!(locks.len(), 1, "alert only once");
		assert!(matches!(v.last(), Some(Verdict::Wrong { alert: Some(_), .. })), "at the 30th wrong code");
		let last = t0 + step * 29;
		let left = l.uid_lock("u1", last).unwrap();
		assert_eq!(left, DAY - step * 29);
		assert!(l.uid_lock("u1", t0 + DAY).is_none(), "the first one left the window");
		assert_eq!(lock_text(Duration::from_secs(15 * 60)), "15 min");
		assert_eq!(lock_text(Duration::from_secs(3600)), "1 h");
		assert_eq!(lock_text(DAY), "24 h");
	}

	#[test]
	fn ts_challenges() {
		let t0 = Instant::now();
		let mut l = Login::default();
		let c1 = l.issue_ts("u1", "Arthur", t0).unwrap();
		// 30 s between two requests.
		assert_eq!(l.issue_ts("u1", "Arthur", t0 + Duration::from_secs(5)), Err(TsRefusal::Wait(Duration::from_secs(25))));
		// One challenge per person: the new one replaces the old one.
		let c2 = l.issue_ts("u1", "Arthur", t0 + RESEND_AFTER).unwrap();
		let t = t0 + RESEND_AFTER;
		if c1 != c2 {
			assert!(matches!(l.verify(Target::Uid(Some("u1")), &code(&c1), key(1), t), Verdict::Wrong { .. }));
		}
		// Not bound to an address: any address can validate it.
		assert_eq!(
			l.verify(Target::Uid(Some("u1")), &code(&c2), key(7), t),
			Verdict::Right { uid: "u1".into(), name: "Arthur".into() }
		);
		// Unknown nickname or no !login challenge.
		assert_eq!(l.verify(Target::Uid(None), &code(&c2), key(7), t), Verdict::Expired);
		assert_eq!(l.verify(Target::Uid(Some("u2")), &code(&c2), key(7), t), Verdict::Expired);
		// A web challenge cannot be validated by nickname.
		let w = issue(&mut l, "u3", key(1), t);
		assert_eq!(l.verify(Target::Uid(Some("u3")), &code(&w.code), key(1), t), Verdict::Expired);
		// Three wrong attempts: challenge cancelled, the person is notified (once).
		let t = t + RESEND_AFTER;
		let c3 = l.issue_ts("u1", "Arthur", t).unwrap();
		let bad = wrong(&c3);
		assert!(matches!(l.verify(Target::Uid(Some("u1")), &bad, key(8), t), Verdict::Wrong { left: 2, alert: None, .. }));
		assert!(matches!(l.verify(Target::Uid(Some("u1")), &bad, key(9), t), Verdict::Wrong { left: 1, alert: None, .. }));
		assert_eq!(
			l.verify(Target::Uid(Some("u1")), &bad, key(10), t),
			Verdict::Wrong { left: 0, failures: 1, alert: Some(Alert::TsCancelled { uid: "u1".into() }) }
		);
		assert_eq!(l.verify(Target::Uid(Some("u1")), &code(&c3), key(10), t), Verdict::Expired);
		// 5 codes per 15 minutes.
		let mut l = Login::default();
		let mut t = t0;
		for _ in 0..TS_REQUESTS {
			l.issue_ts("u1", "Arthur", t).unwrap();
			t += RESEND_AFTER;
		}
		assert_eq!(l.issue_ts("u1", "Arthur", t), Err(TsRefusal::Wait(WINDOW - RESEND_AFTER * TS_REQUESTS as u32)));
	}

	#[test]
	fn full_tables_refuse_without_eviction() {
		let t0 = Instant::now();
		let mut l = Login::default();
		// Wrong-code table full, with one locked-out address: a new address can neither be counted nor
		// evict the lockout.
		for i in 0..MAX_ENTRIES as u32 {
			let log = l.code_failures.entry(key(i)).or_default();
			for _ in 0..if i == 0 { MAX_CODE_FAILURES } else { 1 } {
				log.push(t0);
			}
		}
		let c = issue(&mut l, "u1", key(5000), t0);
		assert_eq!(l.verify(Target::Id(&c.id), &code(&c.code), key(5000), t0), Verdict::Busy);
		assert!(l.key_locked(key(0), t0).is_some(), "lockout kept");
		assert_eq!(l.code_failures.len(), MAX_ENTRIES);
		// An address already tracked can still be verified.
		let c = issue(&mut l, "u2", key(1), t0);
		assert!(matches!(l.verify(Target::Id(&c.id), &code(&c.code), key(1), t0), Verdict::Right { .. }));
		// Per-address request table full.
		for i in 0..MAX_ENTRIES as u32 {
			l.ip_requests.entry(key(10_000 + i)).or_default().push(t0);
		}
		assert_eq!(l.begin_request(key(99_999), t0, Lang::Fr).unwrap_err().code, "rate_limited");
		// Challenges: 500 at most, a live challenge is never evicted.
		let mut l = Login::default();
		for i in 0..MAX_CHALLENGES as u32 {
			l.insert(&format!("x{}", i), "X", "123456", Origin::Ts, t0);
		}
		assert_eq!(l.issue_web("u1", "Arthur", key(1), t0, P, Lang::Fr).unwrap_err().code, "rate_limited");
		assert_eq!(l.issue_ts("u1", "Arthur", t0), Err(TsRefusal::Busy));
		assert_eq!(l.challenges.len(), MAX_CHALLENGES);
		// Expired challenges are pruned.
		assert!(l.issue_ts("u1", "Arthur", t0 + CODE_TTL).is_ok());
	}

	#[test]
	fn names_rate_limit() {
		let t0 = Instant::now();
		let mut l = Login::default();
		for _ in 0..20 {
			assert!(l.allow_names(key(1), t0));
		}
		assert!(!l.allow_names(key(1), t0));
		assert!(l.allow_names(key(2), t0), "other address");
		let t = t0 + Duration::from_millis(500);
		assert!(l.allow_names(key(1), t));
		assert!(!l.allow_names(key(1), t));
		// Bucket full again: the entry is forgotten.
		assert!(l.allow_names(key(3), t0 + Duration::from_secs(20)));
		assert!(!l.names.contains_key(&key(1)));
	}

	fn client(clid: u16, name: &str) -> ClientInfo {
		ClientInfo { clid, uid: format!("uid{}", clid), name: name.into(), channel: 1 }
	}

	#[test]
	fn name_search() {
		let clients: Vec<ClientInfo> =
			["Arthur", "arthur_42", "Le Roi Arthur", "Élodie", "Merlin.Enchanteur", "Perceval|AFK", "Ärwen", "Gauvain"]
				.iter()
				.enumerate()
				.map(|(i, n)| client(i as u16 + 1, n))
				.collect();
		assert!(search_names(&clients, "a").is_empty(), "at least 2 characters");
		assert!(search_names(&clients, " ").is_empty());
		// Prefixes of the whole nickname first, then word prefixes; alphabetical order.
		assert_eq!(search_names(&clients, "ar"), ["Arthur", "arthur_42", "Ärwen", "Le Roi Arthur"]);
		assert_eq!(search_names(&clients, "ART"), ["Arthur", "arthur_42", "Le Roi Arthur"]);
		// Accents ignored, separators _ - . | treated as spaces.
		assert_eq!(search_names(&clients, "elo"), ["Élodie"]);
		assert_eq!(search_names(&clients, "ench"), ["Merlin.Enchanteur"]);
		assert_eq!(search_names(&clients, "afk"), ["Perceval|AFK"]);
		assert_eq!(search_names(&clients, "42"), ["arthur_42"]);
		assert_eq!(search_names(&clients, "roi art"), ["Le Roi Arthur"]);
		// Not in the middle of a word.
		assert!(search_names(&clients, "thur").is_empty());
		// At most 8, no duplicates (same identity connected twice).
		let many: Vec<ClientInfo> = (0..12).map(|i| client(i, &format!("Garde {}", i % 10))).collect();
		let r = search_names(&many, "ga");
		assert_eq!(r.len(), MAX_NAMES);
		assert_eq!(r[0], "Garde 0");
		let mut dedup = r.clone();
		dedup.dedup();
		assert_eq!(dedup, r);
		// Query truncated to 32 characters.
		let long = client(99, &"x".repeat(40));
		assert_eq!(search_names(std::slice::from_ref(&long), &"x".repeat(50)).len(), 1);
	}

	#[test]
	fn client_lookup() {
		let clients = vec![client(1, "Arthur"), client(2, "Élodie"), client(3, "elodie"), client(4, "Gauvain")];
		assert_eq!(find_client(&clients, "Arthur").map(|c| c.clid), Some(1));
		assert_eq!(find_client(&clients, "arthur").map(|c| c.clid), Some(1), "case-insensitive if unique");
		assert_eq!(find_client(&clients, "elodie").map(|c| c.clid), Some(3), "exact match first");
		assert!(find_client(&clients, "ELODIE").is_none(), "ambiguous");
		assert_eq!(find_client(&clients, "gauvaïn").map(|c| c.clid), Some(4));
		assert!(find_client(&clients, "Perceval").is_none());
		assert!(find_client(&clients, "--").is_none());
	}

	#[test]
	fn wait_texts() {
		assert_eq!(wait_text(Duration::from_millis(200), Lang::Fr), "1 s");
		assert_eq!(wait_text(Duration::from_secs(25), Lang::Fr), "25 s");
		assert_eq!(wait_text(Duration::from_secs(14 * 60), Lang::Fr), "14 minute(s)");
		assert_eq!(wait_text(Duration::from_secs(25), Lang::En), "25 s");
		assert_eq!(wait_text(Duration::from_secs(14 * 60), Lang::En), "14 minutes");
		assert_eq!(wait_text(Duration::from_secs(120), Lang::En), "2 minutes");
		assert_eq!(secs_up(Duration::from_millis(1500)), 2);
	}

	/// Refusals in English name the English command and contain no French.
	#[test]
	fn english_refusals() {
		use crate::i18n::tests::assert_english;
		let t0 = Instant::now();
		let mut l = Login::default();
		let e = uid_locked(Duration::from_secs(60), P, Lang::En);
		assert_eq!(e.message, "Code login is blocked for this person. They can send !login to the bot in a private message.");
		let mut texts = vec![e.message, busy(Lang::En).message, locked_out(Duration::from_secs(5), Lang::En).message];
		l.issue_web("u1", "Arthur", key(1), t0, P, Lang::En).unwrap();
		texts.push(l.issue_web("u1", "Arthur", key(1), t0, P, Lang::En).unwrap_err().message);
		l.issue_web("u1", "Arthur", key(2), t0, P, Lang::En).unwrap();
		l.issue_web("u1", "Arthur", key(3), t0, P, Lang::En).unwrap();
		let e = l.issue_web("u1", "Arthur", key(4), t0, P, Lang::En).unwrap_err();
		assert!(e.message.contains("!login"), "{}", e.message);
		texts.push(e.message);
		for _ in 0..IP_REQUESTS {
			l.begin_request(key(9), t0, Lang::En).unwrap();
		}
		texts.push(l.begin_request(key(9), t0, Lang::En).unwrap_err().message);
		texts.push(wait_text(Duration::from_secs(300), Lang::En));
		for t in &texts {
			assert_english(t);
		}
	}
}
