//! Listening statistics: each track played is appended to `history.jsonl` (one JSON line per
//! play); the statistics are computed on demand.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// Name recorded for what is started from the dashboard (excluded from the people rankings).
pub const DASHBOARD_REQUESTER: &str = "Tableau de bord";

/// Maximum number of history lines read back (the most recent ones).
const MAX_LINES: usize = 300_000;
/// Maximum number of people returned in the per-user statistics.
const MAX_USERS: usize = 200;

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
	pub name: String,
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
}

impl History {
	pub fn new(path: &Path) -> Self {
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

fn totals(entries: &[&Entry]) -> Totals {
	let mut tracks = HashSet::new();
	let mut people = HashSet::new();
	let mut listeners = HashSet::new();
	let mut t = Totals::default();
	for e in entries {
		if e.end == "echec" {
			t.failures += 1;
			continue;
		}
		for (name, secs) in &e.heard {
			if name != DASHBOARD_REQUESTER && *secs > 0 {
				t.heard_secs += secs;
				listeners.insert(name.as_str());
			}
		}
		t.plays += 1;
		t.listened_secs += e.secs;
		if e.end == "passe" {
			t.skips += 1;
		}
		tracks.insert(e.title.to_lowercase());
		if e.by != DASHBOARD_REQUESTER {
			people.insert(e.by.as_str());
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
fn users(played: &[&&Entry]) -> (Vec<UserStats>, bool) {
	let mut acc: HashMap<&str, UserAcc> = HashMap::new();
	for e in played {
		if e.by != DASHBOARD_REQUESTER {
			let u = acc.entry(e.by.as_str()).or_default();
			u.requested += 1;
			u.requested_secs += e.secs;
			let t = u.tracks.entry(e.title.to_lowercase()).or_insert((e.title.as_str(), e.link.as_deref(), 0, 0));
			t.2 += 1;
			t.3 += e.secs;
			*u.sources.entry(e.src.as_str()).or_default() += 1;
			u.seen(e.t);
		}
		for (name, secs) in &e.heard {
			if name != DASHBOARD_REQUESTER && *secs > 0 {
				let u = acc.entry(name.as_str()).or_default();
				u.listened_secs += secs;
				u.tracks_heard += 1;
				u.seen(e.t);
			}
		}
		if let Some(name) = e.skipped_by.as_deref().filter(|n| *n != DASHBOARD_REQUESTER) {
			let u = acc.entry(name).or_default();
			u.skips += 1;
			u.seen(e.t);
		}
	}
	let mut out: Vec<UserStats> = acc
		.into_iter()
		.map(|(name, u)| {
			let favorite = u
				.tracks
				.values()
				.max_by(|a, b| a.2.cmp(&b.2).then(a.3.cmp(&b.3)).then(b.0.cmp(a.0)))
				.map(|t| Favorite { title: t.0.to_string(), link: t.1.map(str::to_string), plays: t.2 });
			let (first_seen, last_seen) = u.seen.unwrap_or_default();
			let top_source = u.sources.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(s, _)| s.to_string());
			UserStats {
				name: name.to_string(),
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
	});
	let truncated = out.len() > MAX_USERS;
	out.truncate(MAX_USERS);
	(out, truncated)
}

pub fn compute(entries: &[Entry], now: u64, days: u64) -> StatsView {
	let since = now.saturating_sub(days * 86_400);
	let all: Vec<&Entry> = entries.iter().collect();
	let period: Vec<&Entry> = entries.iter().filter(|e| e.t >= since).collect();
	let played: Vec<&&Entry> = period.iter().filter(|e| e.end != "echec").collect();

	let mut by_track: HashMap<String, TopTrack> = HashMap::new();
	let mut by_person: HashMap<&str, TopName> = HashMap::new();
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
		if e.by != DASHBOARD_REQUESTER {
			let p = by_person.entry(e.by.as_str()).or_insert_with(|| TopName { name: e.by.clone(), plays: 0, secs: 0 });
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
	let (users, users_truncated) = users(&played);

	StatsView {
		now,
		days,
		first_play: entries.iter().map(|e| e.t).min(),
		all_time: totals(&all),
		period: totals(&period),
		top_tracks,
		top_requesters,
		sources: sort(by_source.into_values().collect()),
		events: played.iter().rev().take(50_000).map(|e| (e.t, e.secs)).collect(),
		recent,
		users,
		users_truncated,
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
			"[b]Statistics[/b] — all time: {} {} played, {} of listening.\n[b]Last {} days:[/b] {} {}, {}, {} skipped.",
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
			en: format!("\n[b]Top listener:[/b] {} ({} of listening, {} {} heard)", name, time, u.tracks_heard, tracks(u.tracks_heard)),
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
		let v = compute(&entries, now, 30);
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
		assert!(en.contains("Top listener:[/b] Merlin (7 min of listening, 4 tracks heard)"), "{}", en);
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
		let v = compute(&entries, now, 30);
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
		let v = compute(&all, 10, 30);
		assert_eq!(v.users[0].name, "Merlin");
		assert_eq!((v.users[0].listened_secs, v.users[0].skips), (20, 1));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn users_capped() {
		let now = 100_000_000;
		let entries: Vec<Entry> = (0..250).map(|i| e(now - 10, "A", &format!("p{}", i), 10, "fini")).collect();
		let v = compute(&entries, now, 30);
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
		let v = compute(std::slice::from_ref(&x), 10, 30);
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
		let v = compute(&entries, now, 30);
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
		let empty = compute(&[], 100_000_000, 30);
		assert_eq!(chat_summary(&empty, "!", Lang::En), "No statistics yet: play a track with !play.");
		assert_eq!(chat_summary(&empty, "!", Lang::Fr), "Aucune statistique pour l'instant : lance un titre avec !play.");
		let now = 100_000_000;
		let entries = vec![
			heard(e(now - 7300, "A", "Arthur", 3725, "fini"), &[("Arthur", 3725)]),
			e(now - 100, "B", "Lancelot", 60, "passe"),
		];
		let v = compute(&entries, now, 30);
		let en = chat_summary(&v, "!", Lang::En);
		assert_english(&en);
		assert!(en.starts_with("[b]Statistics[/b] — all time: 2 tracks played, 1 h 3 min of listening."), "{}", en);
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
