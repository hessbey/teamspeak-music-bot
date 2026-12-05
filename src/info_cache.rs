//! Stream information already extracted by yt-dlp (`-J`), kept for a short while so that playback
//! can start from it (`--load-info-json`) instead of extracting the same page a second time.
//!
//! Two kinds of entries, both short-lived:
//! - the info file of a link (written to the data folder's `tmp/`, readable by its owner only),
//!   reused while the stream links it contains are still valid;
//! - the link chosen for a track searched at playback time (Spotify, Apple Music), so that a track
//!   prepared ahead of its turn is not searched again.
//!
//! Entries are dropped once played and no longer queued, when stale, when the yt-dlp settings
//! change, and at startup. Nothing is kept when the cache is not initialised (`init`): playback
//! then extracts every link itself.

use std::borrow::{Borrow, Cow};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::config::ToolsConfig;

/// Longest time an entry is reused, whatever its links say (seconds).
pub const MAX_AGE: u64 = 30 * 60;
/// Same, for sites whose stream links do not tell when they expire.
pub const SHORT_MAX_AGE: u64 = 2 * 60;
/// Margin kept before the expiry of a stream link, on top of the track's duration (seconds).
const EXPIRY_MARGIN: u64 = 10 * 60;
/// Entries never seen in the queue survive this long (the track is being added); the queue is
/// checked more often than that (see `Player::sweep_info`).
const GRACE: u64 = 2 * 60;
/// Maximum number of info files (about 100 KB each).
pub const MAX_ENTRIES: usize = 24;
/// Bulky fields playback does not need (subtitle lists alone are about 500 KB on YouTube).
const DROPPED_FIELDS: [&str; 3] = ["automatic_captions", "subtitles", "heatmap"];
const PREFIX: &str = "info-";

struct Entry {
	path: PathBuf,
	saved: u64,
	/// Reusable until this time (Unix seconds).
	until: u64,
	/// Already seen in the queue: dropped as soon as it no longer is.
	seen: bool,
}

struct Choice {
	url: String,
	saved: u64,
	seen: bool,
}

/// The cache itself (one per process, see `init`); methods take the current time for the tests.
pub struct InfoCache {
	dir: PathBuf,
	next: u64,
	/// Files being written (between `reserve` and `record`), counted in `MAX_ENTRIES`.
	writing: usize,
	/// yt-dlp settings everything here was extracted with (`tools_key`).
	tools: String,
	files: HashMap<String, Entry>,
	choices: HashMap<String, Choice>,
}

impl InfoCache {
	/// Cache writing into `dir`, after deleting the files a previous run left there, for info
	/// extracted with `tools`.
	pub fn new(dir: PathBuf, tools: &ToolsConfig) -> Self {
		clean_dir(&dir);
		Self { dir, next: 1, writing: 0, tools: tools_key(tools), files: HashMap::new(), choices: HashMap::new() }
	}

	/// File to write the info of `url` into (the previous info of `url` is dropped), or `None` when
	/// the cache is full. Followed by `record` once written, or `abandon`.
	fn reserve(&mut self, url: &str, now: u64) -> Option<PathBuf> {
		self.remove(url);
		self.drop_stale(now);
		if self.files.len() + self.writing >= MAX_ENTRIES {
			// The newest entries are the ones played last: they are the ones left out.
			tracing::debug!("Stream info cache full, {} will be extracted again", url);
			return None;
		}
		let path = self.dir.join(format!("{}{}.json", PREFIX, self.next));
		self.next += 1;
		self.writing += 1;
		Some(path)
	}

	/// The info of `url`, extracted with the settings `tools` (`tools_key`), was written to `path`
	/// (`reserve`): kept unless the settings changed meanwhile, in which case the file is deleted.
	fn record(&mut self, url: &str, path: PathBuf, tools: &str, now: u64, until: u64) -> bool {
		self.writing = self.writing.saturating_sub(1);
		if tools != self.tools {
			let _ = std::fs::remove_file(&path);
			return false;
		}
		if let Some(old) = self.files.insert(url.to_string(), Entry { path: path.clone(), saved: now, until, seen: false }) {
			if old.path != path {
				let _ = std::fs::remove_file(old.path);
			}
		}
		true
	}

	/// The file reserved could not be written.
	fn abandon(&mut self) {
		self.writing = self.writing.saturating_sub(1);
	}

	/// Saves the info of `url` in one go (`bytes` is the slimmed JSON, `slim`).
	#[cfg(test)]
	fn insert(&mut self, url: &str, json: &Value, bytes: &[u8], now: u64) -> Option<PathBuf> {
		let until = reusable_until(json, url, now)?;
		let path = self.reserve(url, now)?;
		crate::settings::write_private(&path, bytes).unwrap();
		let tools = self.tools.clone();
		self.record(url, path.clone(), &tools, now, until).then_some(path)
	}

	/// Info file of `url`, if it is still valid.
	fn get(&mut self, url: &str, now: u64) -> Option<PathBuf> {
		match self.files.get(url) {
			Some(e) if now < e.until && e.path.exists() => Some(e.path.clone()),
			Some(_) => {
				self.remove(url);
				None
			}
			None => None,
		}
	}

	fn remove(&mut self, url: &str) {
		if let Some(e) = self.files.remove(url) {
			let _ = std::fs::remove_file(e.path);
		}
	}

	fn choose(&mut self, key: &str, url: &str, tools: &str, now: u64) {
		if tools != self.tools {
			return;
		}
		self.drop_stale(now);
		if self.choices.len() >= MAX_ENTRIES && !self.choices.contains_key(key) {
			return;
		}
		self.choices.insert(key.to_string(), Choice { url: url.to_string(), saved: now, seen: false });
	}

	fn choice(&mut self, key: &str, now: u64) -> Option<String> {
		self.drop_stale(now);
		self.choices.get(key).map(|c| c.url.clone())
	}

	/// Drops the expired entries, and those never seen in the queue after `GRACE` (a link
	/// resolved for a request that was then refused).
	fn drop_stale(&mut self, now: u64) {
		let unqueued = |seen: bool, saved: u64| !seen && now >= saved + GRACE;
		self.choices.retain(|_, c| now < c.saved + MAX_AGE && !unqueued(c.seen, c.saved));
		let stale: Vec<String> =
			self.files.iter().filter(|(_, e)| now >= e.until || unqueued(e.seen, e.saved)).map(|(u, _)| u.clone()).collect();
		for u in stale {
			self.remove(&u);
		}
	}

	/// Keeps only the entries of the tracks still waiting or playing (`keep`: their links and
	/// search keys, see `track_key`), plus those just saved for a track being added.
	fn retain<S: Borrow<str> + Hash + Eq>(&mut self, keep: &HashSet<S>, now: u64) {
		// Seen in the queue: kept while it stays there. Not yet seen: kept for `GRACE`.
		self.choices.retain(|key, c| {
			if keep.contains(key.as_str()) {
				c.seen = true;
			}
			keep.contains(key.as_str()) || !c.seen
		});
		let wanted: HashSet<&str> = self.choices.values().map(|c| c.url.as_str()).collect();
		let gone: Vec<String> = self
			.files
			.iter_mut()
			.filter_map(|(url, e)| {
				if keep.contains(url.as_str()) || wanted.contains(url.as_str()) {
					e.seen = true;
					None
				} else {
					e.seen.then(|| url.clone())
				}
			})
			.collect();
		for u in gone {
			self.remove(&u);
		}
		self.drop_stale(now);
	}

	fn clear(&mut self) {
		for (_, e) in self.files.drain() {
			let _ = std::fs::remove_file(e.path);
		}
		self.choices.clear();
	}

	/// Info is now extracted with `tools`: what was extracted with other settings is dropped.
	fn set_tools(&mut self, tools: &ToolsConfig) {
		let key = tools_key(tools);
		if key != self.tools {
			self.clear();
			self.tools = key;
		}
	}

	fn is_empty(&self) -> bool {
		self.files.is_empty() && self.choices.is_empty()
	}
}

/// The yt-dlp settings the extracted info depends on: links extracted through one proxy or with
/// some cookies do not play with others (YouTube binds them to the address that asked).
fn tools_key(t: &ToolsConfig) -> String {
	format!("{:?}", (&t.ytdlp, &t.proxy, &t.cookies_file, &t.ytdlp_args))
}

/// `a` and `b` extract the same info (`tools_key`).
pub fn same_extraction(a: &ToolsConfig, b: &ToolsConfig) -> bool {
	tools_key(a) == tools_key(b)
}

/// Deletes the info files left in `dir` (only those of this cache).
fn clean_dir(dir: &Path) {
	let Ok(list) = std::fs::read_dir(dir) else { return };
	for e in list.flatten() {
		let name = e.file_name();
		let name = name.to_string_lossy();
		if name.starts_with(PREFIX) && name.ends_with(".json") {
			let _ = std::fs::remove_file(e.path());
		}
	}
}

/// Until when (Unix seconds) the info of `url` can be played from: `None` if it cannot (a
/// playlist, no formats, a live stream). YouTube links carry their expiry (`expire=`, about six
/// hours ahead): the whole track must fit before it, with a margin, and never more than
/// `MAX_AGE`. Other sites get `SHORT_MAX_AGE`.
pub fn reusable_until(json: &Value, url: &str, now: u64) -> Option<u64> {
	if json.get("_type").and_then(Value::as_str).is_some_and(|t| t != "video") || json.get("entries").is_some() {
		return None;
	}
	if json.get("is_live").and_then(Value::as_bool) == Some(true) {
		return None;
	}
	let formats = json.get("formats").and_then(Value::as_array).filter(|f| !f.is_empty())?;
	let expiry = formats.iter().filter_map(|f| f.get("url").and_then(Value::as_str)).filter_map(link_expiry).min();
	match expiry {
		Some(expire) if crate::resolve::is_youtube_url(url) => {
			let duration = json.get("duration").and_then(Value::as_f64).filter(|d| *d > 0.0).map_or(0, |d| d.ceil() as u64);
			let until = expire.saturating_sub(duration + EXPIRY_MARGIN).min(now + MAX_AGE);
			(until > now).then_some(until)
		}
		_ => Some(now + SHORT_MAX_AGE),
	}
}

/// `expire` parameter (Unix seconds) of a stream link.
fn link_expiry(link: &str) -> Option<u64> {
	let query = link.split_once('?')?.1;
	query.split('&').find_map(|p| p.strip_prefix("expire=")).and_then(|v| v.parse().ok())
}

/// The info without the fields playback does not need.
pub fn slim(json: &Value) -> serde_json::Result<Vec<u8>> {
	match json.as_object() {
		Some(map) => {
			let kept: std::collections::BTreeMap<&String, &Value> =
				map.iter().filter(|(k, _)| !DROPPED_FIELDS.contains(&k.as_str())).collect();
			serde_json::to_vec(&kept)
		}
		None => serde_json::to_vec(json),
	}
}

/// Key of a track searched at playback time (same search, same result).
pub fn search_key(query: &str, duration: Option<u64>, isrc: Option<&str>) -> String {
	format!("search:{}|{}|{}", query, duration.map_or(String::new(), |d| d.to_string()), isrc.unwrap_or(""))
}

/// Key under which a track's entries are kept: its link, or its search.
pub fn track_key(source: &crate::resolve::Source) -> Cow<'_, str> {
	match source {
		crate::resolve::Source::Url(u) => Cow::Borrowed(u),
		crate::resolve::Source::Search { query, duration, isrc } => Cow::Owned(search_key(query, *duration, isrc.as_deref())),
	}
}

static CACHE: parking_lot::Mutex<Option<InfoCache>> = parking_lot::Mutex::new(None);

fn now() -> u64 {
	std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Turns the cache on, writing into `dir` (emptied of a previous run's files), for info extracted
/// with `tools`.
pub fn init(dir: PathBuf, tools: &ToolsConfig) {
	*CACHE.lock() = Some(InfoCache::new(dir, tools));
}

/// The cache is on.
pub fn enabled() -> bool {
	CACHE.lock().is_some()
}

/// Keeps the info of `url` (`yt-dlp -J` of a single video, run with `tools`) for its playback.
/// Nothing is kept if the yt-dlp settings changed since (`set_tools`). The file is written
/// outside the lock, so that a slow disk does not hold up the players.
pub fn save(url: &str, json: &Value, tools: &ToolsConfig) {
	let saved = now();
	if !enabled() {
		return;
	}
	let Some(until) = reusable_until(json, url, saved) else { return };
	let tools = tools_key(tools);
	let bytes = match slim(json) {
		Ok(b) => b,
		Err(e) => {
			tracing::debug!("Could not serialise the info of {}: {}", url, e);
			return;
		}
	};
	let path = match CACHE.lock().as_mut() {
		Some(c) if c.tools == tools => c.reserve(url, saved),
		_ => None,
	};
	let Some(path) = path else { return };
	let written = crate::settings::write_private(&path, &bytes);
	let mut cache = CACHE.lock();
	match (written, cache.as_mut()) {
		(Ok(()), Some(c)) => {
			c.record(url, path, &tools, saved, until);
		}
		(res, c) => {
			if let Err(e) = res {
				tracing::debug!("Could not write {}: {}", path.display(), e);
			}
			if let Some(c) = c {
				c.abandon();
			}
			let _ = std::fs::remove_file(&path);
		}
	}
}

/// Info file to play `url` from, if still valid.
pub fn lookup(url: &str) -> Option<PathBuf> {
	CACHE.lock().as_mut()?.get(url, now())
}

/// Forgets the info of `url` (it did not play).
pub fn forget(url: &str) {
	if let Some(c) = CACHE.lock().as_mut() {
		c.remove(url);
	}
}

/// Remembers the link chosen for a searched track (`search_key`) with the settings `tools`.
pub fn save_choice(key: &str, url: &str, tools: &ToolsConfig) {
	let tools = tools_key(tools);
	if let Some(c) = CACHE.lock().as_mut() {
		c.choose(key, url, &tools, now());
	}
}

/// Link already chosen for a searched track.
pub fn choice(key: &str) -> Option<String> {
	CACHE.lock().as_mut()?.choice(key, now())
}

/// Keeps only the entries of the tracks in `keep` (see `InfoCache::retain`).
pub fn retain<S: Borrow<str> + Hash + Eq>(keep: &HashSet<S>) {
	if let Some(c) = CACHE.lock().as_mut() {
		c.retain(keep, now());
	}
}

/// Nothing is kept (avoids building the list of tracks to keep).
pub fn is_empty() -> bool {
	CACHE.lock().as_ref().is_none_or(InfoCache::is_empty)
}

/// yt-dlp now runs with `tools`: if its proxy, cookies or arguments changed, everything saved is
/// dropped (the links may no longer work), and extractions still running with the old settings
/// will not be kept.
pub fn set_tools(tools: &ToolsConfig) {
	if let Some(c) = CACHE.lock().as_mut() {
		c.set_tools(tools);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	const NOW: u64 = 1_800_000_000;
	const YT: &str = "https://www.youtube.com/watch?v=abcdefghijk";

	fn video(expire: u64, duration: u64) -> Value {
		json!({
			"id": "abcdefghijk",
			"title": "T",
			"duration": duration,
			"automatic_captions": {"fr": [{"url": "https://x"}]},
			"subtitles": {},
			"heatmap": [1, 2],
			"formats": [
				{"format_id": "251", "url": format!("https://rr1.googlevideo.com/videoplayback?expire={}&ei=x&n=y", expire)},
				{"format_id": "140", "url": format!("https://rr1.googlevideo.com/videoplayback?ei=x&expire={}", expire + 5)},
				{"format_id": "hls", "url": "https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/1/x.m3u8"},
			],
		})
	}

	fn dir(name: &str) -> PathBuf {
		let d = std::env::temp_dir().join(format!("tsmb-info-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&d);
		std::fs::create_dir_all(&d).unwrap();
		d
	}

	fn add(c: &mut InfoCache, url: &str, json: &Value, now: u64) -> Option<PathBuf> {
		c.insert(url, json, &slim(json).unwrap(), now)
	}

	#[test]
	fn expiry_of_links() {
		assert_eq!(link_expiry("https://a/videoplayback?expire=123&x=1"), Some(123));
		assert_eq!(link_expiry("https://a/videoplayback?x=1&expire=456"), Some(456));
		assert_eq!(link_expiry("https://a/videoplayback?xexpire=1"), None);
		assert_eq!(link_expiry("https://a/expire/123/x"), None);
		assert_eq!(link_expiry("https://a/v?expire=soon"), None);
	}

	#[test]
	fn how_long_info_is_reused() {
		// Six hours of validity: capped at MAX_AGE.
		assert_eq!(reusable_until(&video(NOW + 6 * 3600, 200), YT, NOW), Some(NOW + MAX_AGE));
		// Links expiring soon: the track and the margin must fit before the earliest one.
		assert_eq!(reusable_until(&video(NOW + 1200, 200), YT, NOW), Some(NOW + 1200 - 200 - EXPIRY_MARGIN));
		assert_eq!(reusable_until(&video(NOW + 700, 200), YT, NOW), None, "already too late");
		// Other sites, or no expiry in the links: a short time only.
		assert_eq!(reusable_until(&video(NOW + 6 * 3600, 200), "https://soundcloud.com/a/b", NOW), Some(NOW + SHORT_MAX_AGE));
		let no_expiry = json!({"formats": [{"url": "https://cdn.example/a.mp3"}], "duration": 100});
		assert_eq!(reusable_until(&no_expiry, YT, NOW), Some(NOW + SHORT_MAX_AGE));
		// Nothing to play from.
		assert_eq!(reusable_until(&json!({"title": "x"}), YT, NOW), None, "no formats");
		assert_eq!(reusable_until(&json!({"formats": []}), YT, NOW), None);
		let live = json!({"is_live": true, "formats": [{"url": "https://a/b?expire=9999999999"}]});
		assert_eq!(reusable_until(&live, YT, NOW), None, "live stream");
		let list = json!({"_type": "playlist", "entries": [], "formats": [{"url": "https://a/b"}]});
		assert_eq!(reusable_until(&list, YT, NOW), None, "playlist");
	}

	#[test]
	fn slim_drops_bulky_fields_only() {
		let v: Value = serde_json::from_slice(&slim(&video(NOW, 1)).unwrap()).unwrap();
		assert!(v.get("automatic_captions").is_none() && v.get("subtitles").is_none() && v.get("heatmap").is_none());
		assert_eq!(v["formats"].as_array().unwrap().len(), 3);
		assert_eq!(v["title"], "T");
	}

	#[test]
	fn keys() {
		assert_eq!(search_key("A - B", Some(200), Some("FR123")), "search:A - B|200|FR123");
		assert_eq!(search_key("A - B", None, None), "search:A - B||");
		let s = crate::resolve::Source::Search { query: "A - B".into(), duration: Some(200), isrc: None };
		assert_eq!(track_key(&s), "search:A - B|200|");
		assert_eq!(track_key(&crate::resolve::Source::Url(YT.into())), YT);
	}

	#[cfg(unix)]
	#[test]
	fn files_are_private_and_expire() {
		use std::os::unix::fs::PermissionsExt;
		let d = dir("expire");
		let mut c = InfoCache::new(d.clone(), &ToolsConfig::default());
		let path = add(&mut c, YT, &video(NOW + 6 * 3600, 200), NOW).unwrap();
		assert!(path.starts_with(&d));
		assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
		assert!(!std::fs::read_to_string(&path).unwrap().contains("automatic_captions"));
		assert_eq!(c.get(YT, NOW + MAX_AGE - 1), Some(path.clone()));
		// Stale: forgotten and deleted.
		assert_eq!(c.get(YT, NOW + MAX_AGE), None);
		assert!(!path.exists());
		assert!(c.is_empty());
		// Not reusable: nothing written.
		assert_eq!(add(&mut c, YT, &json!({"title": "x"}), NOW), None);
		assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn replaced_forgotten_and_cleared() {
		let d = dir("replace");
		let mut c = InfoCache::new(d.clone(), &ToolsConfig::default());
		let first = add(&mut c, YT, &video(NOW + 6 * 3600, 200), NOW).unwrap();
		let second = add(&mut c, YT, &video(NOW + 6 * 3600, 200), NOW + 1).unwrap();
		assert!(!first.exists() && second.exists(), "the old file of the same link is deleted");
		c.remove(YT);
		assert!(!second.exists() && c.get(YT, NOW + 2).is_none());
		let a = add(&mut c, YT, &video(NOW + 6 * 3600, 200), NOW).unwrap();
		c.choose("search:x||", "https://www.youtube.com/watch?v=b", &tools_key(&ToolsConfig::default()), NOW);
		c.clear();
		assert!(!a.exists() && c.is_empty());
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn startup_cleans_only_its_files() {
		let d = dir("startup");
		std::fs::write(d.join("info-3.json"), "{}").unwrap();
		std::fs::write(d.join("blind-ab-1.json"), "{}").unwrap();
		let _c = InfoCache::new(d.clone(), &ToolsConfig::default());
		assert!(!d.join("info-3.json").exists());
		assert!(d.join("blind-ab-1.json").exists(), "blind test files are left alone");
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn bounded_number_of_files() {
		let d = dir("bounded");
		let mut c = InfoCache::new(d.clone(), &ToolsConfig::default());
		let v = video(NOW + 6 * 3600, 200);
		for i in 0..MAX_ENTRIES {
			assert!(add(&mut c, &format!("{}{}", YT, i), &v, NOW).is_some());
		}
		// Full: the newest one is left out, the oldest ones (played first) stay.
		assert!(add(&mut c, "https://youtu.be/late", &v, NOW).is_none());
		assert!(c.get(&format!("{}0", YT), NOW).is_some());
		assert_eq!(std::fs::read_dir(&d).unwrap().count(), MAX_ENTRIES);
		// Stale entries make room.
		assert!(add(&mut c, "https://youtu.be/late", &v, NOW + MAX_AGE).is_some());
		assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn retained_while_queued() {
		let d = dir("retain");
		let mut c = InfoCache::new(d.clone(), &ToolsConfig::default());
		let v = video(NOW + 6 * 3600, 200);
		let (a, b, chosen) = ("https://youtu.be/a", "https://youtu.be/b", "https://www.youtube.com/watch?v=c");
		let pa = add(&mut c, a, &v, NOW).unwrap();
		let pb = add(&mut c, b, &v, NOW).unwrap();
		let pc = add(&mut c, chosen, &v, NOW).unwrap();
		let key = search_key("Artist - Song", Some(200), None);
		c.choose(&key, chosen, &tools_key(&ToolsConfig::default()), NOW);
		// Just saved, not queued yet: kept during the grace period.
		c.retain(&HashSet::<String>::new(), NOW + 1);
		assert!(pa.exists() && pb.exists() && pc.exists());
		// `a` and the search are queued: `b` is dropped once the grace period is over.
		let keep: HashSet<String> = [a.to_string(), key.clone()].into();
		c.retain(&keep, NOW + GRACE);
		assert!(pa.exists() && !pb.exists());
		assert!(pc.exists(), "the link chosen for a queued search is kept");
		assert_eq!(c.choice(&key, NOW + GRACE).as_deref(), Some(chosen));
		// Played and gone from the queue: dropped at once (no more grace).
		c.retain(&HashSet::<String>::new(), NOW + GRACE + 1);
		assert!(!pa.exists() && !pc.exists());
		assert_eq!(c.choice(&key, NOW + GRACE + 1), None);
		assert!(c.is_empty());
		// Choices also expire.
		c.choose(&key, chosen, &tools_key(&ToolsConfig::default()), NOW);
		assert_eq!(c.choice(&key, NOW + MAX_AGE), None);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn unqueued_entries_make_room() {
		let d = dir("unqueued");
		let mut c = InfoCache::new(d.clone(), &ToolsConfig::default());
		let v = video(NOW + 6 * 3600, 200);
		// A link resolved but never queued (request refused): dropped after the grace period,
		// even without a look at the queue, so that it does not take a place for long.
		let lost = add(&mut c, "https://youtu.be/lost", &v, NOW).unwrap();
		let queued = add(&mut c, "https://youtu.be/queued", &v, NOW).unwrap();
		c.retain(&HashSet::from(["https://youtu.be/queued"]), NOW + 1);
		// A file being written takes a place too.
		assert!(c.reserve("https://youtu.be/writing", NOW + 1).is_some());
		for i in 0..MAX_ENTRIES - 3 {
			assert!(add(&mut c, &format!("{}{}", YT, i), &v, NOW + 1).is_some());
		}
		assert!(add(&mut c, "https://youtu.be/new", &v, NOW + GRACE - 1).is_none(), "full");
		assert!(add(&mut c, "https://youtu.be/new", &v, NOW + GRACE).is_some());
		assert!(!lost.exists() && queued.exists());
		c.abandon();
		assert_eq!(c.writing, 0);
		let _ = std::fs::remove_dir_all(&d);
	}

	#[test]
	fn other_ytdlp_settings_are_not_mixed() {
		let d = dir("tools");
		let old = ToolsConfig { proxy: "http://old:1".into(), ..ToolsConfig::default() };
		let new = ToolsConfig { proxy: "http://new:2".into(), ..ToolsConfig::default() };
		assert!(!same_extraction(&old, &new));
		assert!(same_extraction(&old, &ToolsConfig { soundcloud_fallback: true, ..old.clone() }));
		let mut c = InfoCache::new(d.clone(), &old);
		let v = video(NOW + 6 * 3600, 200);
		let kept = add(&mut c, YT, &v, NOW).unwrap();
		// An extraction through the old proxy is running when the settings change.
		let path = c.reserve("https://youtu.be/b", NOW).unwrap();
		std::fs::write(&path, "{}").unwrap();
		c.set_tools(&old);
		assert!(kept.exists(), "same settings: nothing dropped");
		c.set_tools(&new);
		assert!(!kept.exists() && c.is_empty());
		// Its result is not kept, nor a link chosen with the old settings.
		assert!(!c.record("https://youtu.be/b", path.clone(), &tools_key(&old), NOW, NOW + MAX_AGE));
		assert!(!path.exists() && c.get("https://youtu.be/b", NOW).is_none());
		c.choose("search:x||", "https://youtu.be/c", &tools_key(&old), NOW);
		assert_eq!(c.choice("search:x||", NOW), None);
		// Extractions with the new settings are.
		c.choose("search:x||", "https://youtu.be/c", &tools_key(&new), NOW);
		assert_eq!(c.choice("search:x||", NOW).as_deref(), Some("https://youtu.be/c"));
		assert!(add(&mut c, YT, &v, NOW).is_some());
		assert_eq!(c.writing, 0);
		let _ = std::fs::remove_dir_all(&d);
	}
}
