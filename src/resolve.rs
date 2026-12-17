//! Turns what the user sends (a YouTube, Spotify, SoundCloud, ... link, or a plain search)
//! into a list of tracks to put in the queue.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;

use crate::config::{Config, ToolsConfig};
use crate::i18n::Lang;
use crate::spotify;

/// What the player has to play.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum Source {
	/// A link yt-dlp can play directly.
	Url(String),
	/// A search run at playback time (tracks coming from Spotify or Apple Music).
	/// `duration` (seconds) is used to pick the right result; `isrc` (unique recording code,
	/// provided by the Spotify API) finds exactly the right version.
	Search {
		query: String,
		duration: Option<u64>,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		isrc: Option<String>,
	},
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct TrackInfo {
	pub title: String,
	pub source: Source,
	pub duration: Option<u64>,
	/// Link shown in the chat.
	pub link: Option<String>,
	/// Title and artists as provided by the source (Spotify, Apple Music), or the YouTube channel.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub meta: Option<TrackMeta>,
}

/// Track metadata, kept apart from the displayed title ("A, B - T") so that it never has to
/// be split again.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct TrackMeta {
	/// Song name alone.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub track: Option<String>,
	/// Artists in the source's order: the first one is the main artist.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub artists: Vec<String>,
	/// YouTube channel (or SoundCloud account) that published the video.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub channel: Option<String>,
}

#[derive(Debug, Default)]
pub struct Resolved {
	pub tracks: Vec<TrackInfo>,
	/// Name of the playlist or album, if it is one.
	pub collection: Option<String>,
	/// The list is incomplete: the `max_playlist` limit was reached, or the source was only partly read.
	pub truncated: bool,
}

impl Resolved {
	/// Incomplete list although the `max` limit was not reached: the source was only partly
	/// read (error while reading, limited public page, ...).
	pub fn read_in_part(&self, max: usize) -> bool {
		self.truncated && self.tracks.len() < max
	}
}

/// Tracks for what the user sent (link or search). Errors are written in `l`; those coming from
/// yt-dlp keep its own (English) message, which `is_bot_check` reads.
pub async fn resolve(input: &str, cfg: &Config, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	resolve_with(input, cfg, http, false, l).await
}

/// Like `resolve`, for tracks about to be queued: the stream info extracted on the way is kept
/// for their playback (`info_cache`).
pub async fn resolve_to_play(input: &str, cfg: &Config, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	resolve_with(input, cfg, http, true, l).await
}

async fn resolve_with(input: &str, cfg: &Config, http: &reqwest::Client, keep_info: bool, l: Lang) -> Result<Resolved, String> {
	let input = input.trim();
	if input.is_empty() {
		return Err(tr!(l, en: "enter a link or search terms.", fr: "donne un lien ou une recherche.").into());
	}

	if let Some(link) = crate::apple::parse_link(input) {
		return crate::apple::resolve(&link, cfg, http, l).await;
	}
	if let Some(link) = spotify::parse_link(input) {
		return spotify::resolve(&link, cfg, http, l).await;
	}
	if spotify::is_short_link(input) {
		let link = spotify::expand_short_link(input, http, l).await?;
		return spotify::resolve(&link, cfg, http, l).await;
	}

	let tools = cfg.resolved_tools();
	if is_url(input) {
		let no_playlist = is_youtube_video_in_list(input);
		return match ytdlp_json(&tools, input, no_playlist, cfg.bot.max_playlist, l).await {
			Ok(json) => {
				let res = parse_ytdlp(&json, input, cfg.bot.max_playlist);
				// A single video: its playback starts from this extraction (no second one).
				if let (true, [track]) = (keep_info, res.tracks.as_slice()) {
					crate::info_cache::save(&crate::info_cache::track_key(&track.source), &json, &tools);
				}
				Ok(res)
			}
			// YouTube rejects this server: with the SoundCloud fallback, only fetch the title
			// (oEmbed) and playback will go through SoundCloud.
			Err(e) if is_bot_check(&e) && is_youtube_url(input) => {
				mark_youtube_blocked();
				if cfg.tools.soundcloud_fallback {
					youtube_oembed(input, http, l).await.map_err(|e2| format!("{} ({})", e, e2))
				} else {
					Err(e)
				}
			}
			Err(e) => Err(e),
		};
	}

	// Text search: YouTube Music first (official version of the track), then the first YouTube
	// result (or SoundCloud if YouTube rejects the server).
	let fallback = cfg.tools.soundcloud_fallback;
	if tools.youtube_music && !(fallback && youtube_blocked()) {
		match youtube_music_best(&tools, input, None, l).await {
			Ok(Some((m, details))) => {
				if keep_info {
					crate::info_cache::save(&m.url, &details, &tools);
				}
				let track = TrackInfo {
					title: m.title,
					source: Source::Url(m.url.clone()),
					duration: m.duration,
					link: Some(m.url),
					meta: None,
				};
				return Ok(Resolved { tracks: vec![track], ..Default::default() });
			}
			Ok(None) => {}
			Err(e) if is_bot_check(&e) => {
				mark_youtube_blocked();
				if !fallback {
					return Err(e);
				}
			}
			Err(e) => tracing::debug!("YouTube Music: {}; searching YouTube instead", e),
		}
	}
	let json = if fallback && youtube_blocked() {
		ytdlp_json(&tools, &format!("scsearch1:{}", input), false, 1, l).await?
	} else {
		match ytdlp_json(&tools, &format!("ytsearch1:{}", input), false, 1, l).await {
			Ok(j) => j,
			Err(e) if is_bot_check(&e) => {
				mark_youtube_blocked();
				if !fallback {
					return Err(e);
				}
				ytdlp_json(&tools, &format!("scsearch1:{}", input), false, 1, l).await?
			}
			Err(e) => return Err(e),
		}
	};
	let res = parse_ytdlp(&json, input, 1);
	if res.tracks.is_empty() {
		return Err(no_result(input, l));
	}
	Ok(Resolved { tracks: res.tracks, collection: None, truncated: false })
}

/// "no results for ..." in `l`.
fn no_result(query: &str, l: Lang) -> String {
	tr!(l, en: format!("no results for \"{}\".", query), fr: format!("aucun résultat pour « {} ».", query))
}

/// yt-dlp could not be started.
fn launch_error(tools: &ToolsConfig, e: &std::io::Error, l: Lang) -> String {
	tr!(l,
		en: format!("could not start yt-dlp ({}): {}", tools.ytdlp, e),
		fr: format!("impossible de lancer yt-dlp ({}) : {}", tools.ytdlp, e),
	)
}

fn timeout_error(l: Lang) -> String {
	tr!(l, en: "yt-dlp is not answering (timed out).", fr: "yt-dlp ne répond pas (délai dépassé).").to_string()
}

fn wait_error(e: &std::io::Error, l: Lang) -> String {
	tr!(l, en: format!("yt-dlp error: {}", e), fr: format!("erreur yt-dlp : {}", e))
}

pub fn is_url(s: &str) -> bool {
	let l = s.to_ascii_lowercase();
	(l.starts_with("http://") || l.starts_with("https://")) && !s.contains(char::is_whitespace)
}

/// `watch?v=...&list=...`: the user wants the video, not the whole playlist or mix.
fn is_youtube_video_in_list(url: &str) -> bool {
	let l = url.to_ascii_lowercase();
	let youtube = l.contains("youtube.com/") || l.contains("youtu.be/");
	youtube && l.contains("list=") && !l.contains("/playlist")
}

pub(crate) fn base_args(tools: &ToolsConfig) -> Vec<String> {
	// No yt-dlp configuration file is read (neither ~/yt-dlp.conf nor the one in the current
	// directory): only the options given here count. Otherwise a file written by yt-dlp itself
	// (the cookies file) could be read back as configuration.
	let mut args = vec!["--ignore-config".to_string()];
	if !tools.proxy.trim().is_empty() {
		args.push("--proxy".to_string());
		args.push(tools.proxy.trim().to_string());
	}
	if !tools.cookies_file.is_empty() {
		args.push("--cookies".to_string());
		args.push(tools.cookies_file.clone());
	}
	args.extend(tools.ytdlp_args.iter().cloned());
	args
}

/// yt-dlp arguments to stream the audio of a link to standard output.
pub fn stream_args(tools: &ToolsConfig, url: &str) -> Vec<String> {
	let mut args = base_args(tools);
	args.extend(
		["--no-playlist", "--no-progress", "--quiet", "--no-warnings", "--no-part", "-f", "bestaudio/best", "-o", "-", "--"]
			.iter()
			.map(|s| s.to_string()),
	);
	args.push(url.to_string());
	args
}

/// yt-dlp arguments to stream audio to standard output from an already extracted info file
/// (`-J`): the page is not extracted a second time.
pub fn info_json_stream_args(tools: &ToolsConfig, info_json: &std::path::Path) -> Vec<String> {
	let mut args = base_args(tools);
	args.push("--load-info-json".into());
	args.push(info_json.to_string_lossy().into_owned());
	args.extend(
		["--no-progress", "--quiet", "--no-warnings", "--no-part", "-f", "bestaudio/best", "-o", "-"]
			.iter()
			.map(|s| s.to_string()),
	);
	args
}

/// Direct (HTTP) link to a page's audio stream, so that ffmpeg can seek in it itself (`-ss`).
pub async fn direct_url(tools: &ToolsConfig, url: &str, l: Lang) -> Result<String, String> {
	let mut args = base_args(tools);
	args.extend(["--no-playlist", "--no-warnings", "-g", "-f", "bestaudio/best", "--"].iter().map(|s| s.to_string()));
	args.push(url.to_string());
	run_direct_url(tools, &args, l).await
}

/// Same as `direct_url`, from an already extracted info file: no request to the site.
pub async fn direct_url_from_info(tools: &ToolsConfig, info_json: &std::path::Path, l: Lang) -> Result<String, String> {
	run_direct_url(tools, &direct_url_info_args(tools, info_json), l).await
}

fn direct_url_info_args(tools: &ToolsConfig, info_json: &std::path::Path) -> Vec<String> {
	let mut args = base_args(tools);
	args.push("--load-info-json".into());
	args.push(info_json.to_string_lossy().into_owned());
	args.extend(["--no-warnings", "-g", "-f", "bestaudio/best"].iter().map(|s| s.to_string()));
	args
}

async fn run_direct_url(tools: &ToolsConfig, args: &[String], l: Lang) -> Result<String, String> {
	let child = Command::new(&tools.ytdlp)
		.args(args)
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.spawn()
		.map_err(|e| launch_error(tools, &e, l))?;
	let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
		.await
		.map_err(|_| timeout_error(l))?
		.map_err(|e| wait_error(&e, l))?;
	if !out.status.success() {
		return Err(ytdlp_error(&String::from_utf8_lossy(&out.stderr), l));
	}
	String::from_utf8_lossy(&out.stdout)
		.lines()
		.map(str::trim)
		.find(|line| line.starts_with("http"))
		.map(str::to_string)
		.ok_or_else(|| tr!(l, en: "yt-dlp returned no direct link.", fr: "aucun lien direct renvoyé par yt-dlp.").to_string())
}

async fn ytdlp_json(tools: &ToolsConfig, target: &str, no_playlist: bool, max: usize, l: Lang) -> Result<Value, String> {
	let mut args = base_args(tools);
	args.extend(["-J", "--flat-playlist", "--no-warnings", "--playlist-end"].iter().map(|s| s.to_string()));
	args.push(max.to_string());
	if no_playlist {
		args.push("--no-playlist".into());
	}
	args.push("--".into());
	args.push(target.to_string());

	let child = Command::new(&tools.ytdlp)
		.args(&args)
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.spawn()
		.map_err(|e| launch_error(tools, &e, l))?;

	let out = tokio::time::timeout(Duration::from_secs(90), child.wait_with_output())
		.await
		.map_err(|_| timeout_error(l))?
		.map_err(|e| wait_error(&e, l))?;

	if !out.status.success() {
		return Err(ytdlp_error(&String::from_utf8_lossy(&out.stderr), l));
	}
	serde_json::from_slice(&out.stdout)
		.map_err(|e| tr!(l, en: format!("unreadable yt-dlp answer: {}", e), fr: format!("réponse yt-dlp illisible : {}", e)))
}

/// Extracts a readable error message from yt-dlp's standard error: yt-dlp's own line (kept as
/// is, so `is_bot_check` still recognises it) followed by a hint in `l`.
pub fn ytdlp_error(stderr: &str, l: Lang) -> String {
	let line = stderr
		.lines()
		.rev()
		.find(|line| line.contains("ERROR"))
		.or_else(|| stderr.lines().rev().find(|line| !line.trim().is_empty()))
		.unwrap_or(tr!(l, en: "unknown error", fr: "erreur inconnue"))
		.trim();
	let line = line.strip_prefix("ERROR:").unwrap_or(line).trim();
	// The technical "(caused by ...)" detail does not help the user.
	let line = line.split(" (caused by").next().unwrap_or(line).trim();
	let lower = line.to_lowercase();
	let hint = if lower.contains("sign in to confirm") || lower.contains("not a bot") {
		tr!(l,
			en: " (YouTube blocks the server's IP address: see \"YouTube blocks the bot\" in the README)",
			fr: " (YouTube bloque l'adresse IP du serveur : voir « YouTube refuse ce serveur » dans le README)",
		)
	} else if lower.contains("unsupported url") {
		tr!(l, en: " (site not supported)", fr: " (site non pris en charge)")
	} else if lower.contains("private video") || lower.contains("video unavailable") {
		tr!(l, en: " (private or unavailable video)", fr: " (vidéo privée ou indisponible)")
	} else {
		""
	};
	format!("{}{}", crate::text::truncate(line, 300), hint)
}

fn parse_ytdlp(json: &Value, original: &str, max: usize) -> Resolved {
	let is_playlist =
		json.get("_type").and_then(Value::as_str) == Some("playlist") || json.get("entries").is_some_and(Value::is_array);

	if !is_playlist {
		let link =
			json.get("webpage_url").or_else(|| json.get("original_url")).and_then(Value::as_str).unwrap_or(original).to_string();
		let title = str_field(json, "title").unwrap_or_else(|| link.clone());
		let duration = duration_field(json);
		return Resolved {
			tracks: vec![TrackInfo {
				title,
				source: Source::Url(link.clone()),
				duration,
				link: Some(link),
				meta: channel_meta(json),
			}],
			collection: None,
			truncated: false,
		};
	}

	let entries = json.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
	let total = json.get("playlist_count").and_then(Value::as_u64).map(|n| n as usize).unwrap_or(entries.len());
	let mut tracks = Vec::new();
	for e in &entries {
		if tracks.len() >= max {
			break;
		}
		if let Some(t) = parse_entry(e) {
			tracks.push(t);
		}
	}
	Resolved { truncated: total > tracks.len() && tracks.len() >= max, collection: str_field(json, "title"), tracks }
}

fn parse_entry(e: &Value) -> Option<TrackInfo> {
	let title = str_field(e, "title");
	if let Some(t) = &title {
		// Unusable entries of YouTube playlists.
		if t == "[Private video]" || t == "[Deleted video]" {
			return None;
		}
	}
	let url = e
		.get("url")
		.and_then(Value::as_str)
		.filter(|u| is_url(u))
		.map(str::to_string)
		.or_else(|| e.get("webpage_url").and_then(Value::as_str).filter(|u| is_url(u)).map(str::to_string))
		.or_else(|| {
			let ie = e.get("ie_key").and_then(Value::as_str).unwrap_or("");
			let id = e.get("id").and_then(Value::as_str)?;
			ie.starts_with("Youtube").then(|| format!("https://www.youtube.com/watch?v={}", id))
		})?;
	Some(TrackInfo {
		title: title.unwrap_or_else(|| url.clone()),
		duration: duration_field(e),
		source: Source::Url(url.clone()),
		link: Some(url),
		meta: channel_meta(e),
	})
}

/// Channel that published a video (used to guess the artist when the title does not give it).
fn channel_meta(e: &Value) -> Option<TrackMeta> {
	let channel = str_field(e, "channel").or_else(|| str_field(e, "uploader"))?;
	Some(TrackMeta { channel: Some(channel), ..Default::default() })
}

fn str_field(v: &Value, key: &str) -> Option<String> {
	v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn duration_field(v: &Value) -> Option<u64> {
	if v.get("is_live").and_then(Value::as_bool) == Some(true) {
		return None;
	}
	v.get("duration").and_then(Value::as_f64).filter(|d| *d > 0.0).map(|d| d.round() as u64)
}

/// Searches YouTube for a track and picks the result whose duration matches best
/// (useful for Spotify tracks: avoids music videos with an intro, 10-hour versions, etc.).
/// `prefix`: `ytsearch5` (YouTube) or `scsearch5` (SoundCloud).
pub async fn search_best(
	tools: &ToolsConfig,
	prefix: &str,
	query: &str,
	expected: Option<u64>,
	l: Lang,
) -> Result<String, String> {
	let t = search_best_info(tools, prefix, query, expected, l).await?;
	match t.source {
		Source::Url(u) => Ok(u),
		Source::Search { .. } => Err(no_result(query, l)),
	}
}

/// Like `search_best`, but returns the whole chosen result (duration included).
pub async fn search_best_info(
	tools: &ToolsConfig,
	prefix: &str,
	query: &str,
	expected: Option<u64>,
	l: Lang,
) -> Result<TrackInfo, String> {
	let json = ytdlp_json(tools, &format!("{}:{}", prefix, query), false, 5, l).await?;
	let mut res = parse_ytdlp(&json, query, 5);
	if prefix.starts_with("sc") {
		// 30-second previews of tracks reserved for SoundCloud Go+ subscribers: skip them.
		res.tracks.retain(|t| t.duration.is_none_or(|d| d > 31));
	}
	res.tracks.retain(|t| matches!(t.source, Source::Url(_)));
	pick_best(&res.tracks, expected).cloned().ok_or_else(|| no_result(query, l))
}

/// Detailed information about a video (`yt-dlp -J`), used to find the exact title and the
/// artists of a song.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtDetails {
	pub title: Option<String>,
	/// Song name (YouTube Music videos and music videos recognised by YouTube).
	pub track: Option<String>,
	/// Separate artists, the main one first.
	pub artists: Vec<String>,
	/// Artists joined in one string, when the array is missing.
	pub artist: Option<String>,
	pub channel: Option<String>,
	pub uploader: Option<String>,
	/// Channel verified by YouTube.
	pub channel_is_verified: bool,
	/// Duration in seconds (unknown for a live stream).
	pub duration: Option<u64>,
	pub is_live: bool,
}

impl YtDetails {
	pub fn from_json(v: &Value) -> Self {
		let artists = v
			.get("artists")
			.and_then(Value::as_array)
			.map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect())
			.unwrap_or_default();
		Self {
			title: str_field(v, "title"),
			track: str_field(v, "track"),
			artists,
			artist: str_field(v, "artist"),
			channel: str_field(v, "channel"),
			uploader: str_field(v, "uploader"),
			channel_is_verified: v.get("channel_is_verified").and_then(Value::as_bool).unwrap_or(false),
			duration: duration_field(v),
			is_live: v.get("is_live").and_then(Value::as_bool).unwrap_or(false),
		}
	}
}

/// Detailed extraction of a single video.
pub async fn video_details(tools: &ToolsConfig, url: &str, l: Lang) -> Result<Value, String> {
	ytdlp_json(tools, url, true, 1, l).await
}

/// "Songs" tab of the YouTube Music search (`sp` parameter understood by yt-dlp).
const YTM_SONGS: &str = "EgWKAQIIAWoKEAoQAxAEEAkQBQ==";
/// Maximum number of YouTube Music candidates examined per search.
const YTM_CANDIDATES: usize = 3;

/// Track found on YouTube Music.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicMatch {
	pub url: String,
	/// "Artist(s) - Title".
	pub title: String,
	pub duration: Option<u64>,
	pub details: YtDetails,
}

fn ytm_search_url(query: &str) -> String {
	reqwest::Url::parse_with_params("https://music.youtube.com/search", &[("q", query), ("sp", YTM_SONGS)])
		.map(String::from)
		.unwrap_or_default()
}

/// Compatible durations: within 7 s, or within 4 % for long tracks.
fn duration_matches(found: Option<u64>, expected: u64) -> bool {
	found.is_some_and(|d| d.abs_diff(expected) <= (expected * 4 / 100).max(7))
}

/// Information about a YouTube Music track read in detail (`yt-dlp -J` on the video).
fn music_match(json: &Value, url: &str) -> MusicMatch {
	let details = YtDetails::from_json(json);
	let artists = Some(details.artists.join(", ")).filter(|s| !s.is_empty()).or_else(|| details.artist.clone());
	let title = match (artists, details.track.clone()) {
		(Some(a), Some(t)) => format!("{} - {}", a, t),
		(_, t) => t.or_else(|| details.title.clone()).unwrap_or_else(|| url.to_string()),
	};
	MusicMatch { url: url.to_string(), title, duration: details.duration, details }
}

/// Searches YouTube Music songs for `query` (official album versions, no music videos or
/// covers). Search results give neither the artist nor the duration, so the first candidates
/// are read in detail and the first one whose duration matches `expected` is kept. Without an
/// expected duration, the first result is kept. `Ok(None)`: nothing suitable.
/// The result comes with the detailed JSON of the chosen video.
pub async fn youtube_music_best(
	tools: &ToolsConfig,
	query: &str,
	expected: Option<u64>,
	l: Lang,
) -> Result<Option<(MusicMatch, Value)>, String> {
	let json = ytdlp_json(tools, &ytm_search_url(query), false, YTM_CANDIDATES, l).await?;
	let urls: Vec<String> = json
		.get("entries")
		.and_then(Value::as_array)
		.map(|entries| {
			entries.iter().filter_map(|e| str_field(e, "url")).filter(|u| u.contains("watch?v=")).take(YTM_CANDIDATES).collect()
		})
		.unwrap_or_default();
	for url in urls {
		let details = match ytdlp_json(tools, &url, true, 1, l).await {
			Ok(d) => d,
			Err(e) if is_bot_check(&e) => return Err(e),
			Err(e) => {
				tracing::debug!("YouTube Music: {} is unreadable ({})", url, e);
				continue;
			}
		};
		let m = music_match(&details, &url);
		match expected {
			Some(exp) if !duration_matches(m.duration, exp) => continue,
			_ => return Ok(Some((m, details))),
		}
	}
	Ok(None)
}

/// Link to play for a track coming from Spotify or Apple Music: YouTube Music first (by ISRC
/// code when known, then by "artist - title"), otherwise the best YouTube video. The details
/// already read on YouTube Music are kept for playback (`info_cache`).
pub async fn find_track(
	tools: &ToolsConfig,
	query: &str,
	expected: Option<u64>,
	isrc: Option<&str>,
	l: Lang,
) -> Result<String, String> {
	let found = find_track_inner(tools, query, expected, isrc, false, l).await?;
	if let Some(json) = &found.json {
		crate::info_cache::save(&found.url, json, tools);
	}
	Ok(found.url)
}

/// Link found for a track, with the detailed JSON of the video when known.
#[derive(Debug, Clone)]
pub struct Found {
	pub url: String,
	pub json: Option<Value>,
}

/// Like `find_track`, keeping the detailed information of the chosen video: the data already
/// read through YouTube Music, otherwise an extraction of the video chosen by the YouTube search
/// (if it fails, the link is still returned).
pub async fn find_track_detailed(
	tools: &ToolsConfig,
	query: &str,
	expected: Option<u64>,
	isrc: Option<&str>,
	l: Lang,
) -> Result<Found, String> {
	find_track_inner(tools, query, expected, isrc, true, l).await
}

async fn find_track_inner(
	tools: &ToolsConfig,
	query: &str,
	expected: Option<u64>,
	isrc: Option<&str>,
	details: bool,
	l: Lang,
) -> Result<Found, String> {
	if tools.youtube_music {
		for q in isrc.into_iter().chain(std::iter::once(query)) {
			match youtube_music_best(tools, q, expected, l).await {
				Ok(Some((m, json))) => return Ok(Found { url: m.url, json: Some(json) }),
				Ok(None) => {}
				Err(e) if is_bot_check(&e) => return Err(e),
				Err(e) => tracing::debug!("YouTube Music: {}; searching YouTube instead", e),
			}
		}
	}
	let url = search_best(tools, "ytsearch5", query, expected, l).await?;
	let json = if details {
		match video_details(tools, &url, l).await {
			Ok(j) => Some(j),
			Err(e) => {
				tracing::debug!("Details of {} are unreadable: {}", url, e);
				None
			}
		}
	} else {
		None
	};
	Ok(Found { url, json })
}

pub fn is_youtube_url(url: &str) -> bool {
	let l = url.to_ascii_lowercase();
	l.contains("youtube.com/") || l.contains("youtu.be/") || l.contains("youtube-nocookie.com/")
}

/// YouTube message when it rejects the server's IP address ("Sign in to confirm you're not a bot").
pub fn is_bot_check(msg: &str) -> bool {
	let l = msg.to_lowercase();
	l.contains("not a bot") || l.contains("sign in to confirm")
}

/// After YouTube rejects the server, SoundCloud is used directly for a while.
const YOUTUBE_BLOCK_SECS: u64 = 30 * 60;
static YOUTUBE_BLOCKED_UNTIL: AtomicU64 = AtomicU64::new(0);
/// A "YouTube rejects this server" message is pending for the chat.
static BLOCK_ANNOUNCE: AtomicBool = AtomicBool::new(false);

/// Returns `true` (only once) if the YouTube block has to be announced in the chat.
pub fn take_block_announcement() -> bool {
	BLOCK_ANNOUNCE.swap(false, Ordering::Relaxed)
}

fn now_secs() -> u64 {
	std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn youtube_blocked() -> bool {
	YOUTUBE_BLOCKED_UNTIL.load(Ordering::Relaxed) > now_secs()
}

/// Forgets a YouTube block (after a change of proxy, cookies or yt-dlp options).
pub fn clear_youtube_block() {
	YOUTUBE_BLOCKED_UNTIL.store(0, Ordering::Relaxed);
	BLOCK_ANNOUNCE.store(false, Ordering::Relaxed);
}

/// Returns `true` if YouTube was not already marked as blocked.
pub fn mark_youtube_blocked() -> bool {
	let was_blocked = youtube_blocked();
	YOUTUBE_BLOCKED_UNTIL.store(now_secs() + YOUTUBE_BLOCK_SECS, Ordering::Relaxed);
	if !was_blocked {
		BLOCK_ANNOUNCE.store(true, Ordering::Relaxed);
		tracing::warn!("YouTube rejects this server: falling back to SoundCloud for {} min", YOUTUBE_BLOCK_SECS / 60);
	}
	!was_blocked
}

/// SoundCloud search: first artist + title, without "(Clip officiel)", "feat. ...", etc.
pub fn soundcloud_query(q: &str) -> String {
	let (artist, title) = match q.split_once(" - ") {
		Some((a, t)) => (a.split(',').next().unwrap_or(a).trim().to_string(), t.to_string()),
		None => (String::new(), q.to_string()),
	};
	let mut clean = String::new();
	let mut depth = 0i32;
	for c in title.chars() {
		match c {
			'(' | '[' => depth += 1,
			')' | ']' => depth = (depth - 1).max(0),
			_ if depth == 0 => clean.push(c),
			_ => {}
		}
	}
	let lower = clean.to_lowercase();
	for cut in [" feat.", " ft.", " feat ", " ft ", " | "] {
		if let Some(pos) = lower.find(cut) {
			clean.truncate(pos);
			break;
		}
	}
	let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
	if artist.is_empty() {
		clean
	} else {
		format!("{} {}", artist, clean)
	}
}

/// Title of a YouTube video fetched without the player (works even when the server is blocked).
async fn youtube_oembed(url: &str, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	let v: Value = http
		.get("https://www.youtube.com/oembed")
		.query(&[("url", url), ("format", "json")])
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| {
			let e = crate::text::error_chain(&e);
			tr!(l, en: format!("YouTube title not found: {}", e), fr: format!("titre YouTube introuvable : {}", e))
		})?
		.json()
		.await
		.map_err(|e| {
			let e = crate::text::error_chain(&e.without_url());
			tr!(l, en: format!("unreadable YouTube title: {}", e), fr: format!("titre YouTube illisible : {}", e))
		})?;
	let mut title = str_field(&v, "title").ok_or(tr!(l, en: "YouTube title missing", fr: "titre YouTube absent"))?;
	// The title often lacks the artist: prepend the channel name.
	if let Some(author) = str_field(&v, "author_name") {
		let author = author.trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string();
		if !author.is_empty() && !title.contains(" - ") && !title.to_lowercase().contains(&author.to_lowercase()) {
			title = format!("{} - {}", author, title);
		}
	}
	Ok(Resolved {
		tracks: vec![TrackInfo {
			title,
			source: Source::Url(url.to_string()),
			duration: None,
			link: Some(url.to_string()),
			meta: None,
		}],
		collection: None,
		truncated: false,
	})
}

fn pick_best(tracks: &[TrackInfo], expected: Option<u64>) -> Option<&TrackInfo> {
	let first = tracks.first()?;
	let Some(expected) = expected else { return Some(first) };
	let diff = |t: &TrackInfo| t.duration.map(|d| d.abs_diff(expected));
	// The most relevant result whose duration is close (within 10 s)...
	if let Some(t) = tracks.iter().find(|t| diff(t).is_some_and(|d| d <= 10)) {
		return Some(t);
	}
	// ... otherwise the closest one if still reasonable (within 60 s), otherwise the first result.
	tracks
		.iter()
		.filter_map(|t| diff(t).map(|d| (d, t)))
		.min_by_key(|(d, _)| *d)
		.filter(|(d, _)| *d <= 60)
		.map(|(_, t)| t)
		.or(Some(first))
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn youtube_music_helpers() {
		let u = ytm_search_url("Daft Punk - One More Time & co");
		assert!(u.starts_with("https://music.youtube.com/search?q=Daft+Punk+-+One+More+Time+%26+co&sp="), "{}", u);
		assert!(duration_matches(Some(320), 320));
		assert!(duration_matches(Some(326), 320));
		assert!(!duration_matches(Some(340), 320));
		assert!(duration_matches(Some(1230), 1200), "4 % on long tracks");
		assert!(!duration_matches(None, 200));
		let full = json!({"title": "One More Time", "track": "One More Time", "artists": ["Daft Punk"], "duration": 321.0});
		let m = music_match(&full, "https://music.youtube.com/watch?v=x");
		assert_eq!(m.title, "Daft Punk - One More Time");
		assert_eq!(m.duration, Some(321));
		let bare = json!({"title": "Titre seul"});
		assert_eq!(music_match(&bare, "u").title, "Titre seul");
		// Old saved format (without isrc) is still readable.
		let s: Source = serde_json::from_str(r#"{"Search":{"query":"A - B","duration":200}}"#).unwrap();
		assert_eq!(s, Source::Search { query: "A - B".into(), duration: Some(200), isrc: None });
		assert!(!serde_json::to_string(&s).unwrap().contains("isrc"));
	}

	#[test]
	fn video_details() {
		let v = json!({
			"title": "Rema, Selena Gomez - Calm Down (Official Video)", "track": "Calm Down",
			"artists": ["Rema", " ", "Selena Gomez"], "artist": "Rema, Selena Gomez", "channel": "Rema",
			"uploader": "RemaVEVO", "channel_is_verified": true, "duration": 239.6
		});
		let d = YtDetails::from_json(&v);
		assert_eq!(d.track.as_deref(), Some("Calm Down"));
		assert_eq!(d.artists, ["Rema", "Selena Gomez"]);
		assert_eq!(d.artist.as_deref(), Some("Rema, Selena Gomez"));
		assert_eq!((d.channel.as_deref(), d.uploader.as_deref()), (Some("Rema"), Some("RemaVEVO")));
		assert!(d.channel_is_verified && !d.is_live);
		assert_eq!(d.duration, Some(240));
		let live = YtDetails::from_json(&json!({"title": "Direct", "is_live": true, "duration": 100}));
		assert!(live.is_live);
		assert_eq!(live.duration, None);
		assert_eq!(YtDetails::from_json(&json!({})), YtDetails::default());
		let m = music_match(&v, "u");
		assert_eq!(m.title, "Rema, Selena Gomez - Calm Down");
		assert_eq!(m.details, d);
	}

	#[test]
	fn track_meta() {
		// Channel kept for videos (single track or playlist).
		let j = json!({"id": "x", "title": "Papaoutai", "channel": "StromaeVEVO", "webpage_url": "https://youtu.be/x"});
		let meta = parse_ytdlp(&j, "x", 1).tracks[0].meta.clone().unwrap();
		assert_eq!(meta, TrackMeta { channel: Some("StromaeVEVO".into()), ..Default::default() });
		let e = json!({"url": "https://www.youtube.com/watch?v=a", "title": "T", "uploader": "Chaîne"});
		assert_eq!(parse_entry(&e).unwrap().meta.unwrap().channel.as_deref(), Some("Chaîne"));
		let e = json!({"url": "https://www.youtube.com/watch?v=a", "title": "T"});
		assert_eq!(parse_entry(&e).unwrap().meta, None);
		// Empty fields are not written; old files without `meta` are read back as is.
		let t = TrackInfo {
			title: "A - T".into(),
			source: Source::Url("u".into()),
			duration: None,
			link: None,
			meta: Some(TrackMeta { track: Some("T".into()), ..Default::default() }),
		};
		let s = serde_json::to_string(&t).unwrap();
		assert!(s.contains(r#""meta":{"track":"T"}"#), "{}", s);
		assert_eq!(serde_json::from_str::<TrackInfo>(&s).unwrap(), t);
		let old: TrackInfo = serde_json::from_str(r#"{"title":"T","source":{"Url":"u"},"duration":null,"link":null}"#).unwrap();
		assert_eq!(old.meta, None);
	}

	#[test]
	fn video_in_list() {
		assert!(is_youtube_video_in_list("https://www.youtube.com/watch?v=abc&list=RDabc"));
		assert!(!is_youtube_video_in_list("https://www.youtube.com/playlist?list=PL123"));
		assert!(!is_youtube_video_in_list("https://www.youtube.com/watch?v=abc"));
	}

	#[test]
	fn playlist_parsing() {
		let j = json!({
			"_type": "playlist", "title": "Ma playlist", "playlist_count": 3,
			"entries": [
				{"_type": "url", "ie_key": "Youtube", "id": "aaaaaaaaaaa", "url": "https://www.youtube.com/watch?v=aaaaaaaaaaa", "title": "Un", "duration": 200.0},
				{"_type": "url", "ie_key": "Youtube", "id": "bbbbbbbbbbb", "url": "bbbbbbbbbbb", "title": "[Private video]"},
				{"_type": "url", "ie_key": "Youtube", "id": "ccccccccccc", "url": "ccccccccccc", "title": "Trois"}
			]
		});
		let r = parse_ytdlp(&j, "x", 10);
		assert_eq!(r.collection.as_deref(), Some("Ma playlist"));
		assert_eq!(r.tracks.len(), 2);
		assert_eq!(r.tracks[0].duration, Some(200));
		match &r.tracks[1].source {
			Source::Url(u) => assert_eq!(u, "https://www.youtube.com/watch?v=ccccccccccc"),
			_ => panic!(),
		}
		assert!(!r.truncated);
		let r = parse_ytdlp(&j, "x", 1);
		assert!(r.truncated);
	}

	#[test]
	fn single_video() {
		let j = json!({"id": "x", "title": "Titre", "duration": 61.4, "webpage_url": "https://youtu.be/x"});
		let r = parse_ytdlp(&j, "orig", 10);
		assert_eq!(r.tracks.len(), 1);
		assert_eq!(r.tracks[0].title, "Titre");
		assert_eq!(r.tracks[0].duration, Some(61));
	}

	#[test]
	fn best_pick() {
		let t = |d: Option<u64>, u: &str| TrackInfo {
			title: u.into(),
			source: Source::Url(u.into()),
			duration: d,
			link: None,
			meta: None,
		};
		let list = vec![t(Some(400), "clip"), t(Some(215), "audio"), t(Some(36000), "10h")];
		assert_eq!(pick_best(&list, Some(212)).unwrap().title, "audio");
		assert_eq!(pick_best(&list, None).unwrap().title, "clip");
		assert_eq!(pick_best(&list, Some(5)).unwrap().title, "clip");
	}

	#[test]
	fn info_json_args() {
		let tools = ToolsConfig::default();
		let args = info_json_stream_args(&tools, std::path::Path::new("data/tmp/blind-1-2.json"));
		let i = args.iter().position(|a| a == "--load-info-json").unwrap();
		assert_eq!(args[i + 1], "data/tmp/blind-1-2.json");
		assert_eq!(&args[args.len() - 2..], ["-o", "-"]);
		assert!(args.contains(&"--ignore-config".to_string()));
		assert!(!args.contains(&"--".to_string()));
		// Direct link for seeking, from the same file: same options, same format.
		let tools = ToolsConfig { proxy: "socks5://127.0.0.1:1080".into(), ..ToolsConfig::default() };
		let args = direct_url_info_args(&tools, std::path::Path::new("data/tmp/info-1.json"));
		let i = args.iter().position(|a| a == "--load-info-json").unwrap();
		assert_eq!(args[i + 1], "data/tmp/info-1.json");
		assert_eq!(&args[args.len() - 3..], ["-g", "-f", "bestaudio/best"]);
		assert!(args.contains(&"--ignore-config".to_string()) && args.contains(&"--proxy".to_string()));
	}

	#[test]
	fn soundcloud_queries() {
		assert_eq!(soundcloud_query("Niska, litleboy lsbeats767, Miimii KDS - Allo Doudou"), "Niska Allo Doudou");
		assert_eq!(soundcloud_query("Niska - Allo Doudou (Clip officiel)"), "Niska Allo Doudou");
		assert_eq!(soundcloud_query("Daft Punk - Get Lucky (Official Video) feat. Pharrell Williams"), "Daft Punk Get Lucky");
		assert_eq!(soundcloud_query("stromae alors on danse"), "stromae alors on danse");
	}

	#[test]
	fn bot_check_detection() {
		assert!(is_bot_check("[youtube] D1y_ZRl8PBc: Sign in to confirm you’re not a bot. This helps"));
		assert!(!is_bot_check("[youtube] abc: Video unavailable"));
		assert!(is_youtube_url("https://youtu.be/abc"));
		assert!(!is_youtube_url("https://soundcloud.com/a/b"));
	}

	#[test]
	fn errors() {
		let stderr = "WARNING: x\nERROR: [youtube] abc: Sign in to confirm you're not a bot\n";
		let e = ytdlp_error(stderr, Lang::Fr);
		assert!(e.starts_with("[youtube] abc: Sign in"));
		assert!(e.ends_with(" (YouTube bloque l'adresse IP du serveur : voir « YouTube refuse ce serveur » dans le README)"));
		assert!(is_bot_check(&e));
		let en = ytdlp_error(stderr, Lang::En);
		assert_eq!(
			en,
			"[youtube] abc: Sign in to confirm you're not a bot (YouTube blocks the server's IP address: see \"YouTube \
			 blocks the bot\" in the README)"
		);
		assert!(is_bot_check(&en), "detection does not depend on the language");
		assert_eq!(ytdlp_error("", Lang::Fr), "erreur inconnue");
		assert_eq!(ytdlp_error("", Lang::En), "unknown error");
		assert_eq!(ytdlp_error("ERROR: Unsupported URL: x", Lang::Fr), "Unsupported URL: x (site non pris en charge)");
		assert_eq!(ytdlp_error("ERROR: Unsupported URL: x", Lang::En), "Unsupported URL: x (site not supported)");
		assert_eq!(
			ytdlp_error("ERROR: [youtube] a: Video unavailable", Lang::En),
			"[youtube] a: Video unavailable (private or unavailable video)"
		);
	}

	/// English texts of this module, checked against French words.
	#[test]
	fn english_texts() {
		use crate::i18n::tests::assert_english;
		let e = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
		let tools = ToolsConfig::default();
		for t in [
			no_result("daft punk", Lang::En),
			launch_error(&tools, &e, Lang::En),
			timeout_error(Lang::En),
			wait_error(&e, Lang::En),
			ytdlp_error("ERROR: [youtube] abc: Sign in to confirm you're not a bot", Lang::En),
			ytdlp_error("ERROR: Private video", Lang::En),
		] {
			assert_english(&t);
		}
		assert_eq!(no_result("x", Lang::Fr), "aucun résultat pour « x ».");
		assert_eq!(no_result("x", Lang::En), "no results for \"x\".");
	}

	#[tokio::test]
	async fn empty_input() {
		let http = reqwest::Client::new();
		let cfg = Config::default();
		assert_eq!(resolve("  ", &cfg, &http, Lang::Fr).await.unwrap_err(), "donne un lien ou une recherche.");
		assert_eq!(resolve("  ", &cfg, &http, Lang::En).await.unwrap_err(), "enter a link or search terms.");
	}
}
