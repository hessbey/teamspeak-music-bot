//! Official Spotify Web API, used only when `spotify.client_id` / `client_secret` are set.
//!
//! Its errors are only logged (the caller falls back to the other methods), so they are in
//! English like the rest of the log.

use super::*;

struct Token {
	/// Spotify application the token was obtained for (the credentials may change).
	client_id: String,
	value: String,
	expires: Instant,
}

static TOKEN: Mutex<Option<Token>> = Mutex::const_new(None);

async fn token(cfg: &Config, http: &reqwest::Client) -> Result<String, String> {
	let mut guard = TOKEN.lock().await;
	if let Some(t) = guard.as_ref() {
		if t.client_id == cfg.spotify.client_id && t.expires > Instant::now() + Duration::from_secs(30) {
			return Ok(t.value.clone());
		}
	}
	let basic =
		base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", cfg.spotify.client_id, cfg.spotify.client_secret));
	let v: Value = http
		.post("https://accounts.spotify.com/api/token")
		.header("Authorization", format!("Basic {}", basic))
		.form(&[("grant_type", "client_credentials")])
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| format!("Spotify authentication refused: {}", crate::text::error_chain(&e)))?
		.json()
		.await
		.map_err(|e| crate::text::error_chain(&e.without_url()))?;
	let value = v.get("access_token").and_then(Value::as_str).ok_or("Spotify token missing")?.to_string();
	let secs = v.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
	*guard = Some(Token {
		client_id: cfg.spotify.client_id.clone(),
		value: value.clone(),
		expires: Instant::now() + Duration::from_secs(secs),
	});
	Ok(value)
}

async fn get(cfg: &Config, http: &reqwest::Client, url: &str) -> Result<Value, String> {
	let tok = token(cfg, http).await?;
	let resp = http.get(url).bearer_auth(tok).send().await.map_err(|e| crate::text::error_chain(&e))?;
	let status = resp.status();
	if !status.is_success() {
		return Err(format!("{} on {}", status, url));
	}
	resp.json().await.map_err(|e| crate::text::error_chain(&e.without_url()))
}

fn artists_of(track: &Value) -> Vec<String> {
	track
		.get("artists")
		.and_then(Value::as_array)
		.map(|a| a.iter().filter_map(|x| x.get("name").and_then(Value::as_str)).map(str::to_string).collect())
		.unwrap_or_default()
}

fn to_track(track: &Value) -> Option<TrackInfo> {
	if track.get("is_local").and_then(Value::as_bool) == Some(true)
		|| track.get("type").and_then(Value::as_str).is_some_and(|t| t != "track")
	{
		return None;
	}
	let name = track.get("name").and_then(Value::as_str)?;
	let link = track.get("id").and_then(Value::as_str).map(|id| format!("https://open.spotify.com/track/{}", id));
	let mut t = make_track(name, &artists_of(track), track.get("duration_ms").and_then(Value::as_u64), link)?;
	let isrc = track
		.pointer("/external_ids/isrc")
		.and_then(Value::as_str)
		.map(|s| s.trim().to_ascii_uppercase())
		.filter(|s| s.len() == 12 && s.chars().all(|c| c.is_ascii_alphanumeric()));
	if let Source::Search { isrc: slot, .. } = &mut t.source {
		*slot = isrc;
	}
	Some(t)
}

/// Walks through a paginated list (`items` + `next`).
async fn paged(
	cfg: &Config,
	http: &reqwest::Client,
	first: String,
	max: usize,
	extract: fn(&Value) -> Option<&Value>,
) -> Result<(Vec<TrackInfo>, bool), String> {
	let mut tracks = Vec::new();
	let mut next = Some(first);
	while let Some(url) = next.take() {
		let page = get(cfg, http, &url).await?;
		for item in page.get("items").and_then(Value::as_array).into_iter().flatten() {
			if tracks.len() >= max {
				return Ok((tracks, true));
			}
			if let Some(t) = extract(item).and_then(to_track) {
				tracks.push(t);
			}
		}
		next = page.get("next").and_then(Value::as_str).map(str::to_string);
	}
	Ok((tracks, false))
}

/// Tracks of a link through the API. `l`: language of the collection name made up for an
/// artist ("Top tracks of ...").
pub async fn resolve(link: &Link, cfg: &Config, http: &reqwest::Client, max: usize, l: Lang) -> Result<Resolved, String> {
	let base = "https://api.spotify.com/v1";
	match link.kind {
		Kind::Track => {
			let t = get(cfg, http, &format!("{}/tracks/{}", base, link.id)).await?;
			Ok(Resolved { tracks: to_track(&t).into_iter().collect(), collection: None, truncated: false })
		}
		Kind::Album => {
			let a = get(cfg, http, &format!("{}/albums/{}", base, link.id)).await?;
			let name = a.get("name").and_then(Value::as_str).map(str::to_string);
			let (tracks, truncated) =
				paged(cfg, http, format!("{}/albums/{}/tracks?limit=50", base, link.id), max, |i| Some(i)).await?;
			Ok(Resolved { tracks, collection: name, truncated })
		}
		Kind::Playlist => {
			let p = get(cfg, http, &format!("{}/playlists/{}?fields=name", base, link.id)).await?;
			let name = p.get("name").and_then(Value::as_str).map(str::to_string);
			// The element is called `track` (old API) or `item` (new API).
			let extract: fn(&Value) -> Option<&Value> = |i| i.get("track").or_else(|| i.get("item"));
			let res = match paged(cfg, http, format!("{}/playlists/{}/items?limit=50", base, link.id), max, extract).await {
				Ok(r) => r,
				Err(_) => paged(cfg, http, format!("{}/playlists/{}/tracks?limit=100", base, link.id), max, extract).await?,
			};
			Ok(Resolved { tracks: res.0, collection: name, truncated: res.1 })
		}
		Kind::Artist => {
			let a = get(cfg, http, &format!("{}/artists/{}", base, link.id)).await?;
			let name = a
				.get("name")
				.and_then(Value::as_str)
				.map(|n| tr!(l, en: format!("Top tracks of {}", n), fr: format!("Top titres de {}", n)));
			let top = get(cfg, http, &format!("{}/artists/{}/top-tracks?market=FR", base, link.id)).await?;
			let mut tracks: Vec<_> =
				top.get("tracks").and_then(Value::as_array).into_iter().flatten().filter_map(to_track).collect();
			let truncated = tracks.len() > max;
			tracks.truncate(max);
			Ok(Resolved { tracks, collection: name, truncated })
		}
		Kind::Episode | Kind::Show => Err("podcasts are not supported".into()),
	}
}
