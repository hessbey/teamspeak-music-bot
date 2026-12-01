//! Spotify's public embed page and oEmbed endpoint: no account needed, first 100 tracks.

use super::*;

/// Maximum number of tracks returned by a playlist's public (embed) page.
pub(super) const EMBED_LIMIT: usize = 100;

/// Public "embed" page of a link. `fresh` asks for a copy that does not come from a cache
/// (to get a new visitor token).
pub(super) async fn embed_page(link: &Link, http: &reqwest::Client, fresh: bool, l: Lang) -> Result<String, String> {
	let url = format!("https://open.spotify.com/embed/{}/{}", link.kind.as_str(), link.id);
	let mut req = http.get(&url).header("User-Agent", USER_AGENT).header("Accept-Language", "fr-FR,fr;q=0.9,en;q=0.8");
	if fresh {
		req = req.header("Cache-Control", "no-cache").header("Pragma", "no-cache");
	}
	let resp = req.send().await.map_err(|e| unreachable(&e, l))?;
	if resp.status() == reqwest::StatusCode::NOT_FOUND {
		return Err(tr!(l,
			en: "this Spotify link does not exist (or the playlist is private).",
			fr: "ce lien Spotify n'existe pas (ou la playlist est privée).",
		)
		.into());
	}
	if !resp.status().is_success() {
		return Err(answered(resp.status(), l));
	}
	resp.text().await.map_err(|e| unreadable(&crate::text::error_chain(&e.without_url()), l))
}

/// "Spotify unreachable: ..." in `l`.
pub(super) fn unreachable(e: &reqwest::Error, l: Lang) -> String {
	let e = crate::text::error_chain(e);
	tr!(l, en: format!("Spotify unreachable: {}", e), fr: format!("Spotify injoignable : {}", e))
}

/// "Spotify answered 404 Not Found" in `l`.
pub(super) fn answered(status: reqwest::StatusCode, l: Lang) -> String {
	tr!(l, en: format!("Spotify answered {}", status), fr: format!("Spotify a répondu {}", status))
}

/// "unreadable Spotify answer: ..." in `l`.
pub(super) fn unreadable(e: &str, l: Lang) -> String {
	tr!(l, en: format!("unreadable Spotify answer: {}", e), fr: format!("réponse Spotify illisible : {}", e))
}

/// `__NEXT_DATA__` data of a public Spotify page.
pub(super) fn next_data(html: &str, l: Lang) -> Result<Value, String> {
	static NEXT_DATA: OnceLock<Regex> = OnceLock::new();
	let re = NEXT_DATA.get_or_init(|| Regex::new(r#"(?s)<script[^>]*id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).unwrap());
	let raw = re.captures(html).map(|c| c.get(1).unwrap().as_str()).ok_or(tr!(l,
		en: "unexpected Spotify page format (__NEXT_DATA__ missing).",
		fr: "format de page Spotify inattendu (__NEXT_DATA__ absent).",
	))?;
	serde_json::from_str(raw)
		.map_err(|e| tr!(l, en: format!("unreadable Spotify data: {}", e), fr: format!("données Spotify illisibles : {}", e)))
}

pub(super) fn parse_embed(html: &str, link: &Link, max: usize, l: Lang) -> Result<Resolved, String> {
	let data = next_data(html, l)?;
	let entity = data.pointer("/props/pageProps/state/data/entity").ok_or(tr!(l,
		en: "unexpected Spotify page format (entity missing).",
		fr: "format de page Spotify inattendu (entity absente).",
	))?;
	parse_entity(entity, link, max, l)
}

pub(super) fn parse_entity(entity: &Value, link: &Link, max: usize, l: Lang) -> Result<Resolved, String> {
	let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
	let name = {
		let n = s(entity, "name");
		if n.is_empty() {
			s(entity, "title")
		} else {
			n
		}
	};

	if link.kind == Kind::Track {
		let artists = entity
			.get("artists")
			.and_then(Value::as_array)
			.map(|a| a.iter().filter_map(|x| x.get("name").and_then(Value::as_str)).map(str::to_string).collect::<Vec<_>>())
			.filter(|a| !a.is_empty())
			.unwrap_or_else(|| split_artists(&s(entity, "subtitle")));
		let duration = entity.get("duration").and_then(Value::as_u64);
		let t = make_track(&name, &artists, duration, Some(link.url()))
			.ok_or(tr!(l, en: "Spotify track without a name.", fr: "titre Spotify sans nom."))?;
		return Ok(Resolved { tracks: vec![t], collection: None, truncated: false });
	}

	let list = entity
		.get("trackList")
		.and_then(Value::as_array)
		.ok_or(tr!(l, en: "Spotify track list missing.", fr: "liste de titres Spotify absente."))?;
	let mut tracks = Vec::new();
	for item in list {
		if item.get("isPlayable").and_then(Value::as_bool) == Some(false) {
			continue;
		}
		let item_link = item.get("uri").and_then(Value::as_str).and_then(parse_link);
		// Podcast episodes inside a playlist are not tracks.
		if item_link.as_ref().is_some_and(|l| l.kind != Kind::Track) {
			continue;
		}
		let track_link = item_link.map(|l| l.url());
		let artists = split_artists(&s(item, "subtitle"));
		if let Some(t) = make_track(&s(item, "title"), &artists, item.get("duration").and_then(Value::as_u64), track_link) {
			tracks.push(t);
		}
	}
	// Spotify's public page stops at 100 tracks (for playlists and albums alike): beyond that,
	// the list is incomplete.
	let truncated = tracks.len() > max || list.len() >= EMBED_LIMIT;
	tracks.truncate(max);
	Ok(Resolved { tracks, collection: Some(name).filter(|n| !n.is_empty()), truncated })
}

pub(super) async fn oembed_track(link: &Link, http: &reqwest::Client, l: Lang) -> Result<Resolved, String> {
	let v: Value = http
		.get("https://open.spotify.com/oembed")
		.query(&[("url", link.url())])
		.header("User-Agent", USER_AGENT)
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| {
			let e = crate::text::error_chain(&e);
			tr!(l, en: format!("Spotify oEmbed: {}", e), fr: format!("oEmbed Spotify : {}", e))
		})?
		.json()
		.await
		.map_err(|e| {
			let e = crate::text::error_chain(&e.without_url());
			tr!(l, en: format!("unreadable Spotify oEmbed: {}", e), fr: format!("oEmbed Spotify illisible : {}", e))
		})?;
	let title = v.get("title").and_then(Value::as_str).unwrap_or("");
	let t = make_track(title, &[], None, Some(link.url()))
		.ok_or(tr!(l, en: "Spotify track not found.", fr: "titre Spotify introuvable."))?;
	Ok(Resolved { tracks: vec![t], collection: None, truncated: false })
}
