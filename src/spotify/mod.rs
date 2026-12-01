//! Spotify links: the title, artist and duration of each song are fetched, then playback goes
//! through a YouTube search (Spotify does not allow streaming its audio).
//!
//! Three methods, the first two needing no account or credentials:
//! - Spotify's public "embed" page (name and first 100 tracks, visitor token);
//! - for playlists and albums, the whole list, read page by page the way Spotify's web
//!   player does for a visitor who is not logged in (`visitor` module);
//! - the official API if `spotify.client_id` / `client_secret` are configured: tried first
//!   for a track, an album or an artist (it gives the tracks' ISRC codes), and as a last
//!   resort for a playlist (Spotify restricts it to playlists of whoever created the key).

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use base64::Engine;
use regex::Regex;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::config::Config;
use crate::i18n::Lang;
use crate::resolve::{Resolved, Source, TrackInfo, TrackMeta};

mod api;
mod embed;
mod visitor;

use self::embed::*;

pub(crate) const USER_AGENT: &str =
	"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
	Track,
	Album,
	Playlist,
	Artist,
	Episode,
	Show,
}

impl Kind {
	fn from_str(s: &str) -> Option<Self> {
		Some(match s.to_ascii_lowercase().as_str() {
			"track" => Kind::Track,
			"album" => Kind::Album,
			"playlist" => Kind::Playlist,
			"artist" => Kind::Artist,
			"episode" => Kind::Episode,
			"show" => Kind::Show,
			_ => return None,
		})
	}
	fn as_str(self) -> &'static str {
		match self {
			Kind::Track => "track",
			Kind::Album => "album",
			Kind::Playlist => "playlist",
			Kind::Artist => "artist",
			Kind::Episode => "episode",
			Kind::Show => "show",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
	pub kind: Kind,
	pub id: String,
}

impl Link {
	pub fn url(&self) -> String {
		format!("https://open.spotify.com/{}/{}", self.kind.as_str(), self.id)
	}
}

/// Recognises `https://open.spotify.com/(intl-fr/)track/ID?si=...` and `spotify:track:ID`.
pub fn parse_link(s: &str) -> Option<Link> {
	static WEB: OnceLock<Regex> = OnceLock::new();
	static URI: OnceLock<Regex> = OnceLock::new();
	let web = WEB.get_or_init(|| {
		Regex::new(
			r"(?i)^(?:https?://)?(?:open|play)\.spotify\.com/(?:intl-[a-z]{2}(?:-[a-z]{2})?/)?(?:embed/)?(track|album|playlist|artist|episode|show)/([A-Za-z0-9]{22})(?:[/?#].*)?$",
		)
		.unwrap()
	});
	let uri =
		URI.get_or_init(|| Regex::new(r"(?i)^spotify:(track|album|playlist|artist|episode|show):([A-Za-z0-9]{22})$").unwrap());
	let s = s.trim();
	let c = web.captures(s).or_else(|| uri.captures(s))?;
	Some(Link { kind: Kind::from_str(&c[1])?, id: c[2].to_string() })
}

/// Short links shared from the mobile app (`https://spotify.link/...`).
pub fn is_short_link(s: &str) -> bool {
	let l = s.trim().to_ascii_lowercase();
	l.starts_with("https://spotify.link/") || l.starts_with("http://spotify.link/") || l.starts_with("https://spotify.app.link/")
}

pub async fn expand_short_link(s: &str, http: &reqwest::Client, l: Lang) -> Result<Link, String> {
	let resp = http.get(s.trim()).header("User-Agent", USER_AGENT).send().await.map_err(|e| {
		let e = crate::text::error_chain(&e);
		tr!(l, en: format!("Spotify link unreachable: {}", e), fr: format!("lien Spotify injoignable : {}", e))
	})?;
	if let Some(l) = parse_link(resp.url().as_str()) {
		return Ok(l);
	}
	let body = resp.text().await.unwrap_or_default();
	static IN_PAGE: OnceLock<Regex> = OnceLock::new();
	let re = IN_PAGE
		.get_or_init(|| Regex::new(r"open\.spotify\.com/(track|album|playlist|artist|episode|show)/([A-Za-z0-9]{22})").unwrap());
	re.captures(&body).and_then(|c| Some(Link { kind: Kind::from_str(&c[1])?, id: c[2].to_string() })).ok_or_else(|| {
		tr!(l, en: "could not read this short Spotify link.", fr: "impossible de lire ce lien Spotify raccourci.").to_string()
	})
}

/// Tracks of a Spotify link. Errors are written in `l`.
pub async fn resolve(link: &Link, cfg: &Config, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	if matches!(link.kind, Kind::Episode | Kind::Show) {
		return Err(tr!(l,
			en: "Spotify podcasts are not supported.",
			fr: "les podcasts Spotify ne sont pas pris en charge.",
		)
		.into());
	}
	let max = cfg.bot.max_playlist;
	let has_key = !cfg.spotify.client_id.is_empty() && !cfg.spotify.client_secret.is_empty();
	let full = matches!(link.kind, Kind::Playlist | Kind::Album);

	// A working key also gives the tracks' ISRC codes, which find the official version on
	// YouTube Music: tried first, except for a playlist (Spotify restricts the key to its
	// owner's playlists, reading without a key is more reliable).
	let key_first = has_key && link.kind != Kind::Playlist;
	if key_first {
		if let Some(r) = by_api(link, cfg, http, max, 0, l).await {
			return Ok(r);
		}
	}

	let html = embed_page(link, http, false, l).await;
	let mut parsed = match &html {
		Ok(h) => parse_embed(h, link, max, l),
		Err(e) => Err(e.clone()),
	};

	// The public page stops at 100 items, unavailable tracks included (it drops them silently):
	// even below 100 tracks, it does not prove the list is complete. The whole list is therefore
	// read the way the web player does, with this page's visitor token.
	let mut full_err = None;
	if let (true, Ok(h)) = (full, &html) {
		let needed = match &parsed {
			Ok(r) => r.tracks.len() < max,
			Err(_) => true,
		};
		if needed {
			match visitor::fetch(link, http, max, h, l).await {
				Ok(mut r) if !r.tracks.is_empty() => {
					if let Some(name) = parsed.as_ref().ok().and_then(|p| p.collection.clone()) {
						r.collection = Some(name);
					}
					return Ok(r);
				}
				// List read to the end without a single track (only podcasts, for example): the
				// public page will not give more.
				Ok(r) if !r.truncated => parsed = Err(no_track(l).to_string()),
				Ok(_) => full_err = Some(no_track(l).to_string()),
				Err(e) => full_err = Some(e),
			}
		}
	}
	if let Some(e) = &full_err {
		match &parsed {
			Ok(r) if !r.tracks.is_empty() => tracing::warn!(
				"Spotify: could not read all of {} ({}), keeping the {} tracks from the public page",
				link.url(),
				e,
				r.tracks.len()
			),
			_ => tracing::warn!("Spotify: could not read all of {} ({})", link.url(), e),
		}
	}

	let embed_failed = parsed.is_err();
	let err = match parsed {
		Ok(r) if !r.tracks.is_empty() => {
			// Full read failed: last resort, the official API if a key is configured.
			if has_key && !key_first && full && r.tracks.len() < max {
				if let Some(a) = by_api(link, cfg, http, max, r.tracks.len(), l).await {
					return Ok(a);
				}
			}
			return Ok(r);
		}
		Ok(_) => no_track(l).to_string(),
		// The public page of a missing list does not say why; the full read does.
		Err(e) => full_err.unwrap_or(e),
	};
	if has_key && !key_first {
		if let Some(r) = by_api(link, cfg, http, max, 0, l).await {
			return Ok(r);
		}
	}
	if link.kind == Kind::Track && embed_failed {
		// Last resort for a single track: the public oEmbed endpoint (title only).
		tracing::warn!("Spotify page: {}; trying oEmbed", err);
		return oembed_track(link, http, l).await.map_err(|e2| format!("{} / {}", err, e2));
	}
	Err(err)
}

fn no_track(l: Lang) -> &'static str {
	tr!(l, en: "no readable track in this Spotify link.", fr: "aucun titre lisible dans ce lien Spotify.")
}

/// Result of the official API if it brings more than `than` tracks (otherwise the reason is
/// logged).
async fn by_api(link: &Link, cfg: &Config, http: &reqwest::Client, max: usize, than: usize, l: Lang) -> Option<Resolved> {
	match api::resolve(link, cfg, http, max, l).await {
		Ok(r) if r.tracks.len() > than => Some(r),
		Ok(r) if r.tracks.is_empty() => {
			tracing::warn!("Spotify API: no track for {}", link.url());
			None
		}
		Ok(_) => None,
		Err(e) => {
			tracing::warn!("Spotify API: {}", e);
			None
		}
	}
}

/// Track coming from Spotify or Apple Music. The displayed title (also searched on YouTube) is
/// "A, B - T"; the song name and the artists are also kept separately.
pub(crate) fn make_track(title: &str, artists: &[String], duration_ms: Option<u64>, link: Option<String>) -> Option<TrackInfo> {
	let title = title.trim().to_string();
	if title.is_empty() {
		return None;
	}
	let artists: Vec<String> = artists.iter().map(|a| normalize_spaces(a)).filter(|a| !a.is_empty()).collect();
	let display = if artists.is_empty() { title.clone() } else { format!("{} - {}", artists.join(", "), title) };
	let duration = duration_ms.filter(|d| *d > 0).map(|d| (d + 500) / 1000);
	Some(TrackInfo {
		source: Source::Search { query: display.clone(), duration, isrc: None },
		title: display,
		duration,
		link,
		meta: Some(TrackMeta { track: Some(title), artists, channel: None }),
	})
}

pub(crate) fn normalize_spaces(s: &str) -> String {
	s.split(|c: char| c.is_whitespace() || c == '\u{a0}').filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Splits a list of artists given as a single string ("A, B"): see
/// `blindtest::meta::artist_list`.
pub(crate) fn split_artists(s: &str) -> Vec<String> {
	crate::blindtest::meta::artist_list(&normalize_spaces(s))
}

#[cfg(test)]
mod tests;
