//! The people behind the statistics. A TeamSpeak nickname can change at any time, the identity
//! (UID) cannot: the history records both, and the statistics count per identity. This module
//! keeps what links the two:
//! - `nicknames.json`: the nicknames the bot has seen on the server, with their identities (written
//!   automatically, bounded). They only serve to suggest merges for the older plays of a nickname:
//!   a nickname seen with one identity (or with several an administrator merged together) is
//!   suggested for it; with more than a few, it is never suggested again.
//! - `people.json`: the members an administrator merged (Settings, statistics members), and the
//!   secret that makes the opaque member identifiers sent to the dashboard.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::stats::DASHBOARD_REQUESTER;

/// Maximum number of merges kept: as many as the nicknames remembered, so that every suggestion
/// can be accepted.
pub const MAX_MERGES: usize = 10_000;
/// Maximum number of nicknames and identities remembered (the oldest are forgotten first).
const MAX_NAMES: usize = 10_000;
const MAX_UIDS: usize = 10_000;
/// Identities remembered per nickname: one more, and the nickname is shared for good.
pub const MAX_NAME_UIDS: usize = 4;
/// A sighting is dated again only once its date is this old: a person who stays connected does not
/// cause a write every few seconds.
const REFRESH_SECS: u64 = 3600;
/// How often the clients on the server are read, and the minimum time between two writes of
/// `nicknames.json`.
const WATCH_EVERY: Duration = Duration::from_secs(10);
const SAVE_EVERY: Duration = Duration::from_secs(60);

/// A person in the statistics: a TeamSpeak identity, or a bare nickname (history recorded before
/// identities were, or the password session).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PersonKey {
	Uid(String),
	Name(String),
}

/// A side of a merge being made: the key, and the name it is shown under.
pub type Side<'a> = (PersonKey, &'a str);

/// "`from` counts as `into`", decided by an administrator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Merge {
	pub from: PersonKey,
	pub into: PersonKey,
	/// When (Unix seconds).
	pub t: u64,
	/// Nickname of the administrator who merged.
	pub by: String,
	/// Names the two sides were shown under when merged: still named after the history no longer
	/// does (statistics reset). Absent from files written by earlier versions.
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub from_name: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub into_name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PeopleFile {
	#[serde(default)]
	v: u32,
	/// Secret of the member identifiers (64 hex characters).
	#[serde(default)]
	key: String,
	#[serde(default)]
	merges: Vec<Merge>,
}

/// A nickname seen on the server.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NameSeen {
	/// The only identity seen with it (`None` once there are several).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub uid: Option<String>,
	/// The identities seen with it once there are several, at most `MAX_NAME_UIDS` (empty once
	/// `many`). Kept apart from `uid`: a version that does not know this field does not link the
	/// nickname to the first one.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub uids: Vec<String>,
	/// Seen with more identities than that: never suggested.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub many: bool,
	/// Last seen (Unix seconds, refreshed hourly).
	pub t: u64,
}

/// Latest nickname of an identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UidSeen {
	pub name: String,
	pub t: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Sightings {
	#[serde(default)]
	v: u32,
	#[serde(default)]
	names: BTreeMap<String, NameSeen>,
	#[serde(default)]
	uids: BTreeMap<String, UidSeen>,
}

/// Copy of what the statistics need: merges, sightings and the identifier secret.
#[derive(Debug, Clone, Default)]
pub struct Directory {
	key: String,
	/// The merges in the order they were made.
	pub merge_list: Vec<Merge>,
	pub names: BTreeMap<String, NameSeen>,
	pub uids: BTreeMap<String, UidSeen>,
}

impl NameSeen {
	/// The identities seen with it (none once `many`).
	pub fn identities(&self) -> impl Iterator<Item = &str> {
		self.uid.iter().chain(&self.uids).map(String::as_str)
	}
}

impl Directory {
	/// Opaque identifier of a person for the dashboard: 16 hex characters of a keyed hash. Says
	/// nothing about the identity, and cannot be checked against a known UID without the secret.
	pub fn id_of(&self, k: &PersonKey) -> String {
		use sha2::Digest;
		let (kind, value) = match k {
			PersonKey::Uid(u) => ("uid", u),
			PersonKey::Name(n) => ("name", n),
		};
		let mut h = sha2::Sha256::new();
		h.update(self.key.as_bytes());
		h.update(b"\0person\0");
		h.update(kind.as_bytes());
		h.update(b"\0");
		h.update(value.as_bytes());
		h.finalize().iter().take(8).map(|b| format!("{:02x}", b)).collect()
	}

	#[cfg(test)]
	pub fn with_key(key: &str) -> Self {
		Self { key: key.into(), ..Default::default() }
	}

	#[cfg(test)]
	pub fn merge(&mut self, from: PersonKey, into: PersonKey) {
		self.merge_list.push(Merge { from, into, t: 1, by: "test".into(), from_name: String::new(), into_name: String::new() });
	}

	#[cfg(test)]
	pub fn see(&mut self, name: &str, uid: &str, t: u64) {
		see(&mut self.names, &mut self.uids, name, uid, t);
	}
}

/// Refusal of a merge or of its undoing.
#[derive(Debug, PartialEq)]
pub enum MergeError {
	/// Both are already the same person.
	Same,
	/// `from` is already merged into someone.
	AlreadyMerged,
	/// `into` already counts as `from`.
	Cycle,
	/// `MAX_MERGES` reached.
	Full,
	/// The merges changed since the caller read them (another administrator).
	Changed,
	/// No such merge.
	Unknown,
	/// The file could not be written.
	Save(String),
}

struct Inner {
	file: PeopleFile,
	seen: Sightings,
	/// The files could be read at start: they may be written (otherwise they are left untouched).
	people_writable: bool,
	names_writable: bool,
	/// Sightings changed since the last write.
	dirty: bool,
	last_save: Option<Instant>,
}

pub struct People {
	people_path: PathBuf,
	names_path: PathBuf,
	inner: Mutex<Inner>,
}

/// Reads a JSON data file (missing: empty). A damaged one is renamed `.bak` (and reported): the bot
/// starts with an empty one rather than not at all. `None`: the file exists but cannot be read
/// (permissions, I/O error); it must then not be overwritten.
fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Option<T> {
	match std::fs::read(path) {
		Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_else(|e| {
			let bak = path.with_extension("json.bak");
			let kept = std::fs::rename(path, &bak).is_ok();
			tracing::error!(
				"{} is unreadable ({}): starting with an empty one{}",
				path.display(),
				e,
				if kept { format!(" (copy kept: {})", bak.display()) } else { String::new() }
			);
			T::default()
		})),
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(T::default()),
		Err(e) => {
			tracing::error!("Could not read {} ({}): it is left as it is and not saved until the next start", path.display(), e);
			None
		}
	}
}

/// Writes atomically (temporary file, then renamed), readable by the owner only.
fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
	let tmp = path.with_extension("json.tmp");
	serde_json::to_vec(value)
		.map_err(|e| e.to_string())
		.and_then(|b| crate::settings::write_private(&tmp, &b).map_err(|e| e.to_string()))
		.and_then(|_| std::fs::rename(&tmp, path).map_err(|e| e.to_string()))
}

/// Records that `name` is used by `uid` at `t`. Returns whether something changed.
fn see(names: &mut BTreeMap<String, NameSeen>, uids: &mut BTreeMap<String, UidSeen>, name: &str, uid: &str, t: u64) -> bool {
	if name.is_empty() || uid.is_empty() || name == DASHBOARD_REQUESTER {
		return false;
	}
	let mut changed = false;
	match names.get_mut(name) {
		None => {
			names.insert(name.to_string(), NameSeen { uid: Some(uid.to_string()), uids: Vec::new(), many: false, t });
			changed = true;
		}
		Some(n) => {
			if !n.many && !n.identities().any(|u| u == uid) {
				// Another identity: suggested only if an administrator merges them all; past the
				// limit, never suggested again.
				let mut all: Vec<String> = n.uid.take().into_iter().chain(std::mem::take(&mut n.uids)).collect();
				all.push(uid.to_string());
				if all.len() > MAX_NAME_UIDS {
					n.many = true;
				} else {
					n.uids = all;
				}
				n.t = t;
				changed = true;
			} else if t >= n.t + REFRESH_SECS {
				n.t = t;
				changed = true;
			}
		}
	}
	match uids.get_mut(uid) {
		Some(u) if u.name == name => {
			if t >= u.t + REFRESH_SECS {
				u.t = t;
				changed = true;
			}
		}
		_ => {
			uids.insert(uid.to_string(), UidSeen { name: name.to_string(), t });
			changed = true;
		}
	}
	changed
}

/// Forgets the oldest entries once a map is 10 % over `max`. Nicknames seen with several identities
/// are forgotten last, so they are not suggested again by mistake.
fn prune(names: &mut BTreeMap<String, NameSeen>, uids: &mut BTreeMap<String, UidSeen>, max_names: usize, max_uids: usize) {
	if names.len() > max_names + max_names / 10 {
		let mut order: Vec<(bool, u64, String)> = names.iter().map(|(k, v)| (v.uid.is_none(), v.t, k.clone())).collect();
		order.sort();
		for (_, _, k) in order.into_iter().take(names.len() - max_names) {
			names.remove(&k);
		}
	}
	if uids.len() > max_uids + max_uids / 10 {
		let mut order: Vec<(u64, String)> = uids.iter().map(|(k, v)| (v.t, k.clone())).collect();
		order.sort();
		for (_, k) in order.into_iter().take(uids.len() - max_uids) {
			uids.remove(&k);
		}
	}
}

/// Follows the merges (`from` → `into`) from `k` (at most 16 steps).
fn follow<'a>(merges: &HashMap<&'a PersonKey, &'a PersonKey>, mut k: &'a PersonKey) -> Vec<&'a PersonKey> {
	let mut path = vec![k];
	for _ in 0..16 {
		match merges.get(k) {
			Some(next) if !path.contains(next) => {
				k = next;
				path.push(k);
			}
			_ => break,
		}
	}
	path
}

impl People {
	/// Loads `people.json` and `nicknames.json` from `data_dir` (created when missing).
	pub fn load(data_dir: &Path) -> Self {
		let people_path = data_dir.join("people.json");
		let names_path = data_dir.join("nicknames.json");
		let file: Option<PeopleFile> = load_json(&people_path);
		let seen: Option<Sightings> = load_json(&names_path);
		let (people_writable, names_writable) = (file.is_some(), seen.is_some());
		let (mut file, seen) = (file.unwrap_or_default(), seen.unwrap_or_default());
		if file.key.len() != 64 {
			file.key = crate::auth::random_token();
			file.v = 1;
			if people_writable {
				if let Err(e) = save_json(&people_path, &file) {
					tracing::warn!("Could not save {}: {}", people_path.display(), e);
				}
			}
		}
		let inner = Inner { file, seen, people_writable, names_writable, dirty: false, last_save: None };
		Self { people_path, names_path, inner: Mutex::new(inner) }
	}

	/// Notes the clients present on the server (`(uid, nickname)`). Returns whether something new
	/// was learned.
	pub fn observe<'a>(&self, clients: impl IntoIterator<Item = (&'a str, &'a str)>, now: u64) -> bool {
		let mut g = self.inner.lock();
		let Inner { seen, dirty, .. } = &mut *g;
		let mut changed = false;
		for (uid, name) in clients {
			changed |= see(&mut seen.names, &mut seen.uids, name, uid, now);
		}
		if changed {
			prune(&mut seen.names, &mut seen.uids, MAX_NAMES, MAX_UIDS);
			*dirty = true;
		}
		changed
	}

	/// What the statistics need, copied.
	pub fn directory(&self) -> Directory {
		let g = self.inner.lock();
		Directory {
			key: g.file.key.clone(),
			merge_list: g.file.merges.clone(),
			names: g.seen.names.clone(),
			uids: g.seen.uids.clone(),
		}
	}

	/// Latest nickname seen for an identity.
	pub fn current_name(&self, uid: &str) -> Option<String> {
		self.inner.lock().seen.uids.get(uid).map(|u| u.name.clone())
	}

	/// `from` now counts as `into` (both as shown in the statistics, with the name each is shown
	/// under). Saved right away. `based_on`: the merges the caller worked from (`Directory`); the
	/// merge is refused if they changed since.
	pub fn add_merge(&self, from: Side, into: Side, by: &str, now: u64, based_on: Option<&[Merge]>) -> Result<(), MergeError> {
		self.add_merges(vec![(from, into)], by, now, based_on)
	}

	/// Several merges at once, each as `add_merge` takes it: all of them, or none if one is refused.
	/// Saved right away, once.
	pub fn add_merges(&self, list: Vec<(Side, Side)>, by: &str, now: u64, based_on: Option<&[Merge]>) -> Result<(), MergeError> {
		let mut g = self.inner.lock();
		if !g.people_writable {
			return Err(MergeError::Save("people.json could not be read at start".into()));
		}
		if based_on.is_some_and(|seen| seen != g.file.merges.as_slice()) {
			return Err(MergeError::Changed);
		}
		if g.file.merges.len() + list.len() > MAX_MERGES {
			return Err(MergeError::Full);
		}
		let added: Vec<Merge> = list
			.into_iter()
			.map(|((from, from_name), (into, into_name))| Merge {
				from,
				into,
				t: now,
				by: by.to_string(),
				from_name: from_name.to_string(),
				into_name: into_name.to_string(),
			})
			.collect();
		{
			let mut links: HashMap<&PersonKey, &PersonKey> = g.file.merges.iter().map(|m| (&m.from, &m.into)).collect();
			for m in &added {
				if m.from == m.into {
					return Err(MergeError::Same);
				}
				if links.contains_key(&m.from) {
					return Err(MergeError::AlreadyMerged);
				}
				if follow(&links, &m.into).contains(&&m.from) {
					return Err(MergeError::Cycle);
				}
				links.insert(&m.from, &m.into);
			}
		}
		let before = g.file.merges.len();
		g.file.merges.extend(added);
		g.file.v = 1;
		if let Err(e) = save_json(&self.people_path, &g.file) {
			g.file.merges.truncate(before);
			tracing::error!("Could not save {}: {}", self.people_path.display(), e);
			return Err(MergeError::Save(e));
		}
		Ok(())
	}

	/// Undoes the merge whose `from` matches. Saved right away.
	pub fn remove_merge(&self, matches: impl Fn(&PersonKey) -> bool) -> Result<Merge, MergeError> {
		let mut g = self.inner.lock();
		let Some(i) = g.file.merges.iter().position(|m| matches(&m.from)) else { return Err(MergeError::Unknown) };
		if !g.people_writable {
			return Err(MergeError::Save("people.json could not be read at start".into()));
		}
		let removed = g.file.merges.remove(i);
		if let Err(e) = save_json(&self.people_path, &g.file) {
			g.file.merges.insert(i, removed);
			tracing::error!("Could not save {}: {}", self.people_path.display(), e);
			return Err(MergeError::Save(e));
		}
		Ok(removed)
	}

	/// Forgets the nicknames seen on the server (statistics reset): written right away.
	pub fn forget_sightings(&self) {
		{
			let mut g = self.inner.lock();
			g.seen.names.clear();
			g.seen.uids.clear();
			g.dirty = true;
		}
		self.save_if_dirty(Duration::ZERO);
	}

	/// Writes `nicknames.json` if it changed, at most once every `min_interval`.
	pub fn save_if_dirty(&self, min_interval: Duration) {
		let mut g = self.inner.lock();
		if !g.dirty || !g.names_writable || g.last_save.is_some_and(|t| t.elapsed() < min_interval) {
			return;
		}
		g.dirty = false;
		g.last_save = Some(Instant::now());
		g.seen.v = 1;
		if let Err(e) = save_json(&self.names_path, &g.seen) {
			tracing::warn!("Could not save {}: {}", self.names_path.display(), e);
		}
	}
}

/// Reads the clients on the server every few seconds and remembers their nicknames. Runs apart from
/// the bot loop (nothing slows down the audio), even without the dashboard.
pub async fn watch(snapshot: Arc<RwLock<crate::web::Snapshot>>, people: Arc<People>) {
	let mut every = tokio::time::interval(WATCH_EVERY);
	every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
	loop {
		every.tick().await;
		let clients: Vec<(String, String)> = {
			let s = snapshot.read().unwrap();
			if !s.connected {
				continue;
			}
			s.clients.iter().map(|c| (c.uid.clone(), c.name.clone())).collect()
		};
		people.observe(clients.iter().map(|(u, n)| (u.as_str(), n.as_str())), crate::library::now());
		let p = people.clone();
		let _ = tokio::task::spawn_blocking(move || p.save_if_dirty(SAVE_EVERY)).await;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn dir() -> PathBuf {
		let d = std::env::temp_dir().join(format!("people-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&d).unwrap();
		d
	}

	#[test]
	fn one_then_many() {
		let (mut names, mut uids) = (BTreeMap::new(), BTreeMap::new());
		assert!(see(&mut names, &mut uids, "Arthur", "u1", 100));
		assert_eq!(names["Arthur"], NameSeen { uid: Some("u1".into()), uids: vec![], many: false, t: 100 });
		assert!(!see(&mut names, &mut uids, "Arthur", "u1", 200), "nothing new within the hour");
		assert!(see(&mut names, &mut uids, "Arthur", "u1", 100 + REFRESH_SECS), "dated again after an hour");
		// Other identities: all kept, the merges decide.
		assert!(see(&mut names, &mut uids, "Arthur", "u2", 5000));
		assert_eq!(names["Arthur"], NameSeen { uid: None, uids: vec!["u1".into(), "u2".into()], many: false, t: 5000 });
		assert!(!see(&mut names, &mut uids, "Arthur", "u1", 5001), "known already");
		for (i, u) in ["u3", "u4"].iter().enumerate() {
			assert!(see(&mut names, &mut uids, "Arthur", u, 5002 + i as u64));
		}
		assert_eq!(names["Arthur"].identities().collect::<Vec<_>>(), ["u1", "u2", "u3", "u4"]);
		// One more than the limit: shared for good.
		assert!(see(&mut names, &mut uids, "Arthur", "u5", 5010));
		assert_eq!(names["Arthur"], NameSeen { uid: None, uids: vec![], many: true, t: 5010 });
		see(&mut names, &mut uids, "Arthur", "u6", 5011);
		assert_eq!(names["Arthur"], NameSeen { uid: None, uids: vec![], many: true, t: 5010 }, "shared for good");
		// The latest nickname of each identity.
		assert!(see(&mut names, &mut uids, "Arthur le Roi", "u1", 6000));
		assert_eq!(uids["u1"], UidSeen { name: "Arthur le Roi".into(), t: 6000 });
		assert!(!see(&mut names, &mut uids, DASHBOARD_REQUESTER, "u9", 1), "never the dashboard name");
		assert!(!see(&mut names, &mut uids, "", "u9", 1));
		assert!(!uids.contains_key("u9"));
	}

	#[test]
	fn older_sightings_file() {
		let d = dir();
		std::fs::write(d.join("nicknames.json"), r#"{"v":1,"names":{"A":{"uid":"u1","t":5},"B":{"many":true,"t":6}},"uids":{}}"#)
			.unwrap();
		let names = People::load(&d).directory().names;
		assert_eq!(names["A"].identities().collect::<Vec<_>>(), ["u1"]);
		assert!(names["B"].many && names["B"].identities().next().is_none(), "still shared");
		// What a version without the list reads from a nickname seen with several: no identity.
		let mut p = BTreeMap::new();
		see(&mut p, &mut BTreeMap::new(), "C", "u1", 1);
		see(&mut p, &mut BTreeMap::new(), "C", "u2", 2);
		let json = serde_json::to_value(&p["C"]).unwrap();
		assert_eq!(json, serde_json::json!({"uids": ["u1", "u2"], "t": 2}));
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn bounded() {
		let (mut names, mut uids) = (BTreeMap::new(), BTreeMap::new());
		for i in 0..120u64 {
			see(&mut names, &mut uids, &format!("n{}", i), &format!("u{}", i), 1000 + i);
		}
		// A shared nickname, old: kept before the recent ones.
		see(&mut names, &mut uids, "n0", "autre", 1000);
		prune(&mut names, &mut uids, 100, 50);
		assert_eq!(names.len(), 100);
		assert_eq!(names["n0"].uids, ["u0", "autre"], "the shared nickname is kept");
		assert!(!names.contains_key("n1") && names.contains_key("n119"), "the oldest are forgotten");
		assert_eq!(uids.len(), 50);
		assert!(uids.contains_key("u119") && !uids.contains_key("u5"));
		// Within 10 % of the limit: nothing is removed.
		let before = names.len();
		for i in 0..5u64 {
			see(&mut names, &mut uids, &format!("x{}", i), "ux", 5000);
		}
		prune(&mut names, &mut uids, 100, 50);
		assert_eq!(names.len(), before + 5);
	}

	#[test]
	fn files_round_trip() {
		let d = dir();
		let p = People::load(&d);
		let key = p.directory().key.clone();
		assert_eq!(key.len(), 64, "the secret is created at once");
		assert!(p.observe([("u1", "Arthur"), ("u2", "Merlin")], 100));
		assert!(!p.observe([("u1", "Arthur")], 101));
		p.add_merge((PersonKey::Name("Vieux".into()), "Vieux"), (PersonKey::Uid("u1".into()), "Arthur"), "Admin", 7, None)
			.unwrap();
		p.save_if_dirty(SAVE_EVERY);
		// Throttled: a second change is not written right away...
		p.observe([("u3", "Perceval")], 102);
		p.save_if_dirty(SAVE_EVERY);
		let again = People::load(&d);
		let dir2 = again.directory();
		assert_eq!(dir2.key, key);
		let m = &dir2.merge_list[0];
		assert_eq!((&m.from, &m.into), (&PersonKey::Name("Vieux".into()), &PersonKey::Uid("u1".into())));
		assert_eq!((m.from_name.as_str(), m.into_name.as_str()), ("Vieux", "Arthur"), "the names of the time are kept");
		assert_eq!(dir2.names["Arthur"].uid.as_deref(), Some("u1"));
		assert!(!dir2.uids.contains_key("u3"));
		// ... but on demand (shutdown).
		p.save_if_dirty(Duration::ZERO);
		assert_eq!(People::load(&d).current_name("u3").as_deref(), Some("Perceval"));
		// A statistics reset forgets the sightings, not the merges.
		p.forget_sightings();
		let after = People::load(&d).directory();
		assert!(after.names.is_empty() && after.uids.is_empty());
		assert_eq!(after.merge_list.len(), 1);
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			for f in ["people.json", "nicknames.json"] {
				let mode = std::fs::metadata(d.join(f)).unwrap().permissions().mode();
				assert_eq!(mode & 0o777, 0o600, "{}", f);
			}
		}
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn unreadable_file_set_aside() {
		let d = dir();
		std::fs::write(d.join("people.json"), "{ cassé").unwrap();
		std::fs::write(d.join("nicknames.json"), r#"{"names":3}"#).unwrap();
		let p = People::load(&d);
		assert_eq!(p.directory().key.len(), 64);
		assert_eq!(std::fs::read_to_string(d.join("people.json.bak")).unwrap(), "{ cassé");
		assert_eq!(std::fs::read_to_string(d.join("nicknames.json.bak")).unwrap(), r#"{"names":3}"#);
		assert!(p.directory().names.is_empty());
		let _ = std::fs::remove_dir_all(&d);
	}

	/// A file that exists but cannot be read (left to another user, I/O error) is never replaced:
	/// the merges and the member identifiers survive.
	#[cfg(unix)]
	#[test]
	fn unreadable_file_left_alone() {
		use std::os::unix::fs::PermissionsExt;
		let d = dir();
		// A directory in place of the file reads as an error other than "not found", even as root.
		std::fs::create_dir(d.join("people.json")).unwrap();
		std::fs::create_dir(d.join("nicknames.json")).unwrap();
		let p = People::load(&d);
		assert_eq!(p.directory().key.len(), 64, "a key for this run only");
		assert!(d.join("people.json").is_dir() && !d.join("people.json.bak").exists());
		let (a, b) = (PersonKey::Uid("a".into()), PersonKey::Uid("b".into()));
		assert!(
			matches!(p.add_merge((a, "a"), (b, "b"), "x", 1, None), Err(MergeError::Save(_))),
			"refused rather than lost at the next start"
		);
		assert!(p.observe([("u1", "Arthur")], 100));
		p.save_if_dirty(Duration::ZERO);
		assert!(d.join("nicknames.json").is_dir());
		assert!(!d.join("nicknames.json.tmp").exists() && !d.join("people.json.tmp").exists());
		// A file readable again later is used as it is.
		std::fs::remove_dir(d.join("people.json")).unwrap();
		let first = People::load(&d);
		let key = first.directory().key.clone();
		first.add_merge((PersonKey::Name("v".into()), "v"), (PersonKey::Uid("u".into()), "u"), "x", 1, None).unwrap();
		let f = d.join("people.json");
		std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
		if std::fs::read(&f).is_err() {
			// Not root: the file is unreadable, and stays untouched.
			let p = People::load(&d);
			assert_ne!(p.directory().key, key);
			std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
		} else {
			std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
		}
		let again = People::load(&d).directory();
		assert_eq!(again.key, key);
		assert_eq!(again.merge_list.len(), 1);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn merge_rules() {
		let d = dir();
		let p = People::load(&d);
		let (a, b, c) = (PersonKey::Uid("a".into()), PersonKey::Uid("b".into()), PersonKey::Name("c".into()));
		assert_eq!(p.add_merge((a.clone(), ""), (a.clone(), ""), "x", 1, None), Err(MergeError::Same));
		p.add_merge((a.clone(), ""), (b.clone(), ""), "x", 1, None).unwrap();
		assert_eq!(p.add_merge((a.clone(), ""), (c.clone(), ""), "x", 1, None), Err(MergeError::AlreadyMerged));
		p.add_merge((b.clone(), ""), (c.clone(), ""), "x", 1, None).unwrap();
		assert_eq!(p.add_merge((c.clone(), ""), (a.clone(), ""), "x", 1, None), Err(MergeError::Cycle), "c → a → b → c");
		let removed = p.remove_merge(|k| k == &b).unwrap();
		assert_eq!((removed.from, removed.into), (b.clone(), c.clone()));
		assert_eq!(p.remove_merge(|k| k == &b), Err(MergeError::Unknown));
		let fill = |from: std::ops::Range<usize>| -> Vec<(Side, Side)> {
			from.map(|i| ((PersonKey::Name(format!("n{}", i)), ""), (b.clone(), ""))).collect()
		};
		// A batch that would go over the limit is refused whole.
		assert_eq!(p.add_merges(fill(1..MAX_MERGES + 1), "x", 1, None), Err(MergeError::Full));
		assert_eq!(p.directory().merge_list.len(), 1);
		p.add_merges(fill(1..MAX_MERGES), "x", 1, None).unwrap();
		assert_eq!(p.add_merge((PersonKey::Name("trop".into()), ""), (b.clone(), ""), "x", 1, None), Err(MergeError::Full));
		let _ = std::fs::remove_dir_all(&d);
	}

	/// Merges made from a copy of the merges another administrator changed since are refused.
	#[test]
	fn merges_from_an_old_copy() {
		let d = dir();
		let p = People::load(&d);
		let (a, b, c) = (PersonKey::Name("a".into()), PersonKey::Uid("b".into()), PersonKey::Uid("c".into()));
		p.add_merge((b.clone(), "B"), (c.clone(), "C"), "x", 1, None).unwrap();
		let seen = p.directory().merge_list;
		// Undone meanwhile: what was worked out from `seen` no longer holds.
		p.remove_merge(|k| k == &b).unwrap();
		assert_eq!(p.add_merges(vec![((a.clone(), "A"), (c.clone(), "C"))], "x", 2, Some(&seen)), Err(MergeError::Changed));
		assert!(p.directory().merge_list.is_empty());
		let now = p.directory().merge_list;
		p.add_merges(vec![((a.clone(), "A"), (c.clone(), "C"))], "x", 2, Some(&now)).unwrap();
		assert_eq!(p.directory().merge_list.len(), 1);
		let _ = std::fs::remove_dir_all(&d);
	}

	/// Several merges at once (suggestions accepted together): all of them, or none.
	#[test]
	fn merges_together() {
		let d = dir();
		let p = People::load(&d);
		let (a, b, c) = (PersonKey::Name("a".into()), PersonKey::Name("b".into()), PersonKey::Uid("c".into()));
		let u = PersonKey::Uid("u".into());
		p.add_merges(vec![((a.clone(), "A"), (c.clone(), "C")), ((b.clone(), "B"), (c.clone(), "C"))], "x", 1, None).unwrap();
		assert_eq!(People::load(&d).directory().merge_list.len(), 2, "saved");
		// One refused (merged already): none made.
		let refused =
			p.add_merges(vec![((u.clone(), "U"), (c.clone(), "C")), ((a.clone(), "A"), (u.clone(), "U"))], "x", 2, None);
		assert_eq!(refused, Err(MergeError::AlreadyMerged));
		// Within the batch too.
		let twice = p.add_merges(vec![((u.clone(), "U"), (c.clone(), "C")), ((u.clone(), "U"), (b.clone(), "B"))], "x", 2, None);
		assert_eq!(twice, Err(MergeError::AlreadyMerged));
		let merges = People::load(&d).directory().merge_list;
		assert_eq!(merges.iter().map(|m| (m.from.clone(), m.from_name.as_str())).collect::<Vec<_>>(), [(a, "A"), (b, "B")]);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn ids() {
		let dir = Directory::with_key("secret");
		let a = dir.id_of(&PersonKey::Uid("abc=".into()));
		assert_eq!(a, dir.id_of(&PersonKey::Uid("abc=".into())), "stable");
		assert_eq!(a.len(), 16);
		assert!(a.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
		assert_ne!(a, dir.id_of(&PersonKey::Name("abc=".into())), "a nickname is not an identity");
		assert_ne!(a, Directory::with_key("autre").id_of(&PersonKey::Uid("abc=".into())), "keyed");
		// Pinned: the identifiers of open pages survive a restart.
		assert_eq!(a, "97a53ed197bd09af");
	}
}
