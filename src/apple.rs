//! Apple Music links: playlists, albums and tracks. As with Spotify, the title, artist and
//! duration are fetched, then playback goes through a YouTube search.
//!
//! - tracks: public iTunes "lookup" API (no key needed);
//! - playlists and albums: public data embedded in the music.apple.com page
//!   (`serialized-server-data`, falling back to the page's schema.org data).

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use crate::config::Config;
use crate::i18n::Lang;
use crate::resolve::Resolved;
use crate::spotify::{make_track, split_artists, USER_AGENT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
	Playlist,
	Album,
	Song(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
	pub kind: Kind,
	pub url: String,
	pub country: String,
}

/// Recognises `https://music.apple.com/fr/playlist/name/pl.xxx`, `/album/name/123`,
/// `/album/name/123?i=456` (one track of the album) and `/song/name/456`.
pub fn parse_link(s: &str) -> Option<Link> {
	static RE: OnceLock<Regex> = OnceLock::new();
	let re = RE.get_or_init(|| {
		Regex::new(
			r"(?i)^https?://(?:music|itunes|geo\.music)\.apple\.com/([a-z]{2})/(playlist|album|song)/(?:[^/?#]+/)?([A-Za-z0-9.\-]+)/?(?:\?([^#]*))?(?:#.*)?$",
		)
		.unwrap()
	});
	let c = re.captures(s.trim())?;
	let country = c[1].to_ascii_lowercase();
	let id = c[3].to_string();
	let query = c.get(4).map(|m| m.as_str()).unwrap_or("");
	let song_in_album = query
		.split('&')
		.find_map(|kv| kv.strip_prefix("i="))
		.filter(|v| v.chars().all(|ch| ch.is_ascii_digit()) && !v.is_empty());
	let kind = match (&c[2].to_ascii_lowercase()[..], song_in_album) {
		("song", _) => Kind::Song(id.clone()),
		("album", Some(i)) => Kind::Song(i.to_string()),
		("album", None) => Kind::Album,
		_ => Kind::Playlist,
	};
	if matches!(kind, Kind::Song(ref i) if !i.chars().all(|ch| ch.is_ascii_digit())) {
		return None;
	}
	Some(Link { kind, url: s.trim().to_string(), country })
}

/// Tracks of an Apple Music link. Errors are written in `l`.
pub async fn resolve(link: &Link, cfg: &Config, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	match &link.kind {
		Kind::Song(id) => song(id, &link.country, http, l).await,
		Kind::Playlist | Kind::Album => {
			let resp = http
				.get(&link.url)
				.header("User-Agent", USER_AGENT)
				.header("Accept-Language", "fr-FR,fr;q=0.9,en;q=0.8")
				.send()
				.await
				.map_err(|e| unreachable(&e, l))?;
			if resp.status() == reqwest::StatusCode::NOT_FOUND {
				return Err(tr!(l,
					en: "this Apple Music link does not exist (or the playlist is private).",
					fr: "ce lien Apple Music n'existe pas (ou la playlist est privée).",
				)
				.into());
			}
			if !resp.status().is_success() {
				let status = resp.status();
				return Err(tr!(l,
					en: format!("Apple Music answered {}", status),
					fr: format!("Apple Music a répondu {}", status),
				));
			}
			let html = resp.text().await.map_err(|e| unreadable(e, l))?;
			let res = parse_page(&html, cfg.bot.max_playlist, l)?;
			if res.tracks.is_empty() {
				return Err(tr!(l,
					en: "no readable track in this Apple Music link.",
					fr: "aucun titre lisible dans ce lien Apple Music.",
				)
				.into());
			}
			Ok(res)
		}
	}
}

/// "Apple Music unreachable: ..." in `l`.
fn unreachable(e: &reqwest::Error, l: Lang) -> String {
	let e = crate::text::error_chain(e);
	tr!(l, en: format!("Apple Music unreachable: {}", e), fr: format!("Apple Music injoignable : {}", e))
}

/// "unreadable Apple Music answer: ..." in `l`.
fn unreadable(e: reqwest::Error, l: Lang) -> String {
	let e = crate::text::error_chain(&e.without_url());
	tr!(l, en: format!("unreadable Apple Music answer: {}", e), fr: format!("réponse Apple Music illisible : {}", e))
}

async fn song(id: &str, country: &str, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	let v: Value = http
		.get("https://itunes.apple.com/lookup")
		.query(&[("id", id), ("country", country), ("entity", "song")])
		.header("User-Agent", USER_AGENT)
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| unreachable(&e, l))?
		.json()
		.await
		.map_err(|e| unreadable(e, l))?;
	let r = v
		.get("results")
		.and_then(Value::as_array)
		.and_then(|a| a.iter().find(|r| r.get("kind").and_then(Value::as_str) == Some("song")))
		.ok_or(tr!(l, en: "Apple Music track not found.", fr: "titre Apple Music introuvable."))?;
	let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
	let link = r.get("trackViewUrl").and_then(Value::as_str).map(str::to_string);
	let t = make_track(&s("trackName"), &split_artists(&s("artistName")), r.get("trackTimeMillis").and_then(Value::as_u64), link)
		.ok_or(tr!(l, en: "Apple Music track without a name.", fr: "titre Apple Music sans nom."))?;
	Ok(Resolved { tracks: vec![t], collection: None, truncated: false })
}

fn script<'a>(html: &'a str, id: &str) -> Option<&'a str> {
	let start_tag = html.find(&format!("id=\"{}\"", id)).or_else(|| html.find(&format!("id={}", id)))?;
	let body_start = start_tag + html[start_tag..].find('>')? + 1;
	let body_end = body_start + html[body_start..].find("</script>")?;
	Some(&html[body_start..body_end])
}

/// ISO 8601 duration (`PT3M45S`, `PT1H2M3S`) in seconds.
fn iso_duration(s: &str) -> Option<u64> {
	let s = s.strip_prefix("PT")?;
	let (mut total, mut num) = (0u64, String::new());
	for c in s.chars() {
		match c {
			'0'..='9' => num.push(c),
			'H' | 'M' | 'S' => {
				let n: u64 = num.parse().ok()?;
				total += n * match c {
					'H' => 3600,
					'M' => 60,
					_ => 1,
				};
				num.clear();
			}
			'.' => return None,
			_ => return None,
		}
	}
	Some(total)
}

pub(crate) fn parse_page(html: &str, max: usize, l: Lang) -> Result<Resolved, String> {
	let mut tracks = Vec::new();
	let mut name: Option<String> = None;

	// 1. Page data (title, artist, duration in ms).
	if let Some(raw) = script(html, "serialized-server-data") {
		if let Ok(v) = serde_json::from_str::<Value>(raw) {
			let pages = v.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
			for page in &pages {
				for section in page.pointer("/data/sections").and_then(Value::as_array).into_iter().flatten() {
					let kind = section.get("itemKind").and_then(Value::as_str).unwrap_or("");
					let items = section.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
					if kind == "containerDetailHeaderLockup" && name.is_none() {
						name = items.first().and_then(|i| i.get("title")).and_then(Value::as_str).map(str::to_string);
					}
					if kind != "trackLockup" {
						continue;
					}
					for it in &items {
						let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("").to_string();
						let link = it.pointer("/contentDescriptor/url").and_then(Value::as_str).map(str::to_string);
						let artists = split_artists(&s("artistName"));
						if let Some(t) = make_track(&s("title"), &artists, it.get("duration").and_then(Value::as_u64), link) {
							tracks.push(t);
						}
					}
				}
			}
		}
	}

	// 2. Fallback: schema.org data (title and duration, no artist for playlists).
	if tracks.is_empty() {
		for id in ["schema:music-playlist", "schema:music-album"] {
			let Some(raw) = script(html, id) else { continue };
			let Ok(v) = serde_json::from_str::<Value>(raw) else { continue };
			name = name.or_else(|| v.get("name").and_then(Value::as_str).map(str::to_string));
			let album_artist =
				v.pointer("/byArtist/0/name").or_else(|| v.pointer("/byArtist/name")).and_then(Value::as_str).unwrap_or("");
			let album_artists = split_artists(album_artist);
			let list = v.get("track").or_else(|| v.get("tracks")).and_then(Value::as_array).cloned().unwrap_or_default();
			for t in &list {
				let title = t.get("name").and_then(Value::as_str).unwrap_or("");
				let dur = t.get("duration").and_then(Value::as_str).and_then(iso_duration).map(|d| d * 1000);
				let link = t.get("url").and_then(Value::as_str).map(str::to_string);
				if let Some(tr) = make_track(title, &album_artists, dur, link) {
					tracks.push(tr);
				}
			}
		}
	}

	if tracks.is_empty() {
		return Err(tr!(l,
			en: "unexpected Apple Music page format (no track found).",
			fr: "format de page Apple Music inattendu (aucun titre trouvé).",
		)
		.into());
	}
	let truncated = tracks.len() > max;
	tracks.truncate(max);
	Ok(Resolved { tracks, collection: name.filter(|n| !n.trim().is_empty()), truncated })
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::resolve::Source;

	#[test]
	fn links() {
		let p = parse_link("https://music.apple.com/fr/playlist/tubes-du-moment/pl.f4d106fed2bd41149aaacabb233eb5eb").unwrap();
		assert_eq!(p.kind, Kind::Playlist);
		assert_eq!(p.country, "fr");
		assert_eq!(parse_link("https://music.apple.com/us/album/random-access-memories/617154241").unwrap().kind, Kind::Album);
		assert_eq!(
			parse_link("https://music.apple.com/fr/album/random-access-memories/617154241?i=617154353").unwrap().kind,
			Kind::Song("617154353".into())
		);
		assert_eq!(
			parse_link("https://music.apple.com/fr/song/give-life-back/617154353").unwrap().kind,
			Kind::Song("617154353".into())
		);
		assert!(parse_link("https://open.spotify.com/track/x").is_none());
		assert!(parse_link("https://music.apple.com/fr/song/x/abc").is_none());
	}

	#[test]
	fn durations() {
		assert_eq!(iso_duration("PT3M6S"), Some(186));
		assert_eq!(iso_duration("PT1H2M3S"), Some(3723));
		assert_eq!(iso_duration("PT45S"), Some(45));
		assert_eq!(iso_duration("3M"), None);
	}

	#[test]
	fn page_server_data() {
		let data = serde_json::json!({"data": [{"intent": {}, "data": {"sections": [
			{"itemKind": "containerDetailHeaderLockup", "items": [{"title": "Tubes du moment"}]},
			{"itemKind": "trackLockup", "items": [
				{"title": "sous influence", "artistName": "Eddy de Pretto", "duration": 186908},
				{"title": "Autre", "artistName": "Artiste", "duration": 200000},
				{"title": "The Boxer", "artistName": "Simon & Garfunkel", "duration": 300000},
				{"title": "Duo", "artistName": "A, B", "duration": 200000},
				{"title": "Trio", "artistName": "A, B & C", "duration": 200000}
			]},
			{"itemKind": "bubbleLockup", "items": [{"title": "pas un titre"}]}
		]}}]});
		let html = format!(r#"<html><script type="application/json" id="serialized-server-data">{}</script></html>"#, data);
		let r = parse_page(&html, 100, Lang::Fr).unwrap();
		assert_eq!(r.collection.as_deref(), Some("Tubes du moment"));
		assert_eq!(r.tracks.len(), 5);
		assert_eq!(r.tracks[0].title, "Eddy de Pretto - sous influence");
		let artists = |i: usize| r.tracks[i].meta.as_ref().unwrap().artists.clone();
		assert_eq!(artists(0), ["Eddy de Pretto"]);
		assert_eq!(artists(2), ["Simon & Garfunkel"]);
		assert_eq!(artists(3), ["A", "B"]);
		assert_eq!(artists(4), ["A, B & C"]);
		assert_eq!(r.tracks[3].title, "A, B - Duo");
		assert_eq!(r.tracks[0].meta.as_ref().unwrap().track.as_deref(), Some("sous influence"));
		assert_eq!(r.tracks[0].duration, Some(187));
		assert!(matches!(&r.tracks[0].source, Source::Search { query, .. } if query == "Eddy de Pretto - sous influence"));
		let r = parse_page(&html, 1, Lang::Fr).unwrap();
		assert!(r.truncated);
	}

	#[test]
	fn page_schema_fallback() {
		let ld = serde_json::json!({"@type": "MusicPlaylist", "name": "Ma playlist", "track": [
			{"@type": "MusicRecording", "name": "Titre", "duration": "PT3M6S", "url": "https://music.apple.com/fr/song/t/1"}
		]});
		let html = format!(r#"<script id=schema:music-playlist type="application/ld+json">{}</script>"#, ld);
		let r = parse_page(&html, 10, Lang::Fr).unwrap();
		assert_eq!(r.collection.as_deref(), Some("Ma playlist"));
		assert_eq!(r.tracks[0].title, "Titre");
		assert_eq!(r.tracks[0].duration, Some(186));
		assert!(r.tracks[0].meta.as_ref().unwrap().artists.is_empty());
		// Album: the album artist is used as the track artist.
		let ld = serde_json::json!({"@type": "MusicAlbum", "name": "Album", "byArtist": [{"name": "Simon & Garfunkel"}], "tracks": [
			{"name": "The Boxer", "duration": "PT5M8S"}
		]});
		let html = format!(r#"<script id="schema:music-album" type="application/ld+json">{}</script>"#, ld);
		let r = parse_page(&html, 10, Lang::Fr).unwrap();
		assert_eq!(r.tracks[0].title, "Simon & Garfunkel - The Boxer");
		assert_eq!(r.tracks[0].meta.as_ref().unwrap().artists, ["Simon & Garfunkel"]);
	}

	#[test]
	fn page_errors() {
		let en = parse_page("<html></html>", 10, Lang::En).unwrap_err();
		assert_eq!(en, "unexpected Apple Music page format (no track found).");
		crate::i18n::tests::assert_english(&en);
		assert_eq!(
			parse_page("<html></html>", 10, Lang::Fr).unwrap_err(),
			"format de page Apple Music inattendu (aucun titre trouvé)."
		);
	}
}
