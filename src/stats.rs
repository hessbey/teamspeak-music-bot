//! Listening statistics: each track played is appended to `history.jsonl` (one JSON line per
//! play); the statistics are computed on demand.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
pub use crate::people::{Directory, PersonKey};
mod video;
pub use video::{VideoStats, Viewer};

/// Name recorded for what is started from the dashboard (excluded from the people rankings).
pub const DASHBOARD_REQUESTER: &str = "Tableau de bord";

/// Maximum number of history lines read back (the most recent ones).
const MAX_LINES: usize = 300_000;
/// Maximum number of people returned in the per-user statistics.
const MAX_USERS: usize = 200;
/// Maximum number of other nicknames shown for a person.
const MAX_AKA: usize = 4;
/// Maximum number of members listed in the merge tools.
const MAX_MEMBERS: usize = 5000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
	#[serde(default, skip_serializing_if = "zero")]
	pub skipped_ms: u64,
	#[serde(default, skip_serializing_if = "zero")]
	pub skipped_segments: u64,
	/// Present only for video. Distinct viewers can share a nickname.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub video: Option<Vec<Viewer>>,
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

fn zero(value: &u64) -> bool {
	*value == 0
}

impl Entry {
	/// Listeners: name, identity if known, seconds heard.
	fn listeners(&self) -> impl Iterator<Item = (&str, Option<&str>, u64)> {
		self.heard
			.iter()
			.map(|(n, s)| (n.as_str(), self.heard_uid.get(n).map(String::as_str), *s))
			.chain(self.video.iter().flatten().map(|v| (v.name.as_str(), Some(v.uid.as_str()), v.secs)))
	}

	fn skipper(&self) -> Option<(&str, Option<&str>)> {
		self.skipped_by.as_deref().map(|n| (n, self.skipped_uid.as_deref()))
	}

	/// Every (name, identity) the line records: who requested, heard and skipped it.
	fn recorded(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
		std::iter::once((self.by.as_str(), self.by_uid.as_deref()))
			.chain(self.listeners().map(|(n, u, _)| (n, u)))
			.chain(self.skipper())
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
	pub video: VideoStats,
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
	/// Number of merges suggested for the older plays of nicknames (sent to those who can merge
	/// members only).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub suggestions: Option<usize>,
}

/// A merge, as the dashboard shows it.
#[derive(Debug, Serialize)]
pub struct MergeView {
	/// Identifier of the merged person (to undo it).
	pub id: String,
	/// Name of the merged person.
	pub from: String,
	/// `from` is a TeamSpeak identity (`false`: a nickname's older plays, which may have been
	/// merged with an identity since).
	pub from_linked: bool,
	/// Name of the member the administrator chose.
	pub into: String,
	/// `into` is a TeamSpeak identity (`false`: a nickname's older plays).
	pub into_linked: bool,
	/// Name the merged member is shown under (the latest nickname of the group).
	pub shown: String,
	pub t: u64,
}

/// A member in brief, for the merge tools of the Settings page.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MemberBrief {
	/// Opaque identifier (`UserStats::id`).
	pub id: String,
	/// Latest nickname.
	pub name: String,
	/// Other nicknames, the most recent first (at most `MAX_AKA`).
	pub aka: Vec<String>,
	/// Tied to a TeamSpeak identity (`false`: a nickname only).
	pub linked: bool,
	/// Tracks requested and played, since the history began.
	pub requested: u64,
	/// Tracks heard.
	pub tracks_heard: u64,
	/// First play they appear in (0: none, seen on the server only).
	pub first_seen: u64,
	/// Last play they appear in, or last time the bot saw them on the server (0: never).
	pub last_seen: u64,
}

/// A merge the bot suggests: the older plays of a nickname, and the only member ever seen with it.
#[derive(Debug, Serialize)]
pub struct SuggestionView {
	/// The older plays (a nickname only).
	pub from: MemberBrief,
	/// The member they would join (tied to a TeamSpeak identity).
	pub into: MemberBrief,
	/// First play in which that member appears under one of the older nicknames (0: seen with it
	/// on the server only). Long after the older plays end, it may be someone else who took it.
	pub since: u64,
}

/// The merge tools of the Settings page: every member, the suggested merges and the merges made.
#[derive(Debug, Serialize)]
pub struct MembersView {
	/// Every member since the history began, the biggest listeners first (at most `MAX_MEMBERS`).
	pub members: Vec<MemberBrief>,
	pub members_truncated: bool,
	pub suggestions: Vec<SuggestionView>,
	pub merges: Vec<MergeView>,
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

/// The identities each nickname was recorded or seen with.
#[derive(Default)]
struct Users<'a> {
	of: HashMap<&'a str, HashSet<&'a str>>,
	/// Seen with too many identities on the server to remember them: never suggested.
	shared: HashSet<&'a str>,
}

impl<'a> Users<'a> {
	/// `name` was recorded or seen with `uid`.
	fn add(&mut self, name: &'a str, uid: &'a str) {
		if !name.is_empty() && name != DASHBOARD_REQUESTER {
			self.of.entry(name).or_default().insert(uid);
		}
	}
}

/// What a line of the history records about a person, before any grouping: a TeamSpeak identity,
/// or a nickname alone. Ordered like `PersonKey`: an identity before a nickname.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Node<'a> {
	Uid(&'a str),
	Name(&'a str),
}

impl<'a> Node<'a> {
	fn of(k: &'a PersonKey) -> Self {
		match k {
			PersonKey::Uid(u) => Node::Uid(u),
			PersonKey::Name(n) => Node::Name(n),
		}
	}

	/// A recorded name (`None`: the dashboard, counted for nobody).
	fn recorded(name: &'a str, uid: Option<&'a str>) -> Option<Self> {
		match uid {
			Some(u) => Some(Node::Uid(u)),
			None if name == DASHBOARD_REQUESTER => None,
			None => Some(Node::Name(name)),
		}
	}

	fn key(self) -> PersonKey {
		match self {
			Node::Uid(u) => PersonKey::Uid(u.to_string()),
			Node::Name(n) => PersonKey::Name(n.to_string()),
		}
	}
}

/// Disjoint sets of nodes (union-find).
#[derive(Default)]
struct Sets<'a> {
	nodes: Vec<Node<'a>>,
	ids: HashMap<Node<'a>, usize>,
	parent: Vec<usize>,
}

impl<'a> Sets<'a> {
	fn id(&mut self, n: Node<'a>) -> usize {
		if let Some(i) = self.ids.get(&n) {
			return *i;
		}
		let i = self.nodes.len();
		self.nodes.push(n);
		self.parent.push(i);
		self.ids.insert(n, i);
		i
	}

	fn find(&mut self, mut i: usize) -> usize {
		while self.parent[i] != i {
			self.parent[i] = self.parent[self.parent[i]];
			i = self.parent[i];
		}
		i
	}

	fn union(&mut self, a: usize, b: usize) {
		let (a, b) = (self.find(a), self.find(b));
		if a != b {
			self.parent[a.max(b)] = a.min(b);
		}
	}
}

/// Who each name of the history is. A line records a nickname and, in newer lines, the TeamSpeak
/// identity behind it: the statistics count per identity, under its latest nickname.
///
/// The people are groups of identities and nicknames, and only administrators make them: a merge
/// puts its two sides in one group, whichever way it was made. Nothing else joins two groups. The
/// older plays of a nickname (recorded before identities were) stay a member of their own until an
/// administrator merges them, even when someone uses that nickname today; a nickname merged with an
/// identity belongs to that identity's group for good, and someone else taking it later is counted
/// apart.
///
/// For the older plays, the resolver also works out the merges it suggests: a group without any
/// identity whose nicknames point to a single one, the only identity ever seen with each of them
/// in the history or on the server (identities merged together count as one). A nickname used by
/// several identities suggests nothing.
///
/// Everything is worked out again from the history and the merges at each request: the order in
/// which merges were made and identities appeared does not matter.
struct Resolver<'a> {
	dir: &'a Directory,
	ids: HashMap<Node<'a>, usize>,
	nodes: Vec<Node<'a>>,
	/// Per node: the node its group goes by (an end of the administrators' merges, an identity
	/// first).
	rep: Vec<usize>,
	/// Per group (by its `rep`): its identities, when it has some.
	uids: HashMap<usize, Vec<&'a str>>,
	/// Suggested merges, by `rep`: a group without any identity, and the group of the only identity
	/// its nicknames point to.
	suggested: Vec<(usize, usize)>,
	/// Recorded (name, identity) → person (`None`: the dashboard, counted for nobody).
	cache: HashMap<(&'a str, Option<&'a str>), Option<usize>>,
	/// Per person: the key of its group.
	keys: Vec<PersonKey>,
	/// Per person: the `rep` of its group.
	reps: Vec<usize>,
	index: HashMap<usize, usize>,
	/// Per person: each recorded name with the date it was last used.
	names: Vec<HashMap<&'a str, u64>>,
	/// Latest name recorded with each identity.
	uid_names: HashMap<&'a str, (u64, &'a str)>,
	/// Name each key had when it was last merged (either side), when one was kept.
	stored: HashMap<&'a PersonKey, &'a str>,
}

impl<'a> Resolver<'a> {
	fn new(entries: &'a [Entry], dir: &'a Directory) -> Self {
		let mut users = Users::default();
		let mut sets = Sets::default();
		for e in entries {
			for (name, uid) in e.recorded() {
				match uid {
					Some(u) => users.add(name, u),
					None if name != DASHBOARD_REQUESTER => {
						sets.id(Node::Name(name));
					}
					None => {}
				}
			}
		}
		for (name, seen) in &dir.names {
			if seen.many {
				users.shared.insert(name);
			}
			for u in seen.identities() {
				users.add(name, u);
			}
		}
		for m in &dir.merge_list {
			let (a, b) = (sets.id(Node::of(&m.from)), sets.id(Node::of(&m.into)));
			sets.union(a, b);
		}
		// The groups without any identity (older plays, nicknames merged together), and the
		// identity their nicknames point to: the only one ever seen with each of them (identities
		// an administrator merged count as one). Several identities, or one nickname shared, and
		// nothing is suggested. A nickname that an administrator merged with an identity is in that
		// identity's group already: nothing is suggested for it.
		let mut bare: BTreeMap<usize, Vec<&'a str>> = BTreeMap::new();
		let mut with_uid: HashSet<usize> = HashSet::new();
		for i in 0..sets.nodes.len() {
			let g = sets.find(i);
			match sets.nodes[i] {
				Node::Name(n) => bare.entry(g).or_default().push(n),
				Node::Uid(_) => {
					with_uid.insert(g);
				}
			}
		}
		let mut pairs = Vec::new();
		for (&g, names) in &bare {
			if with_uid.contains(&g) {
				continue;
			}
			let (mut target, mut shared) = (None, false);
			for name in names {
				shared |= users.shared.contains(name);
				for uid in users.of.get(name).into_iter().flatten() {
					let id = sets.id(Node::Uid(uid));
					let t = sets.find(id);
					shared |= target.is_some_and(|x| x != t);
					target = Some(t);
				}
			}
			if let (Some(t), false) = (target, shared) {
				pairs.push((g, t));
			}
		}
		// What a group goes by: a node no merge starts from (a new merge may start from it), an
		// identity first, then the smallest. Each group made by merges has such a node, unless a
		// cycle was written into the file by hand.
		let from: HashSet<Node> = dir.merge_list.iter().map(|m| Node::of(&m.from)).collect();
		let mut best: HashMap<usize, usize> = HashMap::new();
		for i in 0..sets.nodes.len() {
			let g = sets.find(i);
			let rank = |j: usize| (from.contains(&sets.nodes[j]), sets.nodes[j]);
			match best.get(&g) {
				Some(b) if rank(*b) <= rank(i) => {}
				_ => {
					best.insert(g, i);
				}
			}
		}
		let mut rep = Vec::with_capacity(sets.nodes.len());
		let mut uids: HashMap<usize, Vec<&'a str>> = HashMap::new();
		for i in 0..sets.nodes.len() {
			let r = best[&sets.find(i)];
			rep.push(r);
			if let Node::Uid(u) = sets.nodes[i] {
				uids.entry(r).or_default().push(u);
			}
		}
		let suggested = pairs.into_iter().map(|(g, t)| (best[&g], best[&t])).collect();
		let mut stored = HashMap::new();
		for m in &dir.merge_list {
			for (k, name) in [(&m.from, &m.from_name), (&m.into, &m.into_name)] {
				if !name.is_empty() {
					stored.insert(k, name.as_str());
				}
			}
		}
		let mut r = Self {
			dir,
			ids: sets.ids,
			nodes: sets.nodes,
			rep,
			uids,
			suggested,
			cache: HashMap::new(),
			keys: Vec::new(),
			reps: Vec::new(),
			index: HashMap::new(),
			names: Vec::new(),
			uid_names: HashMap::new(),
			stored,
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

	/// The `rep` of a node's group (a node of its own when no merge names it).
	fn rep_of(&mut self, n: Node<'a>) -> usize {
		if let Some(i) = self.ids.get(&n) {
			return self.rep[*i];
		}
		let i = self.nodes.len();
		self.nodes.push(n);
		self.ids.insert(n, i);
		self.rep.push(i);
		if let Node::Uid(u) = n {
			self.uids.insert(i, vec![u]);
		}
		i
	}

	fn note(&mut self, name: &'a str, uid: Option<&'a str>, t: u64) {
		let Some(i) = self.resolve(name, uid) else { return };
		let last = self.names[i].entry(name).or_insert(t);
		*last = (*last).max(t);
		if let Some(u) = uid {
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
		let i = Node::recorded(name, uid).map(|n| {
			let rep = self.rep_of(n);
			match self.index.get(&rep) {
				Some(i) => *i,
				None => {
					let i = self.keys.len();
					self.index.insert(rep, i);
					self.keys.push(self.nodes[rep].key());
					self.reps.push(rep);
					self.names.push(HashMap::new());
					i
				}
			}
		});
		self.cache.insert((name, uid), i);
		i
	}

	/// The person behind a recorded name (all lines were seen by `new`).
	fn of(&self, name: &str, uid: Option<&str>) -> Option<usize> {
		self.cache.get(&(name, uid)).copied().flatten()
	}

	/// The person is tied to a TeamSpeak identity.
	fn linked(&self, i: usize) -> bool {
		self.uids.contains_key(&self.reps[i])
	}

	/// Names of a person, the most recent first.
	fn names_of(&self, i: usize) -> Vec<&'a str> {
		let mut v: Vec<(&'a str, u64)> = self.names[i].iter().map(|(n, t)| (*n, *t)).collect();
		v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
		v.into_iter().map(|(n, _)| n).collect()
	}

	/// Latest nickname the server showed for the identities of a group.
	fn seen_name(&self, rep: usize) -> Option<&'a crate::people::UidSeen> {
		let dir: &'a Directory = self.dir;
		self.uids
			.get(&rep)
			.into_iter()
			.flatten()
			.filter_map(|u| dir.uids.get(*u))
			.max_by(|a, b| a.t.cmp(&b.t).then(b.name.cmp(&a.name)))
	}

	/// Latest nickname of a person: the history's, or the one seen on the server since.
	fn name(&self, i: usize) -> String {
		let latest = self.names[i].iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)));
		match (latest, self.seen_name(self.reps[i])) {
			(Some((n, t)), seen) if seen.is_none_or(|s| s.t <= *t) => n.to_string(),
			(_, Some(seen)) => seen.name.clone(),
			(_, None) => self.key_name(&self.keys[i]),
		}
	}

	/// Name of a key that may not be a person of its own (a merged one): the history's, the
	/// server's, or else the one it had when it was merged (the history may have been reset since).
	/// Empty when nothing names it.
	fn key_name(&self, k: &PersonKey) -> String {
		let found = match k {
			PersonKey::Name(n) => n.clone(),
			PersonKey::Uid(u) => match (self.uid_names.get(u.as_str()), self.dir.uids.get(u)) {
				(Some((t, _)), Some(seen)) if seen.t > *t => seen.name.clone(),
				(Some((_, n)), _) => n.to_string(),
				(None, Some(seen)) => seen.name.clone(),
				(None, None) => String::new(),
			},
		};
		if !found.is_empty() {
			return found;
		}
		self.stored.get(k).map(|n| n.to_string()).unwrap_or_default()
	}

	/// Name under which the statistics show the person a key counts as. Empty when nothing names it.
	fn shown_name(&mut self, k: &'a PersonKey) -> String {
		let rep = self.rep_of(Node::of(k));
		match self.index.get(&rep) {
			Some(i) => self.name(*i),
			None => match self.seen_name(rep) {
				Some(seen) => seen.name.clone(),
				None => self.key_name(&self.nodes[rep].key()),
			},
		}
	}

	/// The merges, each side by its own name (`unnamed` when nothing names it any more).
	fn merge_views(&mut self, unnamed: &str) -> Vec<MergeView> {
		let dir: &'a Directory = self.dir;
		let or_unnamed = |s: String| if s.is_empty() { unnamed.to_string() } else { s };
		dir.merge_list
			.iter()
			.map(|m| MergeView {
				id: dir.id_of(&m.from),
				from: or_unnamed(self.key_name(&m.from)),
				from_linked: matches!(m.from, PersonKey::Uid(_)),
				into: or_unnamed(self.key_name(&m.into)),
				into_linked: matches!(m.into, PersonKey::Uid(_)),
				shown: or_unnamed(self.shown_name(&m.into)),
				t: m.t,
			})
			.collect()
	}

	/// The suggested merges whose older plays are a person of the statistics: (that person, the
	/// `rep` of the group they would join, and that group), by the older nickname.
	fn suggestions(&self) -> Vec<(usize, usize, Found)> {
		let mut out: Vec<(usize, usize, Found)> = self
			.suggested
			.iter()
			.filter_map(|&(from, into)| {
				let i = *self.index.get(&from)?;
				let key = self.nodes[into].key();
				let name = match (self.index.get(&into), self.seen_name(into)) {
					(Some(j), _) => self.name(*j),
					(None, Some(seen)) => seen.name.clone(),
					(None, None) => self.key_name(&key),
				};
				Some((i, into, Found { key, name, linked: true }))
			})
			.collect();
		out.sort_by_cached_key(|(i, _, _)| (self.name(*i).to_lowercase(), self.dir.id_of(&self.keys[*i])));
		out
	}
}

/// Stands for a member nothing names any more (merged, then the statistics were reset).
pub fn unnamed(l: Lang) -> &'static str {
	tr!(l, en: "Unknown member", fr: "Membre inconnu")
}

/// A person of the statistics, found by identifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
	/// Key of the person's group, for a merge.
	pub key: PersonKey,
	/// Name shown in the statistics.
	pub name: String,
	/// Tied to a TeamSpeak identity.
	pub linked: bool,
}

/// The people shown under the identifiers `ids` (`UserStats::id`) in the statistics of `entries`.
pub fn find_people(entries: &[Entry], dir: &Directory, ids: &[&str]) -> Vec<Option<Found>> {
	let r = Resolver::new(entries, dir);
	let known: HashMap<String, usize> = (0..r.keys.len()).map(|i| (dir.id_of(&r.keys[i]), i)).collect();
	ids.iter()
		.map(|id| known.get(*id).map(|i| Found { key: r.keys[*i].clone(), name: r.name(*i), linked: r.linked(*i) }))
		.collect()
}

/// A merge the bot suggests, with the keys to make it.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggested {
	/// The older plays of a nickname.
	pub from: Found,
	/// The member they would join.
	pub into: Found,
}

/// The merges the bot suggests for the older plays of nicknames in the statistics of `entries`.
pub fn find_suggestions(entries: &[Entry], dir: &Directory) -> Vec<Suggested> {
	let r = Resolver::new(entries, dir);
	r.suggestions()
		.into_iter()
		.map(|(i, _, into)| Suggested { from: Found { key: r.keys[i].clone(), name: r.name(i), linked: false }, into })
		.collect()
}

/// Every member since the history began, the suggested merges and the merges made, named in `l`.
pub fn members_view(entries: &[Entry], dir: &Directory, l: Lang) -> MembersView {
	let mut r = Resolver::new(entries, dir);
	let played: Vec<&Entry> = entries.iter().filter(|e| e.end != "echec").collect();
	let played: Vec<&&Entry> = played.iter().collect();
	let all = users(&played, &r);
	let brief = |u: &UserStats| MemberBrief {
		id: u.id.clone(),
		name: u.name.clone(),
		aka: u.aka.clone(),
		linked: u.linked,
		requested: u.requested,
		tracks_heard: u.tracks_heard,
		first_seen: u.first_seen,
		last_seen: u.last_seen,
	};
	let by_id: HashMap<&str, &UserStats> = all.iter().map(|u| (u.id.as_str(), u)).collect();
	let found = r.suggestions();
	let mut suggestions: Vec<SuggestionView> = found
		.iter()
		.map(|&(i, rep, ref into)| {
			let from_id = dir.id_of(&r.keys[i]);
			let from = by_id.get(from_id.as_str()).map(|u| brief(u)).unwrap_or_else(|| MemberBrief {
				id: from_id,
				name: r.name(i),
				aka: Vec::new(),
				linked: false,
				requested: 0,
				tracks_heard: 0,
				first_seen: 0,
				last_seen: 0,
			});
			// Seen on the server only, never in the history: named and dated by the server.
			let into_id = dir.id_of(&into.key);
			let into = by_id.get(into_id.as_str()).map(|u| brief(u)).unwrap_or_else(|| MemberBrief {
				id: into_id,
				name: if into.name.is_empty() { unnamed(l).to_string() } else { into.name.clone() },
				aka: Vec::new(),
				linked: true,
				requested: 0,
				tracks_heard: 0,
				first_seen: 0,
				last_seen: r.seen_name(rep).map_or(0, |s| s.t),
			});
			SuggestionView { from, into, since: 0 }
		})
		.collect();
	// When each target first appears under one of the older nicknames.
	let by_group: HashMap<usize, (usize, usize)> =
		found.iter().enumerate().map(|(n, (i, rep, _))| (r.reps[*i], (n, *rep))).collect();
	let mut wanted: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
	for (j, node) in r.nodes.iter().enumerate() {
		if let (Node::Name(name), Some(&x)) = (node, by_group.get(&r.rep[j])) {
			wanted.entry(name).or_default().push(x);
		}
	}
	for e in entries.iter().filter(|e| e.end != "echec") {
		for (name, uid) in e.recorded() {
			let (Some(list), Some(uid)) = (wanted.get(name), uid) else { continue };
			let Some(rep) = r.ids.get(&Node::Uid(uid)).map(|j| r.rep[*j]) else { continue };
			for &(n, into) in list {
				let since = &mut suggestions[n].since;
				if into == rep && (*since == 0 || e.t < *since) {
					*since = e.t;
				}
			}
		}
	}
	MembersView {
		members: all.iter().take(MAX_MEMBERS).map(brief).collect(),
		members_truncated: all.len() > MAX_MEMBERS,
		suggestions,
		merges: r.merge_views(unnamed(l)),
	}
}

/// The merges, named as the statistics of `entries` show their members, in `l`.
pub fn merge_views(entries: &[Entry], dir: &Directory, l: Lang) -> Vec<MergeView> {
	Resolver::new(entries, dir).merge_views(unnamed(l))
}

/// Name under which the statistics of `entries` show the person `k` counts as (after the merges).
/// Empty when nothing names it.
pub fn shown_name(entries: &[Entry], dir: &Directory, k: &PersonKey) -> String {
	Resolver::new(entries, dir).shown_name(k)
}

/// Who heard a play, per person, and for how long: identities an administrator merged (a computer
/// and a phone in the channel together) count once, for the longest of their times.
fn heard_by(e: &Entry, r: &Resolver) -> HashMap<usize, u64> {
	let mut out: HashMap<usize, u64> = HashMap::new();
	for (name, uid, secs) in e.listeners() {
		if let Some(p) = r.of(name, uid).filter(|_| secs > 0) {
			let s = out.entry(p).or_default();
			*s = (*s).max(secs);
		}
	}
	out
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
		for (p, secs) in heard_by(e, r) {
			t.heard_secs += secs;
			listeners.insert(p);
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

/// Per-person aggregates, from the biggest listener to the smallest: requests played, listening
/// time, tracks skipped. Failed plays and the dashboard do not count.
fn users(played: &[&&Entry], r: &Resolver) -> Vec<UserStats> {
	let mut acc: HashMap<usize, UserAcc> = HashMap::new();
	for e in played {
		// Include video-only members in merge tools without crediting them with songs.
		if e.video.is_some() {
			for (name, uid) in e.recorded() {
				if let Some(p) = r.of(name, uid) {
					acc.entry(p).or_default().seen(e.t);
				}
			}
			continue;
		}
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
		for (p, secs) in heard_by(e, r) {
			let u = acc.entry(p).or_default();
			u.listened_secs += secs;
			u.tracks_heard += 1;
			u.seen(e.t);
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
				linked: r.linked(p),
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
	out
}

/// Statistics over the last `days` days, per person as `dir` resolves them.
pub fn compute(entries: &[Entry], dir: &Directory, now: u64, days: u64) -> StatsView {
	compute_with(entries, dir, now, days, false)
}

/// `compute`, plus the number of suggested merges when `suggestions` (for those who may merge
/// members).
pub fn compute_with(entries: &[Entry], dir: &Directory, now: u64, days: u64, suggestions: bool) -> StatsView {
	let r = Resolver::new(entries, dir);
	let since = now.saturating_sub(days * 86_400);
	let all: Vec<&Entry> = entries.iter().filter(|e| e.video.is_none()).collect();
	let period: Vec<&Entry> = all.iter().copied().filter(|e| e.t >= since).collect();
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
	let mut recent: Vec<Recent> = all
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
	let mut users = users(&played, &r);
	let users_truncated = users.len() > MAX_USERS;
	users.truncate(MAX_USERS);

	StatsView {
		now,
		days,
		video: video::compute(entries, &r, since),
		first_play: all.iter().map(|e| e.t).min(),
		all_time: totals(&all, &r),
		period: totals(&period, &r),
		top_tracks,
		top_requesters,
		sources: sort(by_source.into_values().collect()),
		events: played.iter().rev().take(50_000).map(|e| (e.t, e.secs)).collect(),
		recent,
		users,
		users_truncated,
		suggestions: suggestions.then(|| r.suggestions().len()),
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
			skipped_ms: 0,
			skipped_segments: 0,
			video: None,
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

	/// Older plays only have a nickname: they stay a member of their own, whoever uses that nickname
	/// today. The bot suggests the safe ones (a single identity ever seen with the nickname), and
	/// accepting a suggestion is an ordinary merge.
	#[test]
	fn old_lines_stay_apart_and_are_suggested() {
		let now = 100_000_000;
		let entries = vec![
			// Before identities were recorded.
			heard(
				e(now - 900, "A", "Arthur", 100, "fini"),
				&[("Arthur", 100), ("Merlin", 100), ("Lancelot", 60), ("Perceval", 10)],
			),
			// Arthur since: a single identity.
			uid(e(now - 500, "B", "Arthur", 50, "fini"), U1),
			// "Merlin" was used by two identities.
			uid(e(now - 400, "C", "Merlin", 20, "fini"), U2),
			uid(e(now - 300, "D", "Merlin", 20, "fini"), "autre"),
		];
		let mut dir = Directory::with_key("cle");
		// Lancelot never played since, but the bot saw him on the server.
		dir.see("Lancelot", "u-lancelot", now - 50);
		// Perceval: seen with two identities on the server.
		dir.see("Perceval", "u-p1", now - 50);
		dir.see("Perceval", "u-p2", now - 40);
		let v = compute(&entries, &dir, now, 30);
		let find = |v: &StatsView, name: &str| {
			let mut f: Vec<(u64, u64, bool)> =
				v.users.iter().filter(|u| u.name == name).map(|u| (u.requested, u.listened_secs, u.linked)).collect();
			f.sort();
			f
		};
		assert_eq!(find(&v, "Arthur"), [(1, 0, true), (1, 100, false)], "the older plays apart from the identity");
		assert_eq!(find(&v, "Merlin"), [(0, 100, false), (1, 0, true), (1, 0, true)], "two identities and the old nickname");
		assert_eq!(find(&v, "Lancelot"), [(0, 60, false)], "not tied to anyone by itself");
		assert_eq!(find(&v, "Perceval"), [(0, 10, false)]);
		let ids: HashSet<&str> = v.users.iter().map(|u| u.id.as_str()).collect();
		assert_eq!(ids.len(), v.users.len(), "distinct identifiers");
		let sum = |f: fn(&UserStats) -> u64| v.users.iter().map(f).sum::<u64>();
		assert_eq!(sum(|u| u.listened_secs), v.period.heard_secs);
		assert_eq!(v.users.iter().filter(|u| u.requested > 0).count() as u64, v.period.distinct_requesters);
		assert_eq!(v.users.iter().filter(|u| u.listened_secs > 0).count() as u64, v.period.distinct_listeners);
		// Suggested: Arthur (one identity in the history) and Lancelot (one on the server); not
		// Merlin (two identities) nor Perceval (two on the server).
		assert_eq!(suggested(&entries, &dir), [s("Arthur", "Arthur"), s("Lancelot", "Lancelot")]);
		let found = find_suggestions(&entries, &dir);
		assert_eq!((&found[0].from.key, &found[0].into.key), (&nick("Arthur"), &ident(U1)));
		assert_eq!(found[1].into.key, ident("u-lancelot"));
		assert!(found.iter().all(|s| !s.from.linked && s.into.linked));
		assert_eq!(compute_with(&entries, &dir, now, 30, true).suggestions, Some(2));
		assert_eq!(v.suggestions, None, "only on request");
		// Accepted: ordinary merges, nothing left to suggest.
		let all = accept_all(&entries, &dir);
		assert_eq!(all.merge_list.len(), 2);
		let v = compute(&entries, &all, now, 30);
		assert_eq!(find(&v, "Arthur"), [(2, 100, true)]);
		assert_eq!(find(&v, "Lancelot"), [(0, 60, true)]);
		assert!(suggested(&entries, &all).is_empty());
		// One undone: back as before, suggested again.
		let mut undone = all.clone();
		undone.merge_list.remove(0);
		assert_eq!(suggested(&entries, &undone), [s("Arthur", "Arthur")]);
	}

	/// Someone takes the nickname of a member who has not come back since the update: they count
	/// apart, and nothing moves until an administrator decides.
	#[test]
	fn a_nickname_taken_later_gets_nothing_by_itself() {
		let now = 100_000_000;
		let mut entries = vec![e(now - 900, "A", "Gauvain", 10, "fini"), e(now - 800, "B", "Gauvain", 10, "fini")];
		let mut dir = Directory::with_key("cle");
		assert_eq!(members(&entries, &dir), [m("Gauvain", false, 2)]);
		dir.see("Gauvain", U2, now - 100);
		entries.push(uid(e(now - 50, "C", "Gauvain", 10, "fini"), U2));
		assert_eq!(members(&entries, &dir), [m("Gauvain", false, 2), m("Gauvain", true, 1)]);
		assert_eq!(suggested(&entries, &dir), [s("Gauvain", "Gauvain")], "only a suggestion");
		// The real owner comes back under another nickname: the administrator merges them.
		entries.push(uid(e(now - 10, "D", "Sire Gauvain", 10, "fini"), U1));
		let found = find_people(&entries, &dir, &[&dir.id_of(&nick("Gauvain")), &dir.id_of(&ident(U1))]);
		let (old, owner) = (found[0].clone().unwrap(), found[1].clone().unwrap());
		dir.merge(old.key, owner.key);
		assert_eq!(members(&entries, &dir), [m("Gauvain", true, 1), m("Sire Gauvain", true, 3)]);
		assert!(suggested(&entries, &dir).is_empty());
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
		assert_eq!(count(&base), 5, "Vieux, Arthur, the older Arthur plays, Arturo, Encore");
		let mut dir = Directory::default();
		// A nickname into an identity, an identity into another, and a chain.
		dir.merge(PersonKey::Name("Vieux".into()), PersonKey::Uid(U1.into()));
		dir.merge(PersonKey::Uid(U2.into()), PersonKey::Uid(U1.into()));
		dir.merge(PersonKey::Name("Encore".into()), PersonKey::Name("Vieux".into()));
		dir.merge(PersonKey::Name("Arthur".into()), PersonKey::Uid(U1.into()));
		let v = compute(&entries, &dir, now, 30);
		assert_eq!(v.users.len(), 1);
		let u = &v.users[0];
		assert_eq!((u.requested, u.requested_secs), (5, 150));
		assert_eq!(u.name, "Arthur", "the latest name of the history");
		assert_eq!(u.aka, ["Encore", "Arturo", "Vieux"]);
		assert_eq!(v.period.distinct_requesters, 1);
		let m = merge_views(&entries, &dir, Lang::En);
		let shown: Vec<(&str, &str, &str)> = m.iter().map(|m| (m.from.as_str(), m.into.as_str(), m.shown.as_str())).collect();
		assert_eq!(
			shown,
			[
				("Vieux", "Arthur", "Arthur"),
				("Arturo", "Arthur", "Arthur"),
				("Encore", "Vieux", "Arthur"),
				("Arthur", "Arthur", "Arthur")
			],
			"each side by its own name, and the name the group is shown under"
		);
		let kinds: Vec<(bool, bool)> = m.iter().map(|m| (m.from_linked, m.into_linked)).collect();
		assert_eq!(kinds, [(false, true), (true, true), (false, false), (false, true)]);
		assert_eq!(m[1].id, dir.id_of(&PersonKey::Uid(U2.into())));
		// Undone: back as before.
		let mut undo = dir.clone();
		undo.merge_list.clear();
		assert_eq!(count(&undo), 5);
		// The administrator decides where an older nickname goes, not the bot's suggestion.
		assert_eq!(suggested(&entries, &base), [s("Arthur", "Arthur")]);
		let mut dir = Directory::default();
		dir.merge(PersonKey::Name("Arthur".into()), PersonKey::Uid(U2.into()));
		let v = compute(&entries, &dir, now, 30);
		let arturo = v.users.iter().find(|u| u.aka.contains(&"Arturo".to_string())).unwrap();
		assert_eq!(arturo.requested, 2, "Arturo and the old Arthur line");
		let arthur = v.users.iter().find(|u| u.id == dir.id_of(&PersonKey::Uid(U1.into()))).unwrap();
		assert_eq!(arthur.requested, 1);
		assert!(suggested(&entries, &dir).is_empty());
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
		let m = &merge_views(&entries, &dir, Lang::En)[0];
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
		let v = compute(&entries, &dir, now, 30);
		assert_eq!(v.users.len(), 1);
		assert_eq!(v.users[0].name, "Merlin");
		let m = &merge_views(&entries, &dir, Lang::En)[0];
		assert_eq!((m.from.as_str(), m.into.as_str(), m.shown.as_str()), ("Merlin", "Sire Testeur", "Merlin"));
		assert_eq!(shown_name(&entries, &dir, &PersonKey::Uid(U1.into())), "Merlin");
		assert_eq!(shown_name(&entries, &Directory::default(), &PersonKey::Uid(U1.into())), "Sire Testeur");
	}

	const D: &str = "RGVsdGFJZGVudGl0eVRocmVlPT0=";
	const E: &str = "RWNob0lkZW50aXR5Rm91cj09PT0=";

	fn nick(n: &str) -> PersonKey {
		PersonKey::Name(n.into())
	}

	fn ident(u: &str) -> PersonKey {
		PersonKey::Uid(u.into())
	}

	fn merged(pairs: &[(PersonKey, PersonKey)]) -> Directory {
		let mut dir = Directory::with_key("cle");
		for (from, into) in pairs {
			dir.merge(from.clone(), into.clone());
		}
		dir
	}

	/// The members of the statistics: (name, linked, requested), sorted.
	fn members(entries: &[Entry], dir: &Directory) -> Vec<(String, bool, u64)> {
		let mut m: Vec<_> =
			compute(entries, dir, 100_000_000, 30).users.iter().map(|u| (u.name.clone(), u.linked, u.requested)).collect();
		m.sort();
		m
	}

	fn m(name: &str, linked: bool, requested: u64) -> (String, bool, u64) {
		(name.into(), linked, requested)
	}

	/// The suggested merges: (older nickname, name of the member they would join).
	fn suggested(entries: &[Entry], dir: &Directory) -> Vec<(String, String)> {
		find_suggestions(entries, dir).into_iter().map(|s| (s.from.name, s.into.name)).collect()
	}

	fn s(from: &str, into: &str) -> (String, String) {
		(from.into(), into.into())
	}

	/// `dir` with every suggested merge accepted, as the Settings page records them.
	fn accept_all(entries: &[Entry], dir: &Directory) -> Directory {
		let mut d = dir.clone();
		for s in find_suggestions(entries, dir) {
			d.merge(s.from.key, s.into.key);
		}
		d
	}

	/// The older plays of "Lancelot" and "Lance", merged by an administrator right after the
	/// update, then their owner comes back: suggested for them, whichever way the merge was made,
	/// and one member once accepted.
	#[test]
	fn merged_nicknames_are_suggested_for_their_owner() {
		let now = 100_000_000;
		let old = vec![
			e(now - 900, "A", "Lancelot", 10, "fini"),
			e(now - 800, "B", "Lancelot", 10, "fini"),
			e(now - 700, "C", "Lance", 10, "fini"),
		];
		let with = |extra: &[Entry]| [old.as_slice(), extra].concat();
		let d_as = |name: &str, t: u64| uid(e(now - t, "D", name, 10, "fini"), D);
		for dir in [merged(&[(nick("Lance"), nick("Lancelot"))]), merged(&[(nick("Lancelot"), nick("Lance"))])] {
			assert_eq!(members(&old, &dir), [m("Lance", false, 3)], "the latest of the two nicknames");
			assert!(suggested(&old, &dir).is_empty());
			let entries = with(&[d_as("Lancelot", 100)]);
			assert_eq!(members(&entries, &dir), [m("Lance", false, 3), m("Lancelot", true, 1)], "apart until accepted");
			assert_eq!(suggested(&entries, &dir), [s("Lance", "Lancelot")]);
			let done = accept_all(&entries, &dir);
			assert_eq!(members(&entries, &done), [m("Lancelot", true, 4)]);
			let v = compute(&entries, &done, now, 30);
			assert_eq!(v.users[0].id, dir.id_of(&ident(D)), "known by the identity");
			assert_eq!(v.users[0].aka, ["Lance"]);
			let found = find_people(&entries, &done, &[&v.users[0].id]).remove(0).unwrap();
			assert!(found.linked && !done.merge_list.iter().any(|m| m.from == found.key), "may be merged again");
			// Under the other nickname.
			let other = with(&[d_as("Lance", 100)]);
			assert_eq!(suggested(&other, &dir), [s("Lance", "Lance")]);
			assert_eq!(members(&other, &accept_all(&other, &dir)), [m("Lance", true, 4)]);
			// Only seen on the server so far: suggested under the nickname the server saw.
			let mut seen = dir.clone();
			seen.see("Lancelot", D, now);
			assert_eq!(members(&old, &seen), [m("Lance", false, 3)]);
			assert_eq!(suggested(&old, &seen), [s("Lance", "Lancelot")]);
			assert_eq!(members(&old, &accept_all(&old, &seen)), [m("Lancelot", true, 3)]);
			// One identity per nickname: nothing suggested.
			let two = with(&[d_as("Lancelot", 100), uid(e(now - 50, "E", "Lance", 10, "fini"), E)]);
			assert_eq!(members(&two, &dir), [m("Lance", false, 3), m("Lance", true, 1), m("Lancelot", true, 1)]);
			assert!(suggested(&two, &dir).is_empty());
			// A nickname shared by two identities: nothing either.
			let shared = with(&[d_as("Lancelot", 100), uid(e(now - 50, "E", "Lancelot", 10, "fini"), E)]);
			assert!(suggested(&shared, &dir).is_empty());
			let mut seen = dir.clone();
			seen.see("Lance", D, now - 200);
			seen.see("Lance", E, now);
			assert!(suggested(&entries, &seen).is_empty(), "shared on the server");
		}
		// Not merged: only the nickname the identity used is suggested.
		let entries = with(&[d_as("Lancelot", 100)]);
		assert_eq!(
			members(&entries, &Directory::default()),
			[m("Lance", false, 1), m("Lancelot", false, 2), m("Lancelot", true, 1)]
		);
		assert_eq!(suggested(&entries, &Directory::default()), [s("Lancelot", "Lancelot")]);
	}

	/// The administrator accepts the suggestion for the owner's older "Lancelot" plays, then merges
	/// their other older nickname: same result, from either side.
	#[test]
	fn merge_after_accepting_a_suggestion() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 900, "A", "Lancelot", 10, "fini"),
			e(now - 800, "B", "Lancelot", 10, "fini"),
			e(now - 700, "C", "Lance", 10, "fini"),
			uid(e(now - 100, "D", "Lancelot", 10, "fini"), D),
		];
		let base = Directory::with_key("cle");
		assert_eq!(members(&entries, &base), [m("Lance", false, 1), m("Lancelot", false, 2), m("Lancelot", true, 1)]);
		let linked = accept_all(&entries, &base);
		assert_eq!(members(&entries, &linked), [m("Lance", false, 1), m("Lancelot", true, 3)]);
		let v = compute(&entries, &linked, now, 30);
		let id = |name: &str| v.users.iter().find(|u| u.name == name).unwrap().id.clone();
		let found = find_people(&entries, &linked, &[&id("Lancelot"), &id("Lance")]);
		let (lancelot, lance) = (found[0].clone().unwrap(), found[1].clone().unwrap());
		assert_eq!((&lancelot.key, &lance.key), (&ident(D), &nick("Lance")));
		for (from, into) in [(lance.key.clone(), lancelot.key.clone()), (lancelot.key.clone(), lance.key.clone())] {
			let mut dir = linked.clone();
			dir.merge(from, into);
			assert_eq!(members(&entries, &dir), [m("Lancelot", true, 4)]);
			assert_eq!(merge_views(&entries, &dir, Lang::En)[1].shown, "Lancelot");
			// Then someone else takes "Lance": the merge holds, they count apart.
			let more = [entries.as_slice(), &[uid(e(now - 50, "E", "Lance", 10, "fini"), E)]].concat();
			assert_eq!(members(&more, &dir), [m("Lance", true, 1), m("Lancelot", true, 4)]);
			assert!(suggested(&more, &dir).is_empty());
		}
	}

	/// Robert (identity A) merged with his older nickname "Bob", from either side, never used it
	/// since; someone else then takes "Bob", in the history and on the server: they count apart and
	/// do not take over Robert's plays.
	#[test]
	fn merged_nickname_stays_with_its_identity() {
		let now = 100_000_000;
		let mut entries = vec![
			e(now - 900, "A", "Bob", 10, "fini"),
			e(now - 800, "B", "Bob", 10, "fini"),
			uid(e(now - 700, "C", "Robert", 10, "fini"), U1),
		];
		let mut seen = Directory::with_key("cle");
		seen.see("Robert", U1, now - 700);
		entries.push(heard_by(uid(e(now - 100, "D", "Bob", 10, "fini"), U2), &[("Bob", U2, 10)]));
		seen.see("Bob", U2, now - 100);
		// Without the merge, the older "Bob" plays stay apart: the bot only suggests them for the
		// only identity seen with that nickname, and the administrator decides.
		assert_eq!(members(&entries, &seen), [m("Bob", false, 2), m("Bob", true, 1), m("Robert", true, 1)]);
		assert_eq!(suggested(&entries, &seen), [s("Bob", "Bob")]);
		for (from, into) in [(ident(U1), nick("Bob")), (nick("Bob"), ident(U1))] {
			let mut dir = seen.clone();
			dir.merge(from, into);
			assert_eq!(members(&entries, &dir), [m("Bob", true, 1), m("Robert", true, 3)]);
			assert!(suggested(&entries, &dir).is_empty());
			let v = compute(&entries, &dir, now, 30);
			let other = v.users.iter().find(|u| u.id == dir.id_of(&ident(U2))).unwrap();
			assert_eq!((other.requested, other.listened_secs), (1, 10));
		}
	}

	/// Two identities of one person (a reinstall), merged: a nickname both used is suggested for
	/// them.
	#[test]
	fn merged_identities_are_suggested_their_nicknames() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 900, "A", "Arthur", 10, "fini"),
			uid(e(now - 500, "B", "Arthur", 10, "fini"), U1),
			uid(e(now - 100, "C", "Arthur", 10, "fini"), U2),
		];
		assert_eq!(members(&entries, &Directory::default()), [m("Arthur", false, 1), m("Arthur", true, 1), m("Arthur", true, 1)]);
		assert!(suggested(&entries, &Directory::default()).is_empty(), "two identities");
		for dir in [merged(&[(ident(U2), ident(U1))]), merged(&[(ident(U1), ident(U2))])] {
			assert_eq!(members(&entries, &dir), [m("Arthur", false, 1), m("Arthur", true, 2)]);
			assert_eq!(suggested(&entries, &dir), [s("Arthur", "Arthur")]);
			assert_eq!(members(&entries, &accept_all(&entries, &dir)), [m("Arthur", true, 3)]);
		}
		// A third identity with it: shared, nothing suggested.
		let more = [entries.as_slice(), &[uid(e(now - 50, "D", "Arthur", 10, "fini"), D)]].concat();
		assert!(suggested(&more, &merged(&[(ident(U2), ident(U1))])).is_empty());
	}

	/// Chains of merges of every kind give the same members and suggestions whatever the order they
	/// were made in.
	#[test]
	fn merges_in_any_order() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 900, "A", "Vieux", 10, "fini"),
			e(now - 850, "A", "Encore", 10, "fini"),
			uid(e(now - 800, "B", "Arthur", 20, "fini"), U1),
			uid(e(now - 700, "C", "Arturo", 30, "fini"), U2),
			e(now - 600, "D", "Lance", 40, "fini"),
			e(now - 500, "E", "Lancelot", 50, "fini"),
			uid(e(now - 400, "F", "Lancelot", 60, "fini"), D),
			e(now - 300, "G", "Perceval", 70, "fini"),
		];
		let pairs = [
			(nick("Encore"), nick("Vieux")),
			(nick("Vieux"), ident(U1)),
			(ident(U2), ident(U1)),
			(nick("Lance"), nick("Lancelot")),
			(ident(E), nick("Perceval")),
		];
		let expected = [m("Arturo", true, 4), m("Lancelot", false, 2), m("Lancelot", true, 1), m("Perceval", true, 1)];
		let ids = |dir: &Directory| {
			let mut v: Vec<String> = compute(&entries, dir, now, 30).users.into_iter().map(|u| u.id).collect();
			v.sort();
			v
		};
		let first = merged(&pairs);
		assert_eq!(members(&entries, &first), expected);
		let mut reversed = pairs.clone();
		reversed.reverse();
		let other = merged(&reversed);
		assert_eq!(members(&entries, &other), expected);
		assert_eq!(ids(&first), ids(&other), "the same identifiers");
		assert_eq!(find_suggestions(&entries, &first), find_suggestions(&entries, &other));
		assert_eq!(suggested(&entries, &first), [s("Lancelot", "Lancelot")]);
		let (a, b) = (accept_all(&entries, &first), accept_all(&entries, &other));
		assert_eq!(members(&entries, &a), [m("Arturo", true, 4), m("Lancelot", true, 3), m("Perceval", true, 1)]);
		assert_eq!(ids(&a), ids(&b));
		// Undoing one merge of the chain splits it there.
		let undone = merged(&[pairs[0].clone(), pairs[2].clone(), pairs[3].clone(), pairs[4].clone()]);
		assert_eq!(
			members(&entries, &undone),
			[
				m("Arturo", true, 2),
				m("Encore", false, 2),
				m("Lancelot", false, 2),
				m("Lancelot", true, 1),
				m("Perceval", true, 1)
			]
		);
	}

	/// After a statistics reset, the merges kept are named as they were when made; an older file
	/// without those names still never shows an empty name.
	#[test]
	fn merged_names_survive_a_reset() {
		let mut dir = Directory::with_key("cle");
		dir.merge(ident(U2), ident(U1));
		dir.merge(nick("Vieux"), ident(U1));
		dir.merge_list[0].from_name = "Merlin".into();
		dir.merge_list[0].into_name = "Sire Testeur".into();
		let views = merge_views(&[], &dir, Lang::Fr);
		let views: Vec<(&str, &str, &str)> = views.iter().map(|m| (m.from.as_str(), m.into.as_str(), m.shown.as_str())).collect();
		assert_eq!(views, [("Merlin", "Sire Testeur", "Sire Testeur"), ("Vieux", "Sire Testeur", "Sire Testeur")]);
		// Seen on the server since: the current nickname.
		dir.see("Merlin le Sage", U2, 100_000_000);
		assert_eq!(merge_views(&[], &dir, Lang::En)[0].shown, "Merlin le Sage");
		// Nothing names them any more.
		let mut bare = Directory::with_key("cle");
		bare.merge(ident(U2), ident(U1));
		let views = merge_views(&[], &bare, Lang::En);
		assert_eq!(
			(views[0].from.as_str(), views[0].into.as_str(), views[0].shown.as_str()),
			("Unknown member", "Unknown member", "Unknown member")
		);
		assert_eq!(merge_views(&[], &bare, Lang::Fr)[0].from, "Membre inconnu");
		assert_eq!(shown_name(&[], &bare, &ident(U1)), "", "the caller words it");
	}

	#[test]
	fn finding_people_by_id() {
		let now = 100_000_000;
		let entries = vec![uid(e(now - 900, "A", "Arthur", 10, "fini"), U1), e(now - 800, "B", "Vieux", 20, "fini")];
		let dir = Directory::with_key("cle");
		let v = compute(&entries, &dir, now, 30);
		let id = |name: &str| v.users.iter().find(|u| u.name == name).unwrap().id.as_str();
		let found = find_people(&entries, &dir, &[id("Arthur"), id("Vieux"), "0123456789abcdef"]);
		assert_eq!(found[0], Some(Found { key: PersonKey::Uid(U1.into()), name: "Arthur".into(), linked: true }));
		assert_eq!(found[1], Some(Found { key: PersonKey::Name("Vieux".into()), name: "Vieux".into(), linked: false }));
		assert_eq!(found[2], None);
		// Nothing in the view gives an identity away.
		let json = serde_json::to_string(&compute_with(&entries, &dir, now, 30, true)).unwrap();
		assert!(!json.contains(U1), "{}", json);
		let json = serde_json::to_string(&members_view(&entries, &dir, Lang::En)).unwrap();
		assert!(!json.contains(U1), "{}", json);
		assert!(json.contains(r#""linked":true"#) && json.contains(r#""aka":[]"#), "{}", json);
	}

	/// The merge tools: every member since the history began (not only the period), each
	/// suggestion with the numbers of both sides, the merges made.
	#[test]
	fn members_for_the_merge_tools() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 90 * 86_400, "A", "Arthur", 10, "fini"),
			e(now - 80 * 86_400, "B", "Arthur", 10, "fini"),
			e(now - 70 * 86_400, "C", "Lancelot", 10, "echec"),
			heard(e(now - 60 * 86_400, "D", "Vieux", 10, "fini"), &[("Lancelot", 10)]),
			uid(e(now - 100, "E", "Arthur", 10, "fini"), U1),
		];
		let mut dir = Directory::with_key("cle");
		dir.see("Lancelot", U2, now - 50);
		dir.merge(nick("Vieux"), ident(D));
		dir.merge_list[0].into_name = "Dagonet".into();
		let v = members_view(&entries, &dir, Lang::En);
		assert!(!v.members_truncated);
		let mut names: Vec<(&str, bool, u64, u64)> =
			v.members.iter().map(|u| (u.name.as_str(), u.linked, u.requested, u.tracks_heard)).collect();
		names.sort();
		assert_eq!(names, [("Arthur", false, 2, 0), ("Arthur", true, 1, 0), ("Lancelot", false, 0, 1), ("Vieux", true, 1, 0)]);
		assert_eq!(compute(&entries, &dir, now, 30).users.len(), 1, "the period only has the newest play");
		let sv: Vec<(&str, u64, u64, &str, bool, u64)> = v
			.suggestions
			.iter()
			.map(|s| {
				(s.from.name.as_str(), s.from.requested, s.from.last_seen, s.into.name.as_str(), s.into.linked, s.into.last_seen)
			})
			.collect();
		assert_eq!(
			sv,
			[
				("Arthur", 2, now - 80 * 86_400, "Arthur", true, now - 100),
				("Lancelot", 0, now - 60 * 86_400, "Lancelot", true, now - 50)
			],
			"the identity seen on the server only is dated by the server"
		);
		assert_eq!(v.suggestions[0].from.id, dir.id_of(&nick("Arthur")));
		assert_eq!(v.suggestions[0].from.first_seen, now - 90 * 86_400);
		assert_eq!(v.suggestions[0].since, now - 100, "first play of the identity under the older nickname");
		assert_eq!(v.suggestions[1].since, 0, "seen with it on the server only");
		assert_eq!(v.suggestions[1].into.id, dir.id_of(&ident(U2)));
		assert_eq!(v.suggestions[1].into.requested, 0);
		assert_eq!(v.merges.len(), 1);
		assert_eq!((v.merges[0].from.as_str(), v.merges[0].into.as_str()), ("Vieux", "Dagonet"));
	}

	/// Since when the suggested member uses the older nickname: any nickname of the older group,
	/// any identity of the member, the earliest play; another nickname of theirs does not count.
	#[test]
	fn suggestion_since() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 9_000, "A", "Lance", 10, "fini"),
			e(now - 8_000, "B", "Lanceur", 10, "fini"),
			uid(e(now - 7_000, "C", "Galaad", 10, "fini"), U1),
			uid(e(now - 6_500, "F", "Lanceur", 0, "echec"), U2),
			heard_by(uid(e(now - 6_000, "D", "Perceval", 10, "fini"), D), &[("Lanceur", U2, 10)]),
			uid(e(now - 5_000, "E", "Lance", 10, "fini"), U1),
		];
		let mut dir = Directory::with_key("cle");
		dir.merge(nick("Lance"), nick("Lanceur"));
		assert!(members_view(&entries, &dir, Lang::En).suggestions.is_empty(), "two identities: nothing suggested");
		dir.merge(ident(U2), ident(U1));
		let v = members_view(&entries, &dir, Lang::En);
		assert_eq!(v.suggestions.len(), 1);
		let s = &v.suggestions[0];
		assert_eq!(
			(s.from.name.as_str(), s.from.aka.as_slice(), s.from.last_seen),
			("Lanceur", &["Lance".to_string()][..], now - 8_000)
		);
		assert_eq!(
			(s.into.name.as_str(), s.since),
			("Lance", now - 6_000),
			"heard as Lanceur by the second identity, a failed request not counted"
		);
	}

	/// More suggestions than 1.11.0 allowed merges: every one can be accepted, at once.
	#[test]
	fn many_suggestions_all_accepted() {
		let now = 100_000_000;
		let entries: Vec<Entry> = (0..600)
			.flat_map(|i| {
				let name = format!("Ancien{}", i);
				[e(now - 9_000, "A", &name, 10, "fini"), uid(e(now - 100, "B", &name, 10, "fini"), &format!("uid{}", i))]
			})
			.collect();
		let d = std::env::temp_dir().join(format!("stats-many-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&d).unwrap();
		let people = crate::people::People::load(&d);
		let dir = people.directory();
		let found = find_suggestions(&entries, &dir);
		assert_eq!(found.len(), 600);
		let list = found
			.iter()
			.map(|s| ((s.from.key.clone(), s.from.name.as_str()), (s.into.key.clone(), s.into.name.as_str())))
			.collect();
		people.add_merges(list, "Admin", now, Some(&dir.merge_list)).unwrap();
		let dir = people.directory();
		assert!(find_suggestions(&entries, &dir).is_empty());
		let members = members_view(&entries, &dir, Lang::En).members;
		assert!(members.len() == 600 && members.iter().all(|m| m.linked && m.requested == 2));
		let _ = std::fs::remove_dir_all(&d);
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

	/// One person's computer and phone, merged, both in the channel for a track: one listener,
	/// for the track's length.
	#[test]
	fn merged_devices_heard_once() {
		let now = 100_000_000;
		let entries = vec![
			heard_by(uid(e(now - 100, "T", "Bob", 100, "fini"), U1), &[("Bob", U1, 100), ("Bob phone", U2, 90)]),
			heard_by(uid(e(now - 50, "S", "Bob", 40, "fini"), U1), &[("Bob phone", U2, 40)]),
		];
		let dir = merged(&[(ident(U2), ident(U1))]);
		let v = compute(&entries, &dir, now, 30);
		assert_eq!(v.users.len(), 1);
		let bob = &v.users[0];
		assert_eq!((bob.listened_secs, bob.tracks_heard), (140, 2), "each track once, the longest time");
		assert_eq!((v.period.heard_secs, v.period.distinct_listeners, v.period.listened_secs), (140, 1, 140));
		// Not merged: two people, each with their own time.
		let apart = compute(&entries, &Directory::default(), now, 30);
		let mut each: Vec<_> = apart.users.iter().map(|u| (u.listened_secs, u.tracks_heard)).collect();
		each.sort();
		assert_eq!(each, [(100, 1), (130, 2)]);
		assert_eq!(apart.period.heard_secs, 230);
	}

	/// One person, a computer and a phone, both "Xav", merged; older "Xav" plays. The server saw
	/// the nickname with both, as it does for anyone online: the older plays are suggested for them
	/// all the same, as when only the history says so.
	#[test]
	fn merged_devices_are_suggested_their_nickname() {
		let now = 100_000_000;
		let entries = vec![
			e(now - 900, "A", "Xav", 10, "fini"),
			uid(e(now - 500, "B", "Xav", 10, "fini"), U1),
			uid(e(now - 400, "C", "Xav", 10, "fini"), U2),
		];
		let mut dir = merged(&[(ident(U2), ident(U1))]);
		assert_eq!(members(&entries, &dir), [m("Xav", false, 1), m("Xav", true, 2)]);
		assert_eq!(suggested(&entries, &dir), [s("Xav", "Xav")]);
		dir.see("Xav", U1, now - 500);
		dir.see("Xav", U2, now - 400);
		assert_eq!(suggested(&entries, &dir), [s("Xav", "Xav")], "the server's sightings say the same");
		// Seen on the server only, under other nicknames in the history.
		let renamed = vec![
			e(now - 900, "A", "Xav", 10, "fini"),
			uid(e(now - 500, "B", "Xavier", 10, "fini"), U1),
			uid(e(now - 400, "C", "Xavi", 10, "fini"), U2),
		];
		assert_eq!(members(&renamed, &dir), [m("Xav", false, 1), m("Xavi", true, 2)]);
		assert_eq!(suggested(&renamed, &dir), [s("Xav", "Xavi")]);
		assert_eq!(members(&renamed, &accept_all(&renamed, &dir)), [m("Xavi", true, 3)]);
		// Without the merge, two people used it: nothing suggested.
		let mut apart = Directory::default();
		apart.see("Xav", U1, now - 500);
		apart.see("Xav", U2, now - 400);
		assert_eq!(members(&renamed, &apart), [m("Xav", false, 1), m("Xavi", true, 1), m("Xavier", true, 1)]);
		assert!(suggested(&renamed, &apart).is_empty());
		// A third identity, not merged: shared again.
		dir.see("Xav", D, now - 300);
		assert!(suggested(&renamed, &dir).is_empty());
		// Too many to remember: shared for good, merges or not.
		let mut many = merged(&[(ident(U2), ident(U1))]);
		for u in [U1, U2, D, E, "x5"] {
			many.see("Xav", u, now - 600);
		}
		assert!(many.names["Xav"].many);
		assert!(suggested(&renamed, &many).is_empty());
	}

	/// Identity U1 (shown "Bob") merged into the older nickname "Zed"; older "Bob" plays are
	/// suggested for it. The member's key is an end of the merge: a reinstall merged with it, either
	/// way, makes one member of all of them.
	#[test]
	fn merge_with_a_member_after_a_suggestion() {
		let now = 100_000_000;
		let mut entries = vec![
			e(now - 900, "A", "Bob", 10, "fini"),
			e(now - 850, "B", "Zed", 10, "fini"),
			uid(e(now - 800, "C", "Bob", 10, "fini"), U1),
		];
		let base = merged(&[(ident(U1), nick("Zed"))]);
		assert_eq!(members(&entries, &base), [m("Bob", false, 1), m("Bob", true, 2)]);
		assert_eq!(suggested(&entries, &base), [s("Bob", "Bob")]);
		let found = find_suggestions(&entries, &base).remove(0);
		assert_eq!(found.into.key, nick("Zed"), "an end of the merge");
		let dir = accept_all(&entries, &base);
		assert_eq!(members(&entries, &dir), [m("Bob", true, 3)]);
		// A reinstall: a new identity, "Robert".
		entries.push(uid(e(now - 100, "D", "Robert", 10, "fini"), D));
		let v = compute(&entries, &dir, now, 30);
		let ids: Vec<&str> = v.users.iter().map(|u| u.id.as_str()).collect();
		let f = find_people(&entries, &dir, &ids);
		let key = |name: &str| f.iter().flatten().find(|x| x.name == name).unwrap().key.clone();
		let (robert, bob) = (key("Robert"), key("Bob"));
		for (from, into) in [(robert.clone(), bob.clone()), (bob, robert)] {
			let mut d = dir.clone();
			d.merge(from.clone(), into.clone());
			assert_eq!(members(&entries, &d), [m("Robert", true, 4)], "{from:?} into {into:?}");
		}
	}

	/// Small random histories and sightings, merged the way the dashboard does (with the keys
	/// `find_people` gives, or by accepting a suggestion): a merge never splits a member, puts both
	/// sides together, and never leaves more members (fewer when both sides are members); identities
	/// are only ever joined by merges; undoing a merge restores the statistics; nothing is suggested
	/// once every suggestion is accepted.
	#[test]
	fn merges_never_split_members() {
		const NOW: u64 = 100_000_000;
		const NAMES: [&str; 5] = ["Ann", "Bob", "Cid", "Dan", "Eve"];
		const UIDS: [&str; 4] = ["u1", "u2", "u3", "u4"];
		let mut seed = 0x9E37_79B9_7F4A_7C15u64;
		let mut rnd = |n: usize| {
			seed ^= seed << 13;
			seed ^= seed >> 7;
			seed ^= seed << 17;
			(seed % n as u64) as usize
		};
		// Every recorded (name, uid) → key of its member.
		type Part = BTreeMap<(String, Option<String>), PersonKey>;
		let partition = |entries: &[Entry], dir: &Directory| -> Part {
			let r = Resolver::new(entries, dir);
			let mut out = BTreeMap::new();
			for x in entries {
				let recs = std::iter::once((x.by.as_str(), x.by_uid.as_deref())).chain(x.listeners().map(|(n, u, _)| (n, u)));
				for (n, u) in recs {
					if let Some(p) = r.of(n, u) {
						out.insert((n.to_string(), u.map(str::to_string)), r.keys[p].clone());
					}
				}
			}
			out
		};
		let json = |entries: &[Entry], dir: &Directory| serde_json::to_string(&compute(entries, dir, NOW, 30)).unwrap();
		let (mut merges, mut suggestions) = (0, 0);
		for case in 0..300 {
			let n = 3 + rnd(14);
			let switch = rnd(n + 1);
			let mut entries = Vec::new();
			for i in 0..n {
				let mut x = e(NOW - 10_000 + i as u64 * 100, &format!("T{}", rnd(4)), NAMES[rnd(5)], 10 + rnd(50) as u64, "fini");
				if i >= switch {
					x.by_uid = Some(UIDS[rnd(4)].into());
				}
				for _ in 0..rnd(3) {
					let name = NAMES[rnd(5)];
					let u = UIDS[rnd(4)];
					if x.heard.contains_key(name) || (i >= switch && x.heard_uid.values().any(|v| v == u)) {
						continue;
					}
					x.heard.insert(name.into(), rnd(60) as u64);
					if i >= switch {
						x.heard_uid.insert(name.into(), u.into());
					}
				}
				entries.push(x);
			}
			let mut dir = Directory::with_key("cle");
			for k in 0..rnd(4) {
				dir.see(NAMES[rnd(5)], UIDS[rnd(4)], NOW - 50 + k as u64);
			}
			for step in 0..5 {
				let v = compute(&entries, &dir, NOW, 30);
				let sum = |f: fn(&UserStats) -> u64| v.users.iter().map(f).sum::<u64>();
				assert_eq!(sum(|u| u.listened_secs), v.period.heard_secs, "case {case} step {step}");
				assert_eq!(sum(|u| u.requested), v.period.requested_plays, "case {case} step {step}");
				if v.users.len() < 2 {
					break;
				}
				let part = partition(&entries, &dir);
				let offered = find_suggestions(&entries, &dir);
				let (from, into) = if !offered.is_empty() && rnd(2) == 0 {
					let s = offered[rnd(offered.len())].clone();
					assert!(!s.from.linked && s.into.linked, "case {case}: {s:?}");
					suggestions += 1;
					(s.from.key, s.into.key)
				} else {
					let (i, j) = (rnd(v.users.len()), rnd(v.users.len() - 1));
					let j = if j >= i { j + 1 } else { j };
					let f = find_people(&entries, &dir, &[&v.users[i].id, &v.users[j].id]);
					(f[0].clone().unwrap().key, f[1].clone().unwrap().key)
				};
				assert!(!dir.merge_list.iter().any(|m| m.from == from), "case {case}: {from:?} is merged already");
				let before = json(&entries, &dir);
				let mut after = dir.clone();
				after.merge(from.clone(), into.clone());
				merges += 1;
				let p2 = partition(&entries, &after);
				let log = || format!("case {case} step {step}: {from:?} into {into:?}, merges {:?}", after.merge_list);
				for (a, ka) in &part {
					for (b, kb) in &part {
						assert!(ka != kb || p2[a] == p2[b], "{a:?} and {b:?} split, {}", log());
					}
				}
				let side = |k: &PersonKey| part.iter().find(|(_, x)| *x == k).map(|(r, _)| p2[r].clone());
				let after_len = compute(&entries, &after, NOW, 30).users.len();
				if side(&into).is_some() {
					assert_eq!(side(&from), side(&into), "sides apart, {}", log());
					assert!(after_len < v.users.len(), "{}", log());
				} else {
					// A suggestion for an identity only seen on the server: the older plays get it.
					assert!(side(&from).is_some() && after_len == v.users.len(), "{}", log());
				}
				// Identities of one member are joined by merges.
				let mut joined = Sets::default();
				for m in &after.merge_list {
					let (a, b) = (joined.id(Node::of(&m.from)), joined.id(Node::of(&m.into)));
					joined.union(a, b);
				}
				let mut roots: HashMap<&PersonKey, HashSet<usize>> = HashMap::new();
				for ((_, u), k) in &p2 {
					if let Some(u) = u {
						let id = joined.id(Node::Uid(u));
						roots.entry(k).or_default().insert(joined.find(id));
					}
				}
				assert!(roots.values().all(|r| r.len() == 1), "identities joined without a merge, {}", log());
				// Undone: as before.
				let mut undone = after.clone();
				undone.merge_list.pop();
				assert_eq!(json(&entries, &undone), before, "{}", log());
				dir = after;
			}
			let all = accept_all(&entries, &dir);
			assert!(find_suggestions(&entries, &all).is_empty(), "case {case}: suggestions left");
			let v = compute(&entries, &all, NOW, 30);
			let sum = |f: fn(&UserStats) -> u64| v.users.iter().map(f).sum::<u64>();
			assert_eq!(sum(|u| u.listened_secs), v.period.heard_secs, "case {case}");
			assert_eq!(sum(|u| u.requested), v.period.requested_plays, "case {case}");
		}
		assert!(merges > 500, "{merges} merges tried");
		assert!(suggestions > 50, "{suggestions} suggestions accepted");
	}
}
