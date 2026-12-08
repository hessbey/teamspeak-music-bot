//! Listening statistics: each track played is appended to `history.jsonl` (one JSON line per
//! play); the statistics are computed on demand.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
pub use crate::people::{Directory, PersonKey};

/// Name recorded for what is started from the dashboard (excluded from the people rankings).
pub const DASHBOARD_REQUESTER: &str = "Tableau de bord";

/// Maximum number of history lines read back (the most recent ones).
const MAX_LINES: usize = 300_000;
/// Maximum number of people returned in the per-user statistics.
const MAX_USERS: usize = 200;
/// Maximum number of other nicknames shown for a person.
const MAX_AKA: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
	/// Start of the play (Unix seconds).
	pub t: u64,
	pub title: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub link: Option<String>,
	/// `youtube`, `spotify`, `apple`, `soundcloud`, `autre` (other).
	pub src: String,
	/// Who requested it.
	pub by: String,
	/// Seconds actually played.
	pub secs: u64,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub dur: Option<u64>,
	/// `fini` (finished), `passe` (skipped), `arret` (stopped), `echec` (failed).
	pub end: String,
	/// Listeners in the channel when the entry was recorded.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub listeners: Option<u32>,
	/// Actual listening time of each person present in the channel (display name → seconds).
	#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
	pub heard: BTreeMap<String, u64>,
	/// Who skipped the track (`end` = `passe`): the user's name, or the dashboard.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub skipped_by: Option<String>,
	/// TeamSpeak identity of the requester (none in lines written by older versions, nor for the
	/// password session): the statistics follow a person through nickname changes.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub by_uid: Option<String>,
	/// TeamSpeak identity of the listeners of `heard` (name → UID), for those that have one.
	#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
	pub heard_uid: BTreeMap<String, String>,
	/// TeamSpeak identity of `skipped_by`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub skipped_uid: Option<String>,
}

impl Entry {
	/// Listeners: name, identity if known, seconds heard.
	fn listeners(&self) -> impl Iterator<Item = (&str, Option<&str>, u64)> {
		self.heard.iter().map(|(n, s)| (n.as_str(), self.heard_uid.get(n).map(String::as_str), *s))
	}

	fn skipper(&self) -> Option<(&str, Option<&str>)> {
		self.skipped_by.as_deref().map(|n| (n, self.skipped_uid.as_deref()))
	}
}

/// A person as the history records them: their nickname at that moment, and their TeamSpeak
/// identity when known (`None` for the password session).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Who {
	pub name: String,
	pub uid: Option<String>,
}

impl Who {
	pub fn new(name: impl Into<String>, uid: Option<String>) -> Self {
		Self { name: name.into(), uid }
	}
}

impl From<&str> for Who {
	fn from(name: &str) -> Self {
		Self::new(name, None)
	}
}

impl From<String> for Who {
	fn from(name: String) -> Self {
		Self::new(name, None)
	}
}

impl From<&Who> for Who {
	fn from(w: &Who) -> Self {
		w.clone()
	}
}

pub struct History {
	path: PathBuf,
	write: Mutex<()>,
}

#[derive(Debug, Serialize, Default)]
pub struct Totals {
	pub plays: u64,
	pub listened_secs: u64,
	pub skips: u64,
	pub failures: u64,
	pub distinct_tracks: u64,
	pub distinct_requesters: u64,
	/// Plays requested by people (dashboard excluded), to be compared with `distinct_requesters`.
	pub requested_plays: u64,
	/// Cumulative listening time of all listeners (one hour with three people = three hours).
	pub heard_secs: u64,
	/// Distinct people who listened to at least one track.
	pub distinct_listeners: u64,
}

#[derive(Debug, Serialize)]
pub struct TopTrack {
	pub title: String,
	pub link: Option<String>,
	pub plays: u64,
	pub secs: u64,
}

#[derive(Debug, Serialize)]
pub struct TopName {
	pub name: String,
	pub plays: u64,
	pub secs: u64,
}

#[derive(Debug, Serialize)]
pub struct Recent {
	pub t: u64,
	pub title: String,
	pub link: Option<String>,
	pub by: String,
	pub src: String,
	pub end: String,
	pub secs: u64,
	pub skipped_by: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Favorite {
	pub title: String,
	pub link: Option<String>,
	pub plays: u64,
}

/// Statistics of one person over the period.
#[derive(Debug, Serialize)]
pub struct UserStats {
	/// Opaque identifier of the person (`Directory::id_of`): never their TeamSpeak identity.
	pub id: String,
	/// Latest nickname.
	pub name: String,
	/// Other nicknames recorded in the history, the most recent first (at most `MAX_AKA`).
	pub aka: Vec<String>,
	/// Tied to a TeamSpeak identity (`false`: a nickname only).
	pub linked: bool,
	/// Tracks requested and actually played.
	pub requested: u64,
	/// Seconds played from their requests.
	pub requested_secs: u64,
	/// Time spent listening in the bot's channel.
	pub listened_secs: u64,
	/// Tracks they heard at least one second of.
	pub tracks_heard: u64,
	/// Tracks they skipped.
	pub skips: u64,
	/// Distinct tracks requested.
	pub distinct_requested: u64,
	/// Track they requested the most.
	pub favorite: Option<Favorite>,
	/// Source they request the most.
	pub top_source: Option<String>,
	pub first_seen: u64,
	pub last_seen: u64,
}

#[derive(Debug, Serialize)]
pub struct StatsView {
	pub now: u64,
	pub days: u64,
	pub first_play: Option<u64>,
	pub all_time: Totals,
	pub period: Totals,
	pub top_tracks: Vec<TopTrack>,
	pub top_requesters: Vec<TopName>,
	pub sources: Vec<TopName>,
	/// Plays of the period: [start, seconds played] (the browser groups them by day and by hour in
	/// its own time zone).
	pub events: Vec<(u64, u64)>,
	pub recent: Vec<Recent>,
	/// Per person (dashboard excluded), from the biggest listener to the smallest.
	pub users: Vec<UserStats>,
	/// The `users` list was cut at `MAX_USERS` people.
	pub users_truncated: bool,
	/// Members merged by an administrator (sent to those who can change settings only).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub merges: Option<Vec<MergeView>>,
}

/// A merge, as the dashboard shows it.
#[derive(Debug, Serialize)]
pub struct MergeView {
	/// Identifier of the merged person (to undo it).
	pub id: String,
	/// Name of the merged person.
	pub from: String,
	/// `from` is a TeamSpeak identity (`false`: a nickname only).
	pub from_linked: bool,
	/// Name of the member the administrator chose.
	pub into: String,
	/// `into` is a TeamSpeak identity (`false`: a nickname only).
	pub into_linked: bool,
	/// Name the merged member is shown under (the latest nickname of the group).
	pub shown: String,
	pub t: u64,
}

impl History {
	pub fn new(path: &Path) -> Self {
		crate::jsonl::make_private(path);
		Self { path: path.to_path_buf(), write: Mutex::new(()) }
	}

	pub fn append(&self, entries: &[Entry]) {
		if entries.is_empty() {
			return;
		}
		let _guard = self.write.lock().unwrap();
		if let Err(e) = crate::jsonl::append(&self.path, entries) {
			tracing::warn!("Could not save play history ({}): {}", self.path.display(), e);
		}
	}

	pub fn load(&self) -> Vec<Entry> {
		crate::jsonl::load_tail(&self.path, MAX_LINES)
	}

	/// Clears the history (a backup copy is kept).
	pub fn reset(&self) -> Result<(), String> {
		let _guard = self.write.lock().unwrap();
		if self.path.exists() {
			std::fs::rename(&self.path, self.path.with_extension("jsonl.bak")).map_err(|e| e.to_string())?;
		}
		Ok(())
	}
}

/// Owner of a nickname, as far as the history and the server tell.
enum Owner<'a> {
	One(&'a str),
	/// Used by several identities: never linked.
	Many,
}

/// Who each name of the history is. A line records a nickname and, in newer lines, the TeamSpeak
/// identity behind it: the statistics count per identity, under its latest nickname. A nickname
/// recorded alone (older lines) counts for the only identity ever seen with it, if there is one.
/// The administrators' merges come first.
struct Resolver<'a> {
	dir: &'a Directory,
	owners: HashMap<&'a str, Owner<'a>>,
	/// Nicknames named in an administrator's merge: never linked automatically, whatever the
	/// identities seen with them later (the administrator's choice stays as made).
	claimed: HashSet<&'a str>,
	/// Recorded (name, identity) → person (`None`: the dashboard, counted for nobody).
	cache: HashMap<(&'a str, Option<&'a str>), Option<usize>>,
	keys: Vec<PersonKey>,
	index: HashMap<PersonKey, usize>,
	/// Per person: each recorded name with the date it was last used.
	names: Vec<HashMap<&'a str, u64>>,
	/// Per person: one of its lines recorded an identity.
	linked: Vec<bool>,
	/// Latest name recorded with each identity.
	uid_names: HashMap<&'a str, (u64, &'a str)>,
}

impl<'a> Resolver<'a> {
	fn new(entries: &'a [Entry], dir: &'a Directory) -> Self {
		/// `name` was recorded or seen with `uid`.
		fn own<'a>(owners: &mut HashMap<&'a str, Owner<'a>>, name: &'a str, uid: &'a str) {
			if name.is_empty() || name == DASHBOARD_REQUESTER {
				return;
			}
			match owners.get(name) {
				None => {
					owners.insert(name, Owner::One(uid));
				}
				Some(Owner::One(u)) if *u != uid => {
					owners.insert(name, Owner::Many);
				}
				_ => {}
			}
		}
		let mut owners: HashMap<&'a str, Owner<'a>> = HashMap::new();
		for e in entries {
			if let Some(u) = &e.by_uid {
				own(&mut owners, &e.by, u);
			}
			for (name, uid, _) in e.listeners() {
				if let Some(u) = uid {
					own(&mut owners, name, u);
				}
			}
			if let Some((name, Some(u))) = e.skipper() {
				own(&mut owners, name, u);
			}
		}
		for (name, seen) in &dir.names {
			if seen.many {
				owners.insert(name, Owner::Many);
			} else if let Some(u) = &seen.uid {
				own(&mut owners, name, u);
			}
		}
		let claimed = dir
			.merge_list
			.iter()
			.flat_map(|m| [&m.from, &m.into])
			.filter_map(|k| match k {
				PersonKey::Name(n) => Some(n.as_str()),
				PersonKey::Uid(_) => None,
			})
			.collect();
		let mut r = Self {
			dir,
			owners,
			claimed,
			cache: HashMap::new(),
			keys: Vec::new(),
			index: HashMap::new(),
			names: Vec::new(),
			linked: Vec::new(),
			uid_names: HashMap::new(),
		};
		for e in entries {
			r.note(&e.by, e.by_uid.as_deref(), e.t);
			for (name, uid, _) in e.listeners() {
				r.note(name, uid, e.t);
			}
			if let Some((name, uid)) = e.skipper() {
				r.note(name, uid, e.t);
			}
		}
		r
	}

	/// The person a key counts as: merges first (an administrator's choice wins), then the only
	/// identity of a nickname that no merge names.
	fn canonical(&self, mut k: PersonKey) -> PersonKey {
		let mut path: Vec<PersonKey> = Vec::new();
		for _ in 0..16 {
			let next = match (self.dir.merges.get(&k), &k) {
				(Some(into), _) => Some(into.clone()),
				(None, PersonKey::Name(n)) if self.claimed.contains(n.as_str()) => None,
				(None, PersonKey::Name(n)) => match self.owners.get(n.as_str()) {
					Some(Owner::One(u)) => Some(PersonKey::Uid(u.to_string())),
					_ => None,
				},
				(None, PersonKey::Uid(_)) => None,
			};
			match next {
				Some(n) if n != k && !path.contains(&n) => {
					path.push(std::mem::replace(&mut k, n));
				}
				_ => break,
			}
		}
		k
	}

	fn note(&mut self, name: &'a str, uid: Option<&'a str>, t: u64) {
		let Some(i) = self.resolve(name, uid) else { return };
		let last = self.names[i].entry(name).or_insert(t);
		*last = (*last).max(t);
		if let Some(u) = uid {
			self.linked[i] = true;
			let n = self.uid_names.entry(u).or_insert((t, name));
			if t >= n.0 {
				*n = (t, name);
			}
		}
	}

	fn resolve(&mut self, name: &'a str, uid: Option<&'a str>) -> Option<usize> {
		if let Some(i) = self.cache.get(&(name, uid)) {
			return *i;
		}
		let i = if uid.is_none() && name == DASHBOARD_REQUESTER {
			None
		} else {
			let raw = match uid {
				Some(u) => PersonKey::Uid(u.to_string()),
				None => PersonKey::Name(name.to_string()),
			};
			let key = self.canonical(raw);
			Some(match self.index.get(&key) {
				Some(i) => *i,
				None => {
					let i = self.keys.len();
					self.linked.push(matches!(key, PersonKey::Uid(_)));
					self.index.insert(key.clone(), i);
					self.keys.push(key);
					self.names.push(HashMap::new());
					i
				}
			})
		};
		self.cache.insert((name, uid), i);
		i
	}

	/// The person behind a recorded name (all lines were seen by `new`).
	fn of(&self, name: &str, uid: Option<&str>) -> Option<usize> {
		self.cache.get(&(name, uid)).copied().flatten()
	}

	/// Names of a person, the most recent first.
	fn names_of(&self, i: usize) -> Vec<&'a str> {
		let mut v: Vec<(&'a str, u64)> = self.names[i].iter().map(|(n, t)| (*n, *t)).collect();
		v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
		v.into_iter().map(|(n, _)| n).collect()
	}

	/// Latest nickname of a person: the history's, or the one seen on the server since.
	fn name(&self, i: usize) -> String {
		let latest = self.names[i].iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)));
		if let PersonKey::Uid(u) = &self.keys[i] {
			if let Some(seen) = self.dir.uids.get(u) {
				if latest.is_none_or(|(_, t)| seen.t > *t) {
					return seen.name.clone();
				}
			}
		}
		match (latest, &self.keys[i]) {
			(Some((n, _)), _) => n.to_string(),
			(None, PersonKey::Name(n)) => n.clone(),
			(None, PersonKey::Uid(_)) => String::new(),
		}
	}

	/// Name of a key that may not be a person of its own (a merged one).
	fn key_name(&self, k: &PersonKey) -> String {
		match k {
			PersonKey::Name(n) => n.clone(),
			PersonKey::Uid(u) => match (self.uid_names.get(u.as_str()), self.dir.uids.get(u)) {
				(Some((t, _)), Some(seen)) if seen.t > *t => seen.name.clone(),
				(Some((_, n)), _) => n.to_string(),
				(None, Some(seen)) => seen.name.clone(),
				(None, None) => String::new(),
			},
		}
	}

	/// Name under which the statistics show the person a key counts as.
	fn shown_name(&self, k: &PersonKey) -> String {
		let group = self.canonical(k.clone());
		match self.index.get(&group) {
			Some(i) => self.name(*i),
			None => self.key_name(&group),
		}
	}

	fn merge_views(&self) -> Vec<MergeView> {
		self.dir
			.merge_list
			.iter()
			.map(|m| MergeView {
				id: self.dir.id_of(&m.from),
				from: self.key_name(&m.from),
				from_linked: matches!(m.from, PersonKey::Uid(_)),
				into: self.key_name(&m.into),
				into_linked: matches!(m.into, PersonKey::Uid(_)),
				shown: self.shown_name(&m.into),
				t: m.t,
			})
			.collect()
	}
}

/// The people shown under the identifiers `ids` (`UserStats::id`) in the statistics of `entries`,
/// with their name.
pub fn find_people(entries: &[Entry], dir: &Directory, ids: &[&str]) -> Vec<Option<(PersonKey, String)>> {
	let r = Resolver::new(entries, dir);
	let known: HashMap<String, usize> = (0..r.keys.len()).map(|i| (dir.id_of(&r.keys[i]), i)).collect();
	ids.iter().map(|id| known.get(*id).map(|i| (r.keys[*i].clone(), r.name(*i)))).collect()
}

/// The merges, named as the statistics of `entries` show their members.
pub fn merge_views(entries: &[Entry], dir: &Directory) -> Vec<MergeView> {
	Resolver::new(entries, dir).merge_views()
}

/// Name under which the statistics of `entries` show the person `k` counts as (after the merges).
pub fn shown_name(entries: &[Entry], dir: &Directory, k: &PersonKey) -> String {
	Resolver::new(entries, dir).shown_name(k)
}

fn totals(entries: &[&Entry], r: &Resolver) -> Totals {
	let mut tracks = HashSet::new();
	let mut people = HashSet::new();
	let mut listeners = HashSet::new();
	let mut t = Totals::default();
	for e in entries {
		if e.end == "echec" {
			t.failures += 1;
			continue;
		}
		for (name, uid, secs) in e.listeners() {
			if let Some(p) = r.of(name, uid).filter(|_| secs > 0) {
				t.heard_secs += secs;
				listeners.insert(p);
			}
		}
		t.plays += 1;
		t.listened_secs += e.secs;
		if e.end == "passe" {
			t.skips += 1;
		}
		tracks.insert(e.title.to_lowercase());
		if let Some(p) = r.of(&e.by, e.by_uid.as_deref()) {
			people.insert(p);
			t.requested_plays += 1;
		}
	}
	t.distinct_tracks = tracks.len() as u64;
	t.distinct_requesters = people.len() as u64;
	t.distinct_listeners = listeners.len() as u64;
	t
}

#[derive(Default)]
struct UserAcc<'a> {
	requested: u64,
	requested_secs: u64,
	listened_secs: u64,
	tracks_heard: u64,
	skips: u64,
	/// Title (lowercased) → (first title seen, link, requests, seconds).
	tracks: HashMap<String, (&'a str, Option<&'a str>, u64, u64)>,
	sources: HashMap<&'a str, u64>,
	/// First and last play in which the person appears.
	seen: Option<(u64, u64)>,
}

impl UserAcc<'_> {
	fn seen(&mut self, t: u64) {
		self.seen = Some(self.seen.map_or((t, t), |(a, b)| (a.min(t), b.max(t))));
	}
}

/// Per-person aggregates: requests played, listening time, tracks skipped. Failed plays and the
/// dashboard do not count.
fn users(played: &[&&Entry], r: &Resolver) -> (Vec<UserStats>, bool) {
	let mut acc: HashMap<usize, UserAcc> = HashMap::new();
	for e in played {
		if let Some(p) = r.of(&e.by, e.by_uid.as_deref()) {
			let u = acc.entry(p).or_default();
			u.requested += 1;
			u.requested_secs += e.secs;
			let t = u.tracks.entry(e.title.to_lowercase()).or_insert((e.title.as_str(), e.link.as_deref(), 0, 0));
			t.2 += 1;
			t.3 += e.secs;
			*u.sources.entry(e.src.as_str()).or_default() += 1;
			u.seen(e.t);
		}
		for (name, uid, secs) in e.listeners() {
			if let Some(p) = r.of(name, uid).filter(|_| secs > 0) {
				let u = acc.entry(p).or_default();
				u.listened_secs += secs;
				u.tracks_heard += 1;
				u.seen(e.t);
			}
		}
		if let Some(p) = e.skipper().and_then(|(name, uid)| r.of(name, uid)) {
			let u = acc.entry(p).or_default();
			u.skips += 1;
			u.seen(e.t);
		}
	}
	let mut out: Vec<UserStats> = acc
		.into_iter()
		.map(|(p, u)| {
			let favorite = u
				.tracks
				.values()
				.max_by(|a, b| a.2.cmp(&b.2).then(a.3.cmp(&b.3)).then(b.0.cmp(a.0)))
				.map(|t| Favorite { title: t.0.to_string(), link: t.1.map(str::to_string), plays: t.2 });
			let (first_seen, last_seen) = u.seen.unwrap_or_default();
			let top_source = u.sources.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(s, _)| s.to_string());
			let name = r.name(p);
			let aka = r.names_of(p).into_iter().filter(|n| *n != name).take(MAX_AKA).map(str::to_string).collect();
			UserStats {
				id: r.dir.id_of(&r.keys[p]),
				name,
				aka,
				linked: r.linked[p],
				requested: u.requested,
				requested_secs: u.requested_secs,
				listened_secs: u.listened_secs,
				tracks_heard: u.tracks_heard,
				skips: u.skips,
				distinct_requested: u.tracks.len() as u64,
				favorite,
				top_source,
				first_seen,
				last_seen,
			}
		})
		.collect();
	out.sort_by(|a, b| {
		b.listened_secs
			.cmp(&a.listened_secs)
			.then(b.requested.cmp(&a.requested))
			.then(b.requested_secs.cmp(&a.requested_secs))
			.then(a.name.cmp(&b.name))
			.then(a.id.cmp(&b.id))
	});
	let truncated = out.len() > MAX_USERS;
	out.truncate(MAX_USERS);
	(out, truncated)
}

/// Statistics over the last `days` days, per person as `dir` resolves them.
pub fn compute(entries: &[Entry], dir: &Directory, now: u64, days: u64) -> StatsView {
	compute_with(entries, dir, now, days, false)
}

/// `compute`, plus the list of merges (for those who may undo them).
pub fn compute_with(entries: &[Entry], dir: &Directory, now: u64, days: u64, with_merges: bool) -> StatsView {
	let r = Resolver::new(entries, dir);
	let since = now.saturating_sub(days * 86_400);
	let all: Vec<&Entry> = entries.iter().collect();
	let period: Vec<&Entry> = entries.iter().filter(|e| e.t >= since).collect();
	let played: Vec<&&Entry> = period.iter().filter(|e| e.end != "echec").collect();

	let mut by_track: HashMap<String, TopTrack> = HashMap::new();
	let mut by_person: HashMap<usize, TopName> = HashMap::new();
	let mut by_source: HashMap<&str, TopName> = HashMap::new();
	for e in &played {
		let t = by_track.entry(e.title.to_lowercase()).or_insert_with(|| TopTrack {
			title: e.title.clone(),
			link: e.link.clone(),
			plays: 0,
			secs: 0,
		});
		t.plays += 1;
		t.secs += e.secs;
		if let Some(p) = r.of(&e.by, e.by_uid.as_deref()) {
			let p = by_person.entry(p).or_insert_with(|| TopName { name: r.name(p), plays: 0, secs: 0 });
			p.plays += 1;
			p.secs += e.secs;
		}
		let s = by_source.entry(e.src.as_str()).or_insert_with(|| TopName { name: e.src.clone(), plays: 0, secs: 0 });
		s.plays += 1;
		s.secs += e.secs;
	}
	let sort = |mut v: Vec<TopName>| {
		v.sort_by(|a, b| b.plays.cmp(&a.plays).then(b.secs.cmp(&a.secs)).then(a.name.cmp(&b.name)));
		v
	};
	let mut top_tracks: Vec<TopTrack> = by_track.into_values().collect();
	top_tracks.sort_by(|a, b| b.plays.cmp(&a.plays).then(b.secs.cmp(&a.secs)).then(a.title.cmp(&b.title)));
	top_tracks.truncate(15);
	let mut top_requesters = sort(by_person.into_values().collect());
	top_requesters.truncate(15);

	// The names recorded at the time: this is a log.
	let mut recent: Vec<Recent> = entries
		.iter()
		.rev()
		.take(25)
		.map(|e| Recent {
			t: e.t,
			title: e.title.clone(),
			link: e.link.clone(),
			by: e.by.clone(),
			src: e.src.clone(),
			end: e.end.clone(),
			secs: e.secs,
			skipped_by: e.skipped_by.clone(),
		})
		.collect();
	recent.truncate(25);
	let (users, users_truncated) = users(&played, &r);

	StatsView {
		now,
		days,
		first_play: entries.iter().map(|e| e.t).min(),
		all_time: totals(&all, &r),
		period: totals(&period, &r),
		top_tracks,
		top_requesters,
		sources: sort(by_source.into_values().collect()),
		events: played.iter().rev().take(50_000).map(|e| (e.t, e.secs)).collect(),
		recent,
		users,
		users_truncated,
		merges: with_merges.then(|| r.merge_views()),
	}
}

/// Long duration: "3 h 25 min" / "42 min" (en), "3 h 25" / "42 min" (fr), like the dashboard.
fn fmt_hours(secs: u64, l: Lang) -> String {
	let h = secs / 3600;
	let m = (secs % 3600) / 60;
	if h > 0 {
		tr!(l, en: format!("{} h {} min", h, m), fr: format!("{} h {:02}", h, m))
	} else {
		format!("{} min", m)
	}
}

/// Short summary for the `!stats` command, in `l`.
pub fn chat_summary(v: &StatsView, prefix: &str, l: Lang) -> String {
	use crate::text::escape;
	if v.all_time.plays == 0 {
		return tr!(l,
			en: format!("No statistics yet: play a track with {}play.", prefix),
			fr: format!("Aucune statistique pour l'instant : lance un titre avec {}play.", prefix),
		);
	}
	let tracks = |n: u64| l.plural(n, "track", "tracks");
	let mut out = tr!(l,
		en: format!(
			"[b]Statistics[/b] — all time: {} {} played, {} listened.\n[b]Last {} days:[/b] {} {}, {}, {} skipped.",
			v.all_time.plays,
			tracks(v.all_time.plays),
			fmt_hours(v.all_time.listened_secs, l),
			v.days,
			v.period.plays,
			tracks(v.period.plays),
			fmt_hours(v.period.listened_secs, l),
			v.period.skips
		),
		fr: format!(
			"[b]Statistiques[/b] — depuis le début : {} titre(s) joué(s), {} d'écoute.\n[b]{} derniers jours :[/b] {} titre(s), {}, {} passé(s).",
			v.all_time.plays,
			fmt_hours(v.all_time.listened_secs, l),
			v.days,
			v.period.plays,
			fmt_hours(v.period.listened_secs, l),
			v.period.skips
		),
	);
	if !v.top_tracks.is_empty() {
		out.push_str(tr!(l, en: "\n[b]Most played:[/b]", fr: "\n[b]Les plus joués :[/b]"));
		for (i, t) in v.top_tracks.iter().take(5).enumerate() {
			out.push_str(&format!("\n{}. {} ({}×)", i + 1, escape(&t.title), t.plays));
		}
	}
	if let Some(u) = v.users.first().filter(|u| u.listened_secs > 0) {
		let (name, time) = (escape(&u.name), fmt_hours(u.listened_secs, l));
		out.push_str(&tr!(l,
			en: format!("\n[b]Top listener:[/b] {} ({} listened, {} {} heard)", name, time, u.tracks_heard, tracks(u.tracks_heard)),
			fr: format!("\n[b]Plus grand auditeur :[/b] {} ({} d'écoute, {} titre(s) entendu(s))", name, time, u.tracks_heard),
		));
	}
	// Taken from `top_requesters`, which, unlike `users`, is not limited to the 200 biggest
	// listeners.
	if let Some(p) = v.top_requesters.first() {
		let (name, time) = (escape(&p.name), fmt_hours(p.secs, l));
		out.push_str(&tr!(l,
			en: format!("\n[b]Top DJ:[/b] {} ({} {} requested, {})", name, p.plays, tracks(p.plays), time),
			fr: format!("\n[b]Plus gros DJ :[/b] {} ({} titre(s) demandé(s), {})", name, p.plays, time),
		));
	}
	out
}

#[cfg(test)]
mod tests {
	use std::io::Write;

	use super::*;

	fn e(t: u64, title: &str, by: &str, secs: u64, end: &str) -> Entry {
		Entry {
			t,
			title: title.into(),
			link: None,
			src: "youtube".into(),
			by: by.into(),
			secs,
			dur: Some(200),
			end: end.into(),
			listeners: Some(2),
			heard: BTreeMap::new(),
			skipped_by: None,
			by_uid: None,
			heard_uid: BTreeMap::new(),
			skipped_uid: None,
		}
	}

	fn heard(mut x: Entry, who: &[(&str, u64)]) -> Entry {
		x.heard = who.iter().map(|(n, s)| (n.to_string(), *s)).collect();
		x
	}

	fn skipped(mut x: Entry, by: &str) -> Entry {
		x.skipped_by = Some(by.into());
		x
	}

	/// Requested by `uid` (under the name of the line).
	fn uid(mut x: Entry, uid: &str) -> Entry {
		x.by_uid = Some(uid.into());
		x
	}

	/// Heard by people with an identity: (name, uid, seconds).
	fn heard_by(mut x: Entry, who: &[(&str, &str, u64)]) -> Entry {
		for (n, u, s) in who {
			x.heard.insert(n.to_string(), *s);
			x.heard_uid.insert(n.to_string(), u.to_string());
		}
		x
	}

	const U1: &str = "QmFzZTY0SWRlbnRpdHlPbmU9PT0=";
	const U2: &str = "QW5vdGhlcklkZW50aXR5VHdvPT0=";

	#[test]
	fn nickname_change_keeps_one_person() {
		let now = 100_000_000;
		let entries = vec![
			heard_by(uid(e(now - 900, "A", "Arthur", 100, "fini"), U1), &[("Arthur", U1, 100), ("Merlin", U2, 100)]),
			heard_by(uid(e(now - 500, "B", "Roi Arthur", 50, "fini"), U1), &[("Roi Arthur", U1, 50), ("Merlin", U2, 50)]),
			{
				let mut x = heard_by(uid(e(now - 100, "C", "Merlin", 30, "passe"), U2), &[("Roi Arthur", U1, 30)]);
				x.skipped_by = Some("Roi Arthur".into());
				x.skipped_uid = Some(U1.into());
				x
			},
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		assert_eq!(v.users.len(), 2, "one member per identity");
		let arthur = &v.users[0];
		assert_eq!(arthur.name, "Roi Arthur", "the latest nickname");
		assert_eq!(arthur.aka, ["Arthur"]);
		assert!(arthur.linked);
		assert_eq!((arthur.requested, arthur.listened_secs, arthur.tracks_heard, arthur.skips), (2, 180, 3, 1));
		assert_eq!(v.period.distinct_requesters, 2);
		assert_eq!(v.period.distinct_listeners, 2);
		assert_eq!(v.top_requesters[0].name, "Roi Arthur");
		assert_eq!(v.top_requesters[0].plays, 2);
		assert_eq!(v.recent[2].by, "Arthur", "the log keeps the name of the time");
		let en = chat_summary(&v, "!", Lang::En);
		assert!(en.contains("Top listener:[/b] Roi Arthur (3 min listened, 3 tracks heard)"), "{}", en);
		assert!(en.contains("Top DJ:[/b] Roi Arthur (2 tracks"), "{}", en);
		// A nickname seen on the server since then wins over the history.
		let mut dir = Directory::default();
		dir.see("Arthur Pendragon", U1, now);
		let v = compute(&entries, &dir, now, 30);
		assert_eq!(v.users[0].name, "Arthur Pendragon");
		assert_eq!(v.users[0].aka, ["Roi Arthur", "Arthur"], "the history's names, most recent first");
		// But not an older one.
		let mut dir = Directory::default();
		dir.see("Vieil Arthur", U1, now - 5000);
		assert_eq!(compute(&entries, &dir, now, 30).users[0].name, "Roi Arthur");
	}

	#[test]
	fn old_lines_linked_when_safe() {
		let now = 100_000_000;
		let entries = vec![
			// Before identities were recorded.
			heard(
				e(now - 900, "A", "Arthur", 100, "fini"),
				&[("Arthur", 100), ("Merlin", 100), ("Lancelot", 60), ("Perceval", 10)],
			),
			// Arthur since: a single identity.
			uid(e(now - 500, "B", "Arthur", 50, "fini"), U1),
			// "Merlin" was used by two identities: the old line is not given to either.
			uid(e(now - 400, "C", "Merlin", 20, "fini"), U2),
			uid(e(now - 300, "D", "Merlin", 20, "fini"), "autre"),
		];
		let mut dir = Directory::default();
		// Lancelot never played since, but the bot saw him on the server.
		dir.see("Lancelot", "u-lancelot", now - 50);
		// Perceval: seen with two identities on the server.
		dir.see("Perceval", "u-p1", now - 50);
		dir.see("Perceval", "u-p2", now - 40);
		let v = compute(&entries, &dir, now, 30);
		let find = |name: &str| v.users.iter().filter(|u| u.name == name).collect::<Vec<_>>();
		let arthur = find("Arthur");
		assert_eq!(arthur.len(), 1);
		assert_eq!((arthur[0].requested, arthur[0].listened_secs, arthur[0].linked), (2, 100, true));
		let merlin = find("Merlin");
		assert_eq!(merlin.len(), 3, "two identities and the old nickname, apart");
		assert_eq!(merlin.iter().filter(|u| !u.linked).count(), 1);
		let ids: HashSet<&str> = merlin.iter().map(|u| u.id.as_str()).collect();
		assert_eq!(ids.len(), 3, "distinct identifiers");
		let lancelot = find("Lancelot");
		assert!(lancelot[0].linked, "linked through what the bot saw");
		assert!(!find("Perceval")[0].linked, "shared on the server: not linked");
		let sum = |f: fn(&UserStats) -> u64| v.users.iter().map(f).sum::<u64>();
		assert_eq!(sum(|u| u.listened_secs), v.period.heard_secs);
		assert_eq!(v.users.iter().filter(|u| u.requested > 0).count() as u64, v.period.distinct_requesters);
		assert_eq!(v.users.iter().filter(|u| u.listened_secs > 0).count() as u64, v.period.distinct_listeners);
	}

	#[test]
	fn merges() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 900, "A", "Vieux", 10, "fini"),
			uid(e(now - 800, "B", "Arthur", 20, "fini"), U1),
			uid(e(now - 700, "C", "Arturo", 30, "fini"), U2),
			e(now - 600, "D", "Encore", 40, "fini"),
			e(now - 500, "E", "Arthur", 50, "fini"),
		];
		let count = |dir: &Directory| compute(&entries, dir, now, 30).users.len();
		let base = Directory::default();
		assert_eq!(count(&base), 4, "Vieux, Arthur (with its old line), Arturo, Encore");
		let mut dir = Directory::default();
		// A nickname into an identity, an identity into another, and a chain.
		dir.merge(PersonKey::Name("Vieux".into()), PersonKey::Uid(U1.into()));
		dir.merge(PersonKey::Uid(U2.into()), PersonKey::Uid(U1.into()));
		dir.merge(PersonKey::Name("Encore".into()), PersonKey::Name("Vieux".into()));
		let v = compute_with(&entries, &dir, now, 30, true);
		assert_eq!(v.users.len(), 1);
		let u = &v.users[0];
		assert_eq!((u.requested, u.requested_secs), (5, 150));
		assert_eq!(u.name, "Arthur", "the latest name of the history");
		assert_eq!(u.aka, ["Encore", "Arturo", "Vieux"]);
		assert_eq!(v.period.distinct_requesters, 1);
		let m = v.merges.as_ref().unwrap();
		let shown: Vec<(&str, &str, &str)> = m.iter().map(|m| (m.from.as_str(), m.into.as_str(), m.shown.as_str())).collect();
		assert_eq!(
			shown,
			[("Vieux", "Arthur", "Arthur"), ("Arturo", "Arthur", "Arthur"), ("Encore", "Vieux", "Arthur")],
			"each side by its own name, and the name the group is shown under"
		);
		let kinds: Vec<(bool, bool)> = m.iter().map(|m| (m.from_linked, m.into_linked)).collect();
		assert_eq!(kinds, [(false, true), (true, true), (false, false)]);
		assert_eq!(m[1].id, dir.id_of(&PersonKey::Uid(U2.into())));
		assert!(compute(&entries, &dir, now, 30).merges.is_none(), "only on request");
		// Undone: back as before.
		let mut undo = dir.clone();
		undo.merges.clear();
		undo.merge_list.clear();
		assert_eq!(count(&undo), 4);
		// An administrator's merge wins over the automatic link of an old nickname.
		let mut dir = Directory::default();
		dir.merge(PersonKey::Name("Arthur".into()), PersonKey::Uid(U2.into()));
		let v = compute(&entries, &dir, now, 30);
		let arturo = v.users.iter().find(|u| u.aka.contains(&"Arturo".to_string())).unwrap();
		assert_eq!(arturo.requested, 2, "Arturo and the old Arthur line");
		let arthur = v.users.iter().find(|u| u.id == dir.id_of(&PersonKey::Uid(U1.into()))).unwrap();
		assert_eq!(arthur.requested, 1);
		// A cycle written by hand does not hang.
		let mut dir = Directory::default();
		dir.merge(PersonKey::Uid(U1.into()), PersonKey::Uid(U2.into()));
		dir.merge(PersonKey::Uid(U2.into()), PersonKey::Uid(U1.into()));
		assert!(count(&dir) >= 3);
	}

	/// Robert (identity A) was merged by hand into the nickname-only "Bob" (his old lines), then
	/// takes the nickname "Bob" again: still one member, and the merge still reads as made.
	#[test]
	fn merge_into_a_nickname_survives_its_reuse() {
		let now = 100_000_000;
		let mut entries = vec![
			e(now - 900, "A", "Bob", 10, "fini"),
			e(now - 800, "B", "Bob", 10, "fini"),
			uid(e(now - 700, "C", "Robert", 10, "fini"), U1),
		];
		let mut dir = Directory::default();
		dir.merge(PersonKey::Uid(U1.into()), PersonKey::Name("Bob".into()));
		let people = |entries: &[Entry], dir: &Directory| {
			compute(entries, dir, now, 30).users.iter().map(|u| (u.name.clone(), u.requested)).collect::<Vec<_>>()
		};
		assert_eq!(people(&entries, &dir), [("Robert".to_string(), 3)]);
		entries.push(uid(e(now - 600, "D", "Bob", 10, "fini"), U1));
		assert_eq!(people(&entries, &dir), [("Bob".to_string(), 4)], "one member, not two Bobs");
		let v = compute_with(&entries, &dir, now, 30, true);
		let m = &v.merges.unwrap()[0];
		assert_eq!((m.from.as_str(), m.into.as_str(), m.shown.as_str()), ("Bob", "Bob", "Bob"));
		assert_eq!((m.from_linked, m.into_linked), (true, false), "the two sides still told apart");
		// Someone else then takes the nickname: they stay apart, and nobody takes over the merge.
		entries.push(uid(e(now - 500, "E", "Bob", 10, "fini"), U2));
		let v = compute(&entries, &dir, now, 30);
		assert_eq!(v.users.len(), 2);
		let other = v.users.iter().find(|u| u.id == dir.id_of(&PersonKey::Uid(U2.into()))).unwrap();
		assert_eq!(other.requested, 1);
		// Even if the server only ever saw that other identity with it.
		let mut seen = dir.clone();
		seen.see("Bob", U2, now);
		let v = compute(&entries, &seen, now, 30);
		let other = v.users.iter().find(|u| u.id == dir.id_of(&PersonKey::Uid(U2.into()))).unwrap();
		assert_eq!(other.requested, 1);
		assert_eq!(v.users.iter().map(|u| u.requested).sum::<u64>(), 5);
	}

	/// The merged member holds the latest nickname: the list names both sides by their own name.
	#[test]
	fn merge_view_names_both_sides() {
		let now = 100_000_000;
		let entries =
			vec![uid(e(now - 900, "A", "Sire Testeur", 10, "fini"), U1), uid(e(now - 100, "B", "Merlin", 10, "fini"), U2)];
		let mut dir = Directory::default();
		dir.merge(PersonKey::Uid(U2.into()), PersonKey::Uid(U1.into()));
		let v = compute_with(&entries, &dir, now, 30, true);
		assert_eq!(v.users.len(), 1);
		assert_eq!(v.users[0].name, "Merlin");
		let m = &v.merges.unwrap()[0];
		assert_eq!((m.from.as_str(), m.into.as_str(), m.shown.as_str()), ("Merlin", "Sire Testeur", "Merlin"));
		assert_eq!(shown_name(&entries, &dir, &PersonKey::Uid(U1.into())), "Merlin");
		assert_eq!(shown_name(&entries, &Directory::default(), &PersonKey::Uid(U1.into())), "Sire Testeur");
	}

	#[test]
	fn finding_people_by_id() {
		let now = 100_000_000;
		let entries = vec![uid(e(now - 900, "A", "Arthur", 10, "fini"), U1), e(now - 800, "B", "Vieux", 20, "fini")];
		let dir = Directory::with_key("cle");
		let v = compute(&entries, &dir, now, 30);
		let id = |name: &str| v.users.iter().find(|u| u.name == name).unwrap().id.as_str();
		let found = find_people(&entries, &dir, &[id("Arthur"), id("Vieux"), "0123456789abcdef"]);
		assert_eq!(found[0], Some((PersonKey::Uid(U1.into()), "Arthur".into())));
		assert_eq!(found[1], Some((PersonKey::Name("Vieux".into()), "Vieux".into())));
		assert_eq!(found[2], None);
		// Nothing in the view gives an identity away.
		let json = serde_json::to_string(&compute_with(&entries, &dir, now, 30, true)).unwrap();
		assert!(!json.contains(U1), "{}", json);
		assert!(json.contains(r#""linked":true"#) && json.contains(r#""aka":[]"#), "{}", json);
	}

	#[test]
	fn dashboard_and_its_namesake() {
		let now = 100_000_000;
		let entries = vec![
			heard(e(now - 900, "A", DASHBOARD_REQUESTER, 10, "fini"), &[(DASHBOARD_REQUESTER, 10)]),
			heard_by(uid(e(now - 800, "B", DASHBOARD_REQUESTER, 20, "fini"), U1), &[(DASHBOARD_REQUESTER, U1, 20)]),
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		assert_eq!(v.users.len(), 1, "a real member who took that nickname counts, the dashboard does not");
		assert_eq!((v.users[0].requested, v.users[0].listened_secs), (1, 20));
		assert_eq!((v.period.requested_plays, v.period.heard_secs), (1, 20));
	}

	#[test]
	fn identities_in_the_file() {
		let mut x = e(5, "A", "Arthur", 10, "passe");
		x = heard_by(uid(x, U1), &[("Merlin", U2, 10)]);
		x.heard.insert("Perceval".into(), 4);
		x.skipped_by = Some("Merlin".into());
		x.skipped_uid = Some(U2.into());
		let line = serde_json::to_string(&x).unwrap();
		assert!(line.contains(r#""by":"Arthur","#), "the name stays where older versions read it");
		assert!(
			line.ends_with(&format!(r#""by_uid":"{}","heard_uid":{{"Merlin":"{}"}},"skipped_uid":"{}"}}"#, U1, U2, U2)),
			"{}",
			line
		);
		assert_eq!(serde_json::from_str::<Entry>(&line).unwrap(), x);
	}

	#[test]
	fn per_user() {
		let now = 100_000_000;
		let entries = vec![
			// Outside the period: ignored.
			heard(e(now - 40 * 86_400, "Ancien", "Arthur", 100, "fini"), &[("Arthur", 100), ("Merlin", 100)]),
			heard(e(now - 500, "Titre A", "Arthur", 200, "fini"), &[("Arthur", 200), ("Merlin", 200), ("Lancelot", 150)]),
			heard(e(now - 400, "titre a", "Arthur", 180, "fini"), &[("Arthur", 180), ("Merlin", 180)]),
			skipped(heard(e(now - 300, "Titre B", "Lancelot", 40, "passe"), &[("Arthur", 40), ("Merlin", 40)]), "Arthur"),
			// Failure: counts for nobody.
			heard(e(now - 250, "Titre C", "Lancelot", 0, "echec"), &[("Merlin", 3)]),
			{
				let mut x = skipped(
					heard(e(now - 200, "Titre D", DASHBOARD_REQUESTER, 30, "passe"), &[("Merlin", 30)]),
					DASHBOARD_REQUESTER,
				);
				x.src = "spotify".into();
				x
			},
			heard(e(now - 100, "Titre B", "Lancelot", 120, "fini"), &[("Lancelot", 120), (DASHBOARD_REQUESTER, 5)]),
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		assert!(!v.users_truncated);
		let names: Vec<&str> = v.users.iter().map(|u| u.name.as_str()).collect();
		assert_eq!(names, ["Merlin", "Arthur", "Lancelot"], "sorted by listening time, without the dashboard");

		let merlin = &v.users[0];
		assert_eq!(merlin.listened_secs, 450);
		assert_eq!(merlin.tracks_heard, 4);
		assert_eq!(merlin.requested, 0);
		assert_eq!(merlin.favorite, None);
		assert_eq!(merlin.top_source, None);
		assert_eq!((merlin.first_seen, merlin.last_seen), (now - 500, now - 200));

		let arthur = &v.users[1];
		assert_eq!(arthur.listened_secs, 420);
		assert_eq!(arthur.requested, 2);
		assert_eq!(arthur.requested_secs, 380);
		assert_eq!(arthur.distinct_requested, 1, "case ignored");
		assert_eq!(arthur.skips, 1);
		assert_eq!(arthur.favorite, Some(Favorite { title: "Titre A".into(), link: None, plays: 2 }));
		assert_eq!(arthur.top_source.as_deref(), Some("youtube"));
		assert_eq!((arthur.first_seen, arthur.last_seen), (now - 500, now - 300));

		let lancelot = &v.users[2];
		assert_eq!(lancelot.listened_secs, 270);
		assert_eq!(lancelot.requested, 2, "the failure is not counted");
		assert_eq!(lancelot.requested_secs, 160);
		assert_eq!(lancelot.skips, 0);
		assert_eq!(lancelot.favorite.as_ref().map(|f| f.plays), Some(2));

		assert_eq!(v.period.heard_secs, 450 + 420 + 270, "the dashboard is not a listener");
		assert_eq!(v.period.distinct_listeners, 3);
		assert_eq!(v.all_time.heard_secs, 450 + 420 + 270 + 200);
		assert_eq!(v.recent[1].skipped_by.as_deref(), Some(DASHBOARD_REQUESTER));

		let text = chat_summary(&v, "!", crate::i18n::Lang::Fr);
		assert!(text.contains("Plus grand auditeur :[/b] Merlin (7 min d'écoute, 4 titre(s)"), "{}", text);
		assert!(text.contains("Plus gros DJ :[/b] Arthur (2 titre(s)"), "{}", text);
		let en = chat_summary(&v, "!", crate::i18n::Lang::En);
		assert!(en.contains("Top listener:[/b] Merlin (7 min listened, 4 tracks heard)"), "{}", en);
		assert!(en.contains("Top DJ:[/b] Arthur (2 tracks requested"), "{}", en);
	}

	#[test]
	fn users_match_totals() {
		let now = 100_000_000;
		let entries = vec![
			heard(e(now - 900, "A", "Arthur", 200, "fini"), &[("Arthur", 200), ("Merlin", 120)]),
			skipped(heard(e(now - 600, "B", "Merlin", 40, "passe"), &[("Arthur", 40), ("Merlin", 0)]), "Arthur"),
			heard(e(now - 500, "C", DASHBOARD_REQUESTER, 90, "arret"), &[("Merlin", 90)]),
			heard(e(now - 400, "D", "Perceval", 0, "echec"), &[("Perceval", 1)]),
			skipped(e(now - 300, "E", "Perceval", 10, "passe"), DASHBOARD_REQUESTER),
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		let sum = |f: fn(&UserStats) -> u64| v.users.iter().map(f).sum::<u64>();
		assert_eq!(sum(|u| u.listened_secs), v.period.heard_secs);
		assert_eq!(sum(|u| u.requested), v.period.requested_plays);
		assert_eq!(v.users.iter().filter(|u| u.requested > 0).count() as u64, v.period.distinct_requesters);
		assert_eq!(v.users.iter().filter(|u| u.listened_secs > 0).count() as u64, v.period.distinct_listeners);
		assert_eq!(v.period.distinct_listeners, 2, "a 0 s listen does not count");
		assert!(sum(|u| u.skips) <= v.period.skips, "skips from the dashboard belong to nobody");
		let perceval = v.users.iter().find(|u| u.name == "Perceval").unwrap();
		assert_eq!((perceval.requested, perceval.listened_secs, perceval.tracks_heard), (1, 0, 0), "the failure does not count");
		let p: Vec<(&str, u64)> = v.top_requesters.iter().map(|p| (p.name.as_str(), p.plays)).collect();
		let u: Vec<(&str, u64)> = v.users.iter().filter(|u| u.requested > 0).map(|u| (u.name.as_str(), u.requested)).collect();
		assert_eq!(p.len(), u.len());
		assert!(p.iter().all(|x| u.contains(x)));
	}

	#[test]
	fn old_and_new_lines_in_one_file() {
		let dir = std::env::temp_dir().join(format!("hist-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("history.jsonl");
		std::fs::write(&path, "{\"t\":5,\"title\":\"A\",\"src\":\"youtube\",\"by\":\"Arthur\",\"secs\":10,\"end\":\"fini\"}\n")
			.unwrap();
		let h = History::new(&path);
		h.append(&[skipped(heard(e(6, "B", "Arthur", 20, "passe"), &[("Merlin", 20)]), "Merlin")]);
		let all = h.load();
		assert_eq!(all.len(), 2);
		assert!(all[0].heard.is_empty() && all[0].skipped_by.is_none());
		assert_eq!(all[1].skipped_by.as_deref(), Some("Merlin"));
		let v = compute(&all, &Directory::default(), 10, 30);
		assert_eq!(v.users[0].name, "Merlin");
		assert_eq!((v.users[0].listened_secs, v.users[0].skips), (20, 1));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn users_capped() {
		let now = 100_000_000;
		let entries: Vec<Entry> = (0..250).map(|i| e(now - 10, "A", &format!("p{}", i), 10, "fini")).collect();
		let v = compute(&entries, &Directory::default(), now, 30);
		assert_eq!(v.users.len(), MAX_USERS);
		assert!(v.users_truncated);
	}

	#[test]
	fn old_history_lines() {
		// Line written before listening time and "who skipped" existed: read back without error.
		let old = r#"{"t":5,"title":"A","src":"youtube","by":"Arthur","secs":10,"dur":20,"end":"passe","listeners":1}"#;
		let x: Entry = serde_json::from_str(old).unwrap();
		assert!(x.heard.is_empty());
		assert_eq!(x.skipped_by, None);
		let v = compute(std::slice::from_ref(&x), &Directory::default(), 10, 30);
		assert_eq!(v.users.len(), 1);
		assert_eq!((v.users[0].requested, v.users[0].listened_secs, v.users[0].tracks_heard), (1, 0, 0));
		// Empty fields are omitted when writing: the old format is preserved.
		assert_eq!(serde_json::to_string(&x).unwrap(), old);
		let y = skipped(heard(x, &[("Arthur", 10)]), "Arthur");
		let line = serde_json::to_string(&y).unwrap();
		assert!(line.contains(r#""heard":{"Arthur":10},"skipped_by":"Arthur""#), "{}", line);
		assert_eq!(serde_json::from_str::<Entry>(&line).unwrap(), y);
	}

	#[test]
	fn aggregates() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 40 * 86_400, "Ancien", "Arthur", 100, "fini"),
			e(now - 100, "Titre A", "Arthur", 200, "fini"),
			e(now - 90, "titre a", "Lancelot", 50, "passe"),
			e(now - 85, "Titre C", DASHBOARD_REQUESTER, 30, "fini"),
			e(now - 80, "Titre B", "Lancelot", 0, "echec"),
			e(now - 70, "Titre B", "Lancelot", 120, "fini"),
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		assert_eq!(v.all_time.plays, 5);
		assert_eq!(v.all_time.requested_plays, 4);
		assert_eq!(v.period.plays, 4);
		assert_eq!(v.period.requested_plays, 3, "neither the dashboard nor the failures");
		assert_eq!(v.period.distinct_requesters, 2);
		assert_eq!(v.period.failures, 1);
		assert_eq!(v.period.skips, 1);
		assert_eq!(v.period.listened_secs, 400);
		assert_eq!(v.top_tracks[0].plays, 2, "titles grouped case-insensitively");
		assert_eq!(v.top_requesters[0].name, "Lancelot");
		assert!(v.top_requesters.iter().all(|p| p.name != DASHBOARD_REQUESTER));
		assert_eq!(v.events.len(), 4);
		assert_eq!(v.recent[0].title, "Titre B");
		assert!(chat_summary(&v, "!", crate::i18n::Lang::Fr).contains("Les plus joués"));
		assert!(chat_summary(&v, "!", crate::i18n::Lang::En).contains("Most played"));
	}

	#[test]
	fn english_summary() {
		use crate::i18n::{tests::assert_english, Lang};
		let empty = compute(&[], &Directory::default(), 100_000_000, 30);
		assert_eq!(chat_summary(&empty, "!", Lang::En), "No statistics yet: play a track with !play.");
		assert_eq!(chat_summary(&empty, "!", Lang::Fr), "Aucune statistique pour l'instant : lance un titre avec !play.");
		let now = 100_000_000;
		let entries = vec![
			heard(e(now - 7300, "A", "Arthur", 3725, "fini"), &[("Arthur", 3725)]),
			e(now - 100, "B", "Lancelot", 60, "passe"),
		];
		let v = compute(&entries, &Directory::default(), now, 30);
		let en = chat_summary(&v, "!", Lang::En);
		assert_english(&en);
		assert!(en.starts_with("[b]Statistics[/b] — all time: 2 tracks played, 1 h 3 min listened."), "{}", en);
		assert!(en.contains("[b]Last 30 days:[/b] 2 tracks, 1 h 3 min, 1 skipped."), "{}", en);
		let fr = chat_summary(&v, "!", Lang::Fr);
		assert!(fr.starts_with("[b]Statistiques[/b] — depuis le début : 2 titre(s) joué(s), 1 h 03 d'écoute."), "{}", fr);
		assert_eq!(fmt_hours(59, Lang::En), "0 min");
		assert_eq!(fmt_hours(3600, Lang::Fr), "1 h 00");
	}

	#[test]
	fn file_round_trip() {
		let dir = std::env::temp_dir().join(format!("hist-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let h = History::new(&dir.join("history.jsonl"));
		h.append(&[e(1, "A", "x", 10, "fini"), e(2, "B", "y", 20, "passe")]);
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			let mode = std::fs::metadata(dir.join("history.jsonl")).unwrap().permissions().mode();
			assert_eq!(mode & 0o777, 0o600, "identities inside: owner only");
		}
		h.append(&[e(3, "C", "z", 30, "fini")]);
		std::fs::OpenOptions::new()
			.append(true)
			.open(dir.join("history.jsonl"))
			.unwrap()
			.write_all(b"ligne cassee \xff\xfe")
			.unwrap();
		h.append(&[e(4, "D", "w", 40, "fini")]);
		let all = h.load();
		assert_eq!(all.len(), 4, "the damaged line is skipped, the next one is read");
		assert_eq!(all[3].title, "D");
		h.reset().unwrap();
		assert!(h.load().is_empty());
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn append_after_missing_newline() {
		let dir = std::env::temp_dir().join(format!("hist-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("history.jsonl");
		// Complete line whose final newline was not written.
		let first = serde_json::to_string(&e(1, "A", "x", 10, "fini")).unwrap();
		std::fs::write(&path, &first).unwrap();
		let h = History::new(&path);
		h.append(&[e(2, "B", "y", 20, "fini")]);
		h.append(&[e(3, "C", "z", 30, "fini")]);
		let second = serde_json::to_string(&e(2, "B", "y", 20, "fini")).unwrap();
		let third = serde_json::to_string(&e(3, "C", "z", 30, "fini")).unwrap();
		assert_eq!(
			std::fs::read_to_string(&path).unwrap(),
			format!("{}\n{}\n{}\n", first, second, third),
			"a line break added before the first write, no empty line afterwards"
		);
		let titles: Vec<String> = h.load().into_iter().map(|e| e.title).collect();
		assert_eq!(titles, ["A", "B", "C"]);
		let _ = std::fs::remove_dir_all(&dir);
	}
}
