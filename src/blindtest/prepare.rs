//! Prepares an excerpt ahead of time: link to play, expected answer, actual media duration and
//! a random excerpt start (neither the intro nor the ending).

use std::path::{Path, PathBuf};

use rand::RngExt;
use serde_json::Value;

use super::engine::Candidate;
use super::meta::{self, Answer};
use crate::config::ToolsConfig;
use crate::i18n::Lang;
use crate::resolve::{self, Source, TrackInfo, YtDetails};

/// Longer tracks are rejected (mixes, full albums), in seconds.
pub const MAX_DURATION: u64 = 900;
/// Margin required on top of the round and the reveal (the start and end of the track are avoided).
const MARGIN: u64 = 25;
/// Language of the preparation errors: they are only logged (debug level, the regular log never
/// reveals a track), so they stay in English like the rest of the log.
const LOG_LANG: Lang = Lang::En;

/// Excerpt ready to be decoded.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
	/// Link played (YouTube, or SoundCloud when YouTube blocks the server and the fallback is on).
	pub url: String,
	/// yt-dlp info already extracted (`--load-info-json`), when known.
	pub info_json: Option<PathBuf>,
	/// Excerpt start (s).
	pub start: u64,
	pub answer: Answer,
	/// Duration of the media actually played (s).
	pub duration: u64,
	/// Link shown at the reveal.
	pub link: Option<String>,
}

/// Info file of an excerpt.
pub fn info_json_path(dir: &Path, game: u64, slot: u64) -> PathBuf {
	dir.join(format!("blind-{:x}-{}.json", game, slot))
}

/// Deletes the leftover info files (of one game, or all of them).
pub fn clean_tmp(dir: &Path, game: Option<u64>) {
	let Ok(list) = std::fs::read_dir(dir) else { return };
	let prefix = game.map_or_else(|| "blind-".to_string(), |g| format!("blind-{:x}-", g));
	for e in list.flatten() {
		let name = e.file_name();
		let name = name.to_string_lossy();
		if name.starts_with(&prefix) && name.ends_with(".json") {
			let _ = std::fs::remove_file(e.path());
		}
	}
}

/// Duration of the media actually played: the video's, otherwise the SoundCloud result's,
/// otherwise the one saved in the playlist.
pub fn media_duration(details: Option<&YtDetails>, soundcloud: Option<u64>, info: Option<u64>) -> Option<u64> {
	details.and_then(|d| d.duration).or(soundcloud).or(info)
}

/// Checks that a duration suits an excerpt of `l` seconds (round + reveal).
pub fn usable_duration(d: Option<u64>, is_live: bool, l: u64) -> Result<u64, String> {
	if is_live {
		return Err("live stream".into());
	}
	let d = d.ok_or("unknown duration")?;
	if d > MAX_DURATION {
		return Err(format!("too long ({} s)", d));
	}
	if d < l + MARGIN {
		return Err(format!("too short ({} s)", d));
	}
	Ok(d)
}

/// `d × percent / 100`, rounded to the nearest integer.
fn percent(d: i64, percent: i64) -> i64 {
	(d * percent + 50) / 100
}

/// Excerpt start in a track of `d` seconds for `l` seconds of play: between 15 % and 70 % of
/// the track, at least 15 s after the start, and the excerpt ends at least 10 s before the end.
pub fn excerpt_start(d: u64, l: u64, rng: &mut impl RngExt) -> u64 {
	let (d, l) = (d as i64, l as i64);
	let lo = 15.max(percent(d, 15));
	let hi = percent(d, 70).min(d - l - 10);
	debug_assert!(hi >= lo, "D = {}, L = {}", d, l);
	if hi < lo {
		return lo.max(0) as u64;
	}
	rng.random_range(lo..=hi) as u64
}

/// Link and info of the media to play.
struct Media {
	url: String,
	json: Option<Value>,
	soundcloud_duration: Option<u64>,
}

/// SoundCloud search (used when YouTube blocks the server).
async fn soundcloud(tools: &ToolsConfig, query: &str, info: &TrackInfo) -> Result<Media, String> {
	let t = resolve::search_best_info(tools, "scsearch5", &resolve::soundcloud_query(query), info.duration, LOG_LANG).await?;
	let url = match t.source {
		Source::Url(u) => u,
		Source::Search { .. } => return Err("no SoundCloud result".into()),
	};
	Ok(Media { url, json: None, soundcloud_duration: t.duration })
}

/// YouTube just blocked the server: SoundCloud if the fallback is allowed, otherwise the error.
async fn after_bot_check(tools: &ToolsConfig, err: String, query: &str, info: &TrackInfo) -> Result<Media, String> {
	resolve::mark_youtube_blocked();
	if tools.soundcloud_fallback {
		soundcloud(tools, query, info).await
	} else {
		Err(err)
	}
}

async fn find_media(tools: &ToolsConfig, info: &TrackInfo) -> Result<Media, String> {
	let fallback = tools.soundcloud_fallback;
	match &info.source {
		Source::Search { query, duration, isrc } => {
			if resolve::youtube_blocked() && fallback {
				return soundcloud(tools, query, info).await;
			}
			match resolve::find_track_detailed(tools, query, *duration, isrc.as_deref(), LOG_LANG).await {
				Ok(f) => Ok(Media { url: f.url, json: f.json, soundcloud_duration: None }),
				Err(e) if resolve::is_bot_check(&e) => after_bot_check(tools, e, query, info).await,
				Err(e) => Err(e),
			}
		}
		Source::Url(u) => {
			if resolve::is_youtube_url(u) && resolve::youtube_blocked() && fallback {
				return soundcloud(tools, &info.title, info).await;
			}
			match resolve::video_details(tools, u, LOG_LANG).await {
				Ok(j) => Ok(Media { url: u.clone(), json: Some(j), soundcloud_duration: None }),
				Err(e) if resolve::is_bot_check(&e) => after_bot_check(tools, e, &info.title, info).await,
				Err(e) => {
					// Without the details, the link is still played with what the playlist knows
					// about it.
					tracing::debug!("Could not read excerpt details: {}", e);
					Ok(Media { url: u.clone(), json: None, soundcloud_duration: None })
				}
			}
		}
	}
}

/// Prepares a candidate's excerpt for a round of `round_secs` followed by `reveal_secs` of
/// reveal. The yt-dlp info file is written to `tmp_dir`.
pub async fn prepare(
	candidate: Candidate,
	tools: ToolsConfig,
	round_secs: u64,
	reveal_secs: u64,
	tmp_dir: PathBuf,
	game: u64,
	slot: u64,
) -> Result<Prepared, String> {
	let l = round_secs + reveal_secs;
	let info = &candidate.info;
	let media = find_media(&tools, info).await?;
	let details = media.json.as_ref().map(YtDetails::from_json);
	let answer = meta::answer_for(info, details.as_ref()).ok_or("unusable title")?;
	let d = media_duration(details.as_ref(), media.soundcloud_duration, info.duration);
	let d = usable_duration(d, details.as_ref().is_some_and(|x| x.is_live), l)?;
	let start = excerpt_start(d, l, &mut rand::rng());
	let info_json = match &media.json {
		Some(json) => {
			let path = info_json_path(&tmp_dir, game, slot);
			let bytes = serde_json::to_vec(json).map_err(|e| e.to_string())?;
			match tokio::fs::write(&path, bytes).await {
				Ok(()) => Some(path),
				Err(e) => {
					tracing::debug!("Could not write info file ({}): {}", path.display(), e);
					None
				}
			}
		}
		None => None,
	};
	Ok(Prepared {
		link: info.link.clone().or_else(|| Some(media.url.clone())),
		url: media.url,
		info_json,
		start,
		answer,
		duration: d,
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	fn check(d: u64, l: u64) {
		let mut rng = rand::rng();
		let (lo, hi) = (15.max((d * 15 + 50) / 100), ((d * 70 + 50) / 100).min(d - l - 10));
		for _ in 0..500 {
			let s = excerpt_start(d, l, &mut rng);
			assert!(lo <= s && s <= hi, "D = {}, L = {}: {} outside [{}, {}]", d, l, s, lo, hi);
			assert!(s + l <= d - 10, "D = {}, L = {}: the excerpt ends too close to the end", d, l);
			assert!(s >= 15);
		}
	}

	#[test]
	fn start_bounds() {
		check(13 + 25, 13);
		check(75 + 25, 75);
		check(35 + 25, 35);
		check(45, 13);
		check(900, 75);
		check(200, 35);
		check(900, 13);
		// D = 200 s, L = 35 s: start between 30 and 140 s.
		let mut rng = rand::rng();
		let all: Vec<u64> = (0..2000).map(|_| excerpt_start(200, 35, &mut rng)).collect();
		assert_eq!((*all.iter().min().unwrap(), *all.iter().max().unwrap()), (30, 140));
	}

	#[test]
	fn duration_rules() {
		assert_eq!(usable_duration(Some(60), false, 35), Ok(60));
		assert!(usable_duration(Some(59), false, 35).is_err(), "D < L + 25");
		assert_eq!(usable_duration(Some(900), false, 75), Ok(900));
		assert!(usable_duration(Some(901), false, 35).is_err());
		assert!(usable_duration(None, false, 35).is_err(), "unknown duration");
		assert!(usable_duration(Some(200), true, 35).is_err(), "live stream");
	}

	#[test]
	fn duration_choice() {
		let yt = YtDetails { duration: Some(212), ..Default::default() };
		assert_eq!(media_duration(Some(&yt), Some(180), Some(200)), Some(212), "the video first");
		let live = YtDetails { duration: None, is_live: true, ..Default::default() };
		assert_eq!(media_duration(Some(&live), None, Some(200)), Some(200));
		assert_eq!(media_duration(None, Some(180), Some(200)), Some(180), "then SoundCloud");
		assert_eq!(media_duration(None, None, Some(200)), Some(200));
		assert_eq!(media_duration(None, None, None), None);
	}

	#[test]
	fn tmp_files() {
		let dir = std::env::temp_dir().join(format!("tsmb-blind-tmp-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let a = info_json_path(&dir, 0xab, 1);
		let b = info_json_path(&dir, 0xcd, 2);
		assert_eq!(a.file_name().unwrap(), "blind-ab-1.json");
		std::fs::write(&a, "{}").unwrap();
		std::fs::write(&b, "{}").unwrap();
		std::fs::write(dir.join("autre.json"), "{}").unwrap();
		clean_tmp(&dir, Some(0xab));
		assert!(!a.exists() && b.exists());
		clean_tmp(&dir, None);
		assert!(!b.exists() && dir.join("autre.json").exists());
	}
}
