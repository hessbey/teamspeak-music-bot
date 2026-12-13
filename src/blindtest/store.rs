//! Saved blind test games (`blindtest.jsonl`, one JSON line per game) and the all-time
//! leaderboard, computed on demand.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

/// Maximum number of lines read back (the most recent ones).
const MAX_LINES: usize = 20_000;
/// Number of recent games whose tracks are avoided in the next draw.
const RECENT_GAMES: usize = 2;
/// Maximum number of people on the leaderboard.
const MAX_ENTRIES: usize = 200;
/// Number of recent games listed under the leaderboard.
const RECENT_LISTED: usize = 20;

/// Player of a saved game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecordPlayer {
	/// `uid:<UID>` (TeamSpeak login) or `nom:<folded nickname>` (password login).
	pub key: String,
	pub name: String,
	pub points: u32,
	pub rank: u32,
	pub rounds: u32,
	pub titles: u32,
	pub artists: u32,
	pub feats: u32,
}

/// Track played during a game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecordTrack {
	/// Deduplication key (`meta::dedupe_key`).
	pub k: String,
	pub title: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub artist: Option<String>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub feats: Vec<String>,
}

/// Game finished, or aborted after at least one revealed round.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameRecord {
	pub v: u32,
	/// End of the game (Unix seconds).
	pub t: u64,
	pub id: String,
	/// In-game nickname of the player who started the game.
	pub by: String,
	/// Planned rounds.
	pub rounds: u32,
	/// Revealed rounds.
	pub played: u32,
	pub round_secs: u64,
	pub aborted: bool,
	pub playlists: Vec<String>,
	pub players: Vec<RecordPlayer>,
	pub tracks: Vec<RecordTrack>,
}

/// Row of the all-time leaderboard.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LeaderEntry {
	/// Stable identifier derived from the player key (never the UID).
	pub id: String,
	pub name: String,
	/// Games with two or more players.
	pub games: u32,
	pub solo_games: u32,
	pub wins: u32,
	pub podiums: u32,
	pub points: u64,
	pub rounds: u32,
	pub titles: u32,
	pub artists: u32,
	pub feats: u32,
	pub best_game: u32,
	/// Points per round played (one decimal).
	pub avg_round: f64,
	/// Last game (Unix seconds).
	pub last_played: u64,
}

/// Game listed under the leaderboard.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LeaderGame {
	pub t: u64,
	pub rounds: u32,
	pub played: u32,
	pub players: usize,
	pub solo: bool,
	pub winner: Option<String>,
	pub winner_points: u32,
	pub playlists: Vec<String>,
	pub aborted: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Leaderboard {
	pub now: u64,
	pub days: u64,
	/// Games played over the period (solo games included).
	pub games: usize,
	pub entries: Vec<LeaderEntry>,
	pub recent_games: Vec<LeaderGame>,
}

pub struct Store {
	path: PathBuf,
	/// Track keys of the most recent games (avoided in the next draw), without reading the file.
	recent: Mutex<VecDeque<HashSet<String>>>,
	write: Mutex<()>,
}

impl Store {
	/// Opens the file and keeps the tracks of the last 2 games in memory.
	pub fn open(path: PathBuf) -> Self {
		crate::jsonl::make_private(&path);
		let store = Self { path, recent: Mutex::new(VecDeque::new()), write: Mutex::new(()) };
		let records = store.load();
		let mut recent = VecDeque::new();
		for r in records.iter().rev().take(RECENT_GAMES).rev() {
			recent.push_back(r.tracks.iter().map(|t| t.k.clone()).collect());
		}
		*store.recent.lock() = recent;
		store
	}

	/// Tracks of the most recent games (no file read).
	pub fn recent_keys(&self) -> HashSet<String> {
		self.recent.lock().iter().flatten().cloned().collect()
	}

	fn remember(&self, r: &GameRecord) {
		let mut recent = self.recent.lock();
		recent.push_back(r.tracks.iter().map(|t| t.k.clone()).collect());
		while recent.len() > RECENT_GAMES {
			recent.pop_front();
		}
	}

	/// Saves a game: in memory right away, to the file in the background (never a write in the
	/// loop that sends audio).
	pub fn append(self: &Arc<Self>, r: GameRecord) {
		self.remember(&r);
		let me = self.clone();
		tokio::task::spawn_blocking(move || me.write_line(&r));
	}

	/// Saves a game right away (bot shutdown).
	pub fn append_blocking(&self, r: &GameRecord) {
		self.remember(r);
		self.write_line(r);
	}

	fn write_line(&self, r: &GameRecord) {
		let _guard = self.write.lock();
		let res = (|| -> std::io::Result<()> {
			if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
				std::fs::create_dir_all(dir)?;
			}
			crate::jsonl::append(&self.path, [r])
		})();
		if let Err(e) = res {
			tracing::warn!("Could not save blind test game ({}): {}", self.path.display(), e);
		}
	}

	/// Saved games (the most recent ones), damaged lines skipped.
	pub fn load(&self) -> Vec<GameRecord> {
		crate::jsonl::load_tail(&self.path, MAX_LINES)
	}

	/// Resets the leaderboard (the old file is kept with a `.bak` suffix).
	pub fn reset(&self) -> Result<(), String> {
		let _guard = self.write.lock();
		if self.path.exists() {
			std::fs::rename(&self.path, self.path.with_extension("jsonl.bak")).map_err(|e| e.to_string())?;
		}
		self.recent.lock().clear();
		Ok(())
	}

	#[cfg(test)]
	pub fn path(&self) -> &std::path::Path {
		&self.path
	}
}

/// Public identifier of a leaderboard player: 12 hex characters of a hash of their key (the
/// UID never leaves the server).
pub fn leader_id(key: &str) -> String {
	use sha2::Digest;
	let mut h = sha2::Sha256::new();
	h.update(b"tsmb-leader:");
	h.update(key.as_bytes());
	h.finalize().iter().take(6).map(|b| format!("{:02x}", b)).collect()
}

#[derive(Default)]
struct Acc {
	name: String,
	name_t: u64,
	games: u32,
	solo_games: u32,
	wins: u32,
	podiums: u32,
	points: u64,
	rounds: u32,
	titles: u32,
	artists: u32,
	feats: u32,
	best_game: u32,
	last_played: u64,
}

/// Leaderboard over the last `days` days. Only games with two or more players count; solo
/// games are only counted separately.
pub fn leaderboard(records: &[GameRecord], now: u64, days: u64) -> Leaderboard {
	let since = now.saturating_sub(days.saturating_mul(86_400));
	let period: Vec<&GameRecord> = records.iter().filter(|r| r.t >= since).collect();
	let mut acc: HashMap<&str, Acc> = HashMap::new();
	for r in &period {
		let solo = r.players.len() < 2;
		let awards = !solo && !r.aborted && scored(r);
		for p in &r.players {
			let a = acc.entry(p.key.as_str()).or_default();
			if r.t >= a.name_t {
				a.name_t = r.t;
				a.name = p.name.clone();
			}
			a.last_played = a.last_played.max(r.t);
			if solo {
				a.solo_games += 1;
				continue;
			}
			a.games += 1;
			a.points += u64::from(p.points);
			a.rounds += p.rounds;
			a.titles += p.titles;
			a.artists += p.artists;
			a.feats += p.feats;
			a.best_game = a.best_game.max(p.points);
			// Wins and podiums: games played to the end where someone scored (otherwise every
			// player would be tied first without having found anything).
			if awards {
				if p.rank == 1 {
					a.wins += 1;
				}
				if p.rank <= 3 {
					a.podiums += 1;
				}
			}
		}
	}
	let mut entries: Vec<LeaderEntry> = acc
		.into_iter()
		.filter(|(_, a)| a.games > 0)
		.map(|(key, a)| LeaderEntry {
			id: leader_id(key),
			name: a.name,
			games: a.games,
			solo_games: a.solo_games,
			wins: a.wins,
			podiums: a.podiums,
			points: a.points,
			rounds: a.rounds,
			titles: a.titles,
			artists: a.artists,
			feats: a.feats,
			best_game: a.best_game,
			avg_round: if a.rounds == 0 { 0.0 } else { (a.points as f64 / f64::from(a.rounds) * 10.0).round() / 10.0 },
			last_played: a.last_played,
		})
		.collect();
	entries.sort_by(|a, b| {
		b.points
			.cmp(&a.points)
			.then(b.wins.cmp(&a.wins))
			.then(b.avg_round.total_cmp(&a.avg_round))
			.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
			.then_with(|| a.id.cmp(&b.id))
	});
	entries.truncate(MAX_ENTRIES);
	let recent_games = period
		.iter()
		.rev()
		.take(RECENT_LISTED)
		.map(|r| {
			let winner = if scored(r) {
				r.players.iter().min_by_key(|p| (p.rank, std::cmp::Reverse(p.points)))
			} else {
				None
			};
			LeaderGame {
				t: r.t,
				rounds: r.rounds,
				played: r.played,
				players: r.players.len(),
				solo: r.players.len() < 2,
				winner: winner.map(|p| p.name.clone()),
				winner_points: winner.map_or(0, |p| p.points),
				playlists: r.playlists.clone(),
				aborted: r.aborted,
			}
		})
		.collect();
	Leaderboard { now, days, games: period.len(), entries, recent_games }
}

/// At least one player of the game scored a point.
fn scored(r: &GameRecord) -> bool {
	r.players.iter().any(|p| p.points > 0)
}

#[cfg(test)]
mod tests {
	use std::io::Write;

	use super::*;

	fn player(key: &str, name: &str, points: u32, rank: u32) -> RecordPlayer {
		RecordPlayer { key: key.into(), name: name.into(), points, rank, rounds: 5, titles: 3, artists: 2, feats: 1 }
	}

	fn game(t: u64, aborted: bool, players: Vec<RecordPlayer>, track: &str) -> GameRecord {
		GameRecord {
			v: 1,
			t,
			id: format!("{:08x}", t),
			by: "Arthur".into(),
			rounds: 5,
			played: 5,
			round_secs: 30,
			aborted,
			playlists: vec!["Années 80".into()],
			players,
			tracks: vec![RecordTrack { k: track.into(), title: track.into(), artist: None, feats: vec![] }],
		}
	}

	fn temp_store(name: &str) -> Store {
		let dir = std::env::temp_dir().join(format!("tsmb-blind-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		Store::open(dir.join("blindtest.jsonl"))
	}

	#[test]
	fn append_load_and_broken_line() {
		let s = temp_store("load");
		s.append_blocking(&game(100, false, vec![player("uid:a", "Arthur", 300, 1)], "a|x"));
		std::fs::OpenOptions::new().append(true).open(s.path()).unwrap().write_all(b"ligne cassee \xff").unwrap();
		s.append_blocking(&game(200, false, vec![player("uid:a", "Arthur", 200, 1)], "b|x"));
		let all = s.load();
		assert_eq!(all.len(), 2, "damaged line skipped, the next one starts on a new line");
		assert_eq!(all[1].t, 200);
		// Reload: the tracks of the last 2 games are kept in memory.
		let again = Store::open(s.path().to_path_buf());
		assert_eq!(again.recent_keys(), ["a|x".to_string(), "b|x".to_string()].into_iter().collect());
	}

	#[tokio::test]
	async fn recent_keys_follow_appends() {
		let s = Arc::new(temp_store("recent"));
		assert!(s.recent_keys().is_empty());
		s.append(game(1, false, vec![], "a|x"));
		assert!(s.recent_keys().contains("a|x"), "updated at once, without waiting for the write");
		s.append(game(2, false, vec![], "b|x"));
		s.append(game(3, false, vec![], "c|x"));
		let keys = s.recent_keys();
		assert!(!keys.contains("a|x") && keys.contains("b|x") && keys.contains("c|x"), "last 2 games");
	}

	#[test]
	fn reset_keeps_backup() {
		let s = temp_store("reset");
		s.append_blocking(&game(1, false, vec![player("uid:a", "Arthur", 10, 1)], "a|x"));
		s.reset().unwrap();
		assert!(s.load().is_empty());
		assert!(s.recent_keys().is_empty());
		assert!(s.path().with_extension("jsonl.bak").exists());
	}

	#[test]
	fn matching_names_and_scores_have_a_stable_order() {
		let players = vec![player("uid:a", "Alex", 50, 1), player("uid:b", "alex", 50, 1)];
		let lb = leaderboard(&[game(100, false, players, "song")], 101, 30);
		assert_eq!(lb.entries.len(), 2);
		assert!(lb.entries[0].id < lb.entries[1].id);
		assert!(lb.entries.iter().all(|e| e.wins == 1 && e.points == 50));
	}

	#[test]
	fn leaderboard_rules() {
		let day = 86_400;
		let now = 100 * day;
		let records = vec![
			// Solo game: no leaderboard points.
			game(now - 10, false, vec![player("uid:a", "Arthur", 900, 1)], "a"),
			// Two players.
			game(now - 9, false, vec![player("uid:a", "Arthur", 300, 1), player("nom:merlin", "Merlin", 200, 2)], "b"),
			// Aborted: no win or podium, but the points count.
			game(now - 8, true, vec![player("uid:a", "Arthur le Grand", 100, 2), player("nom:merlin", "Merlin", 150, 1)], "c"),
			// Outside the period.
			game(now - 40 * day, false, vec![player("uid:a", "Arthur", 5000, 1), player("uid:z", "Zoé", 1, 2)], "d"),
			// Solo game by someone who never played with others: absent from the leaderboard.
			game(now - 7, false, vec![player("uid:s", "Solitaire", 999, 1)], "e"),
			// Nobody scored: no win, no podium, no winner shown.
			game(now - 6, false, vec![player("uid:a", "Arthur le Grand", 0, 1), player("nom:merlin", "Merlin", 0, 1)], "f"),
		];
		let lb = leaderboard(&records, now, 30);
		assert_eq!(lb.games, 5);
		assert_eq!(lb.entries.len(), 2);
		let a = &lb.entries[0];
		assert_eq!(a.name, "Arthur le Grand", "last nickname used");
		assert_eq!((a.games, a.solo_games, a.wins, a.podiums, a.points), (3, 1, 1, 1, 400));
		assert_eq!(a.best_game, 300);
		assert_eq!(a.avg_round, 26.7);
		assert_eq!(a.rounds, 15);
		assert_eq!(a.id, leader_id("uid:a"));
		assert_eq!(a.id.len(), 12);
		assert!(a.id.bytes().all(|b| b.is_ascii_hexdigit()) && !a.id.contains("uid"));
		assert_ne!(leader_id("uid:a"), leader_id("uid:b"));
		// Known answers (first 6 bytes of SHA-256("tsmb-leader:" + key)): the identifiers shown on
		// the dashboard must stay the same across versions.
		assert_eq!(leader_id("uid:abc+/="), "90fcd8780d3a");
		assert_eq!(leader_id(""), "72a87bdb5b45");
		let m = &lb.entries[1];
		assert_eq!((m.name.as_str(), m.wins, m.podiums, m.points), ("Merlin", 0, 1, 350), "win of an abandoned game not counted");
		// Recent games: most recent first, solo games flagged.
		assert_eq!(lb.recent_games.len(), 5);
		assert_eq!((lb.recent_games[0].winner.as_deref(), lb.recent_games[0].winner_points), (None, 0));
		assert!(lb.recent_games[1].solo);
		assert_eq!(lb.recent_games[1].winner.as_deref(), Some("Solitaire"));
		assert_eq!(lb.recent_games[2].winner.as_deref(), Some("Merlin"));
		assert!(lb.recent_games[2].aborted);
		assert_eq!(lb.recent_games[3].winner.as_deref(), Some("Arthur"));
		// Whole period.
		let all = leaderboard(&records, now, 3650);
		assert_eq!(all.entries[0].points, 5400);
		assert_eq!(all.entries.len(), 3);
	}
}
