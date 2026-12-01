//! Full read of a playlist or album, page by page, the way Spotify's web player does for a
//! visitor who is not logged in.

use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

const QUERY_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const HOME_URL: &str = "https://open.spotify.com/";
/// Tracks requested per page (same as the web player).
const PAGE: usize = 100;
/// Pause between two pages, so as not to hit Spotify too fast.
const PAGE_DELAY: Duration = Duration::from_millis(200);
const QUERY_TIMEOUT: Duration = Duration::from_secs(15);
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(30);
/// Maximum size accepted for the home page and the web player script.
const HOME_MAX: usize = 2 << 20;
const SCRIPT_MAX: usize = 16 << 20;
/// After looking up a hash in the web player script, no new lookup happens before this
/// delay (the script weighs several megabytes).
const LOOKUP_PAUSE: Duration = Duration::from_secs(15 * 60);
/// A token is kept until this margin before it expires.
const TOKEN_MARGIN: Duration = Duration::from_secs(30);

/// Web player query used to read a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
	Playlist,
	Album,
}

impl Op {
	fn of(kind: Kind) -> Option<Self> {
		match kind {
			Kind::Playlist => Some(Op::Playlist),
			Kind::Album => Some(Op::Album),
			_ => None,
		}
	}
	pub(super) fn name(self) -> &'static str {
		match self {
			Op::Playlist => "fetchPlaylist",
			Op::Album => "getAlbum",
		}
	}
	/// Known hash of the query; it changes when Spotify ships a new web player.
	fn default_hash(self) -> &'static str {
		match self {
			Op::Playlist => "21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf",
			Op::Album => "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f",
		}
	}
	fn index(self) -> usize {
		self as usize
	}
	fn variables(self, uri: &str, offset: usize, limit: usize) -> Value {
		match self {
			Op::Playlist => serde_json::json!({
				"uri": uri, "offset": offset, "limit": limit, "enableWatchFeedEntrypoint": false
			}),
			Op::Album => serde_json::json!({ "uri": uri, "locale": "", "offset": offset, "limit": limit }),
		}
	}
}

struct Session {
	value: String,
	expires: Instant,
}

struct Tokens {
	current: Option<Session>,
	/// Last token rejected by Spotify: a cached copy of the embed page may still contain it,
	/// so it must not replace a valid token.
	refused: Option<String>,
}

/// Anonymous visitor token (the same for everyone, nothing specific to a user).
static SESSION: Mutex<Tokens> = Mutex::const_new(Tokens { current: None, refused: None });
/// Hashes found in the web player script (one per query).
static HASHES: Mutex<[Option<String>; 2]> = Mutex::const_new([None, None]);
/// Last hash lookup in the web player script.
static LOOKUP: Mutex<Option<Instant>> = Mutex::const_new(None);

/// Visitor token of an embed page, with its expiry time (milliseconds since 1970).
pub(super) fn token_from_html(html: &str) -> Option<(String, Option<u64>)> {
	// The error text is not used: any language.
	if let Ok(data) = next_data(html, Lang::En) {
		if let Some(session) = data.pointer("/props/pageProps/state/settings/session") {
			let token = session.get("accessToken").and_then(Value::as_str).map(str::trim).unwrap_or("");
			if !token.is_empty() {
				let expires = session.get("accessTokenExpirationTimestampMs").and_then(Value::as_u64);
				return Some((token.to_string(), expires));
			}
		}
	}
	// If the page structure changes, the token can often still be found as is.
	static TOKEN: OnceLock<Regex> = OnceLock::new();
	static EXPIRES: OnceLock<Regex> = OnceLock::new();
	let token = TOKEN.get_or_init(|| Regex::new(r#""accessToken"\s*:\s*"([A-Za-z0-9_\-.]{20,})""#).unwrap());
	let expires = EXPIRES.get_or_init(|| Regex::new(r#""accessTokenExpirationTimestampMs"\s*:\s*(\d+)"#).unwrap());
	let value = token.captures(html)?.get(1)?.as_str().to_string();
	let exp = expires.captures(html).and_then(|c| c[1].parse().ok());
	Some((value, exp))
}

/// Expiry instant of a token (two minutes when no date is known).
fn expiry(expires_ms: Option<u64>) -> Instant {
	let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
	let left = match expires_ms {
		Some(e) => Duration::from_millis(e.saturating_sub(now_ms)),
		None => Duration::from_secs(120),
	};
	Instant::now() + left
}

/// Keeps the token of an embed page if it lasts longer than the one in memory, then returns
/// the better of the two if it is not about to expire.
async fn token(html: &str) -> Option<String> {
	let mut guard = SESSION.lock().await;
	if let Some((value, exp)) = token_from_html(html) {
		let expires = expiry(exp);
		let known_bad = guard.refused.as_deref() == Some(value.as_str());
		if !known_bad && guard.current.as_ref().is_none_or(|s| expires > s.expires) {
			guard.current = Some(Session { value, expires });
		}
	}
	guard.current.as_ref().filter(|s| s.expires > Instant::now() + TOKEN_MARGIN).map(|s| s.value.clone())
}

/// "Spotify refused the visitor token" in `l`.
fn token_refused(l: Lang) -> String {
	tr!(l, en: "Spotify refused the visitor token", fr: "Spotify a refusé le jeton visiteur").into()
}

/// "request refused by Spotify (web player changed)" in `l`.
fn query_refused(l: Lang) -> String {
	tr!(l,
		en: "request refused by Spotify (web player changed)",
		fr: "requête refusée par Spotify (lecteur web modifié)",
	)
	.into()
}

/// New token, read from a fresh copy of the embed page (the previous one was rejected).
async fn refresh(link: &Link, http: &reqwest::Client, refused: &str, l: Lang) -> Result<String, String> {
	let html = embed_page(link, http, true, l).await?;
	let (value, exp) = token_from_html(&html).ok_or(tr!(l,
		en: "visitor token missing from the Spotify page",
		fr: "jeton visiteur absent de la page Spotify",
	))?;
	let mut guard = SESSION.lock().await;
	if value == refused || guard.refused.as_deref() == Some(value.as_str()) {
		return Err(token_refused(l));
	}
	guard.current = Some(Session { value: value.clone(), expires: expiry(exp) });
	Ok(value)
}

/// Forgets a rejected token (unless it was already replaced) and remembers it as rejected.
async fn forget(refused: &str) {
	let mut guard = SESSION.lock().await;
	if guard.current.as_ref().is_some_and(|s| s.value == refused) {
		guard.current = None;
	}
	guard.refused = Some(refused.to_string());
}

async fn current_hash(op: Op) -> String {
	HASHES.lock().await[op.index()].clone().unwrap_or_else(|| op.default_hash().to_string())
}

/// URL of the web player's main script, referenced by Spotify's home page.
pub(super) fn script_url(home: &str) -> Option<String> {
	static SCRIPT: OnceLock<Regex> = OnceLock::new();
	let re = SCRIPT
		.get_or_init(|| Regex::new(r"https://open\.spotifycdn\.com/cdn/build/web-player/web-player\.[0-9a-f]+\.js").unwrap());
	re.find(home).map(|m| m.as_str().to_string())
}

/// Hash of the `op` query in the web player script.
pub(super) fn hash_from_script(js: &str, op: Op) -> Option<String> {
	let re = Regex::new(&format!(r#"["']{}["']\s*,\s*["']query["']\s*,\s*["']([0-9a-f]{{64}})["']"#, regex::escape(op.name())))
		.ok()?;
	re.captures(js).map(|c| c[1].to_string())
}

/// Downloads a text, stopping beyond `limit` bytes.
async fn download(http: &reqwest::Client, url: &str, limit: usize, timeout: Duration, l: Lang) -> Result<String, String> {
	let too_large = || tr!(l, en: format!("{} too large", url), fr: format!("{} trop volumineux", url));
	let mut resp = http
		.get(url)
		.header("User-Agent", USER_AGENT)
		.timeout(timeout)
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| crate::text::error_chain(&e))?;
	if resp.content_length().is_some_and(|n| n as usize > limit) {
		return Err(too_large());
	}
	let mut body = Vec::new();
	while let Some(chunk) = resp.chunk().await.map_err(|e| crate::text::error_chain(&e.without_url()))? {
		if body.len() + chunk.len() > limit {
			return Err(too_large());
		}
		body.extend_from_slice(&chunk);
	}
	Ok(String::from_utf8_lossy(&body).into_owned())
}

/// Finds the query hash in the web player script, at most once per `LOOKUP_PAUSE`
/// (the result is used by every following import).
async fn learn_hash(op: Op, http: &reqwest::Client, refused: &str, l: Lang) -> Result<String, String> {
	let mut last = LOOKUP.lock().await;
	if last.is_some_and(|t| t.elapsed() < LOOKUP_PAUSE) {
		// A recent lookup (possibly while waiting for the lock) may have found a better one.
		let h = current_hash(op).await;
		return if h != refused { Ok(h) } else { Err(query_refused(l)) };
	}
	*last = Some(Instant::now());
	let home = download(http, HOME_URL, HOME_MAX, QUERY_TIMEOUT, l).await?;
	let url = script_url(&home).ok_or(tr!(l, en: "web player script not found", fr: "script du lecteur web introuvable"))?;
	let js = download(http, &url, SCRIPT_MAX, SCRIPT_TIMEOUT, l).await?;
	let mut hashes = HASHES.lock().await;
	for o in [Op::Playlist, Op::Album] {
		if let Some(h) = hash_from_script(&js, o) {
			hashes[o.index()] = Some(h);
		}
	}
	let found = hashes[op.index()]
		.clone()
		.ok_or(tr!(l, en: "request not found in the web player", fr: "requête introuvable dans le lecteur web"))?;
	if found == refused {
		return Err(query_refused(l));
	}
	tracing::info!("Spotify: found a new hash for {} in the web player", op.name());
	Ok(found)
}

enum QueryError {
	/// Token expired or rejected.
	Token,
	/// Unknown query hash (new web player).
	Hash,
	Other(String),
}

pub(super) fn is_hash_error(body: &str) -> bool {
	let l = body.to_ascii_lowercase();
	l.contains("persistedquerynotfound") || l.contains("invalid query hash") || l.contains("persisted query")
}

async fn query(
	http: &reqwest::Client,
	token: &str,
	op: Op,
	hash: &str,
	uri: &str,
	offset: usize,
	l: Lang,
) -> Result<Value, QueryError> {
	let body = serde_json::json!({
		"variables": op.variables(uri, offset, PAGE),
		"operationName": op.name(),
		"extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } },
	});
	let resp = http
		.post(QUERY_URL)
		.bearer_auth(token)
		.header("Content-Type", "application/json;charset=UTF-8")
		.header("Accept", "application/json")
		.header("App-Platform", "WebPlayer")
		.header("User-Agent", USER_AGENT)
		.header("Accept-Language", "fr-FR,fr;q=0.9,en;q=0.8")
		.timeout(QUERY_TIMEOUT)
		.body(body.to_string())
		.send()
		.await
		.map_err(|e| QueryError::Other(unreachable(&e, l)))?;
	let status = resp.status();
	let text = resp.text().await.map_err(|e| QueryError::Other(unreadable(&crate::text::error_chain(&e.without_url()), l)))?;
	if status == reqwest::StatusCode::UNAUTHORIZED {
		return Err(QueryError::Token);
	}
	if status == reqwest::StatusCode::PRECONDITION_FAILED || (!status.is_success() && is_hash_error(&text)) {
		return Err(QueryError::Hash);
	}
	if !status.is_success() {
		return Err(QueryError::Other(answered(status, l)));
	}
	let v: Value = serde_json::from_str(&text).map_err(|e| QueryError::Other(unreadable(&e.to_string(), l)))?;
	if v.get("data").is_none_or(Value::is_null) {
		if is_hash_error(&text) {
			return Err(QueryError::Hash);
		}
		let msg =
			v.pointer("/errors/0/message").and_then(Value::as_str).unwrap_or(tr!(l, en: "empty answer", fr: "réponse vide"));
		return Err(QueryError::Other(tr!(l, en: format!("Spotify: {}", msg), fr: format!("Spotify : {}", msg))));
	}
	Ok(v)
}

/// One page of results.
#[derive(Debug)]
pub(super) struct Page {
	pub name: Option<String>,
	/// Page offset reported by Spotify.
	pub offset: Option<usize>,
	/// Total number of items in the list, unplayable tracks included.
	pub total: Option<usize>,
	/// Items received on this page (skipped tracks included).
	pub items: usize,
	pub tracks: Vec<TrackInfo>,
}

/// A web player track. Episodes and tracks removed from Spotify are skipped. Tracks blocked
/// in the server's country and local files are kept: only their name and artist are used,
/// for the YouTube search.
fn track(d: &Value) -> Option<TrackInfo> {
	match d.get("__typename").and_then(Value::as_str) {
		None | Some("Track") => {}
		Some("LocalTrack") => return local_track(d),
		Some(_) => return None,
	}
	if d.pointer("/playability/playable").and_then(Value::as_bool) == Some(false)
		&& d.pointer("/playability/reason").and_then(Value::as_str) != Some("COUNTRY_RESTRICTED")
	{
		return None;
	}
	let link = d.get("uri").and_then(Value::as_str).and_then(parse_link).filter(|l| l.kind == Kind::Track)?;
	let name = d.get("name").and_then(Value::as_str)?;
	let artists: Vec<String> = d
		.pointer("/artists/items")
		.and_then(Value::as_array)
		.map(|a| a.iter().filter_map(|x| x.pointer("/profile/name").and_then(Value::as_str)).map(str::to_string).collect())
		.unwrap_or_default();
	let duration = d
		.pointer("/trackDuration/totalMilliseconds")
		.or_else(|| d.pointer("/duration/totalMilliseconds"))
		.and_then(Value::as_u64);
	make_track(name, &artists, duration, Some(link.url()))
}

/// File added from the owner's computer: no Spotify page, only its tags (name, artist,
/// duration).
fn local_track(d: &Value) -> Option<TrackInfo> {
	let name = d.get("name").and_then(Value::as_str)?;
	let artists = d.get("artistName").and_then(Value::as_str).map(split_artists).unwrap_or_default();
	let duration = d.pointer("/localTrackDuration/totalMilliseconds").and_then(Value::as_u64);
	make_track(name, &artists, duration, None)
}

pub(super) fn parse_page(v: &Value, op: Op, l: Lang) -> Result<Page, String> {
	let (root, expected, list, item) = match op {
		Op::Playlist => ("/data/playlistV2", "Playlist", "/content", "/itemV2"),
		Op::Album => ("/data/albumUnion", "Album", "/tracksV2", "/track"),
	};
	let bad_format = tr!(l, en: "unexpected Spotify answer format", fr: "format de réponse Spotify inattendu");
	let no_list = tr!(l, en: "track list missing from the Spotify answer", fr: "liste de titres absente de la réponse Spotify");
	let root = v.pointer(root).ok_or(bad_format)?;
	match root.get("__typename").and_then(Value::as_str) {
		Some(t) if t == expected => {}
		Some("NotFound") => {
			return Err(match op {
				Op::Playlist => tr!(l,
					en: "this Spotify playlist does not exist or is private.",
					fr: "cette playlist Spotify n'existe pas ou est privée.",
				)
				.into(),
				Op::Album => tr!(l, en: "this Spotify album does not exist.", fr: "cet album Spotify n'existe pas.").into(),
			});
		}
		Some(t) => {
			return Err(tr!(l,
				en: format!("unexpected Spotify answer ({})", t),
				fr: format!("réponse Spotify inattendue ({})", t),
			))
		}
		None => return Err(bad_format.into()),
	}
	let list = root.pointer(list).ok_or(no_list)?;
	let items = list.get("items").and_then(Value::as_array).ok_or(no_list)?;
	let tracks = items
		.iter()
		.filter_map(|i| i.pointer(item))
		.filter(|w| {
			// Playlists: only Spotify tracks and local files are kept.
			op == Op::Album
				|| matches!(
					w.get("__typename").and_then(Value::as_str),
					Some("TrackResponseWrapper" | "LocalTrackResponseWrapper")
				)
		})
		.filter_map(|w| if op == Op::Playlist { w.get("data") } else { Some(w) })
		.filter_map(track)
		.collect();
	Ok(Page {
		name: root.get("name").and_then(Value::as_str).map(str::to_string).filter(|n| !n.is_empty()),
		offset: list.pointer("/pagingInfo/offset").and_then(Value::as_u64).map(|n| n as usize),
		total: list.get("totalCount").and_then(Value::as_u64).map(|n| n as usize),
		items: items.len(),
		tracks,
	})
}

/// Assembles the successive pages of a list.
#[derive(Default)]
pub(super) struct Collect {
	name: Option<String>,
	total: Option<usize>,
	/// Items already seen (offset of the next page).
	pub offset: usize,
	last_full: bool,
	tracks: Vec<TrackInfo>,
}

impl Collect {
	/// Adds a page; returns `true` if the next one should be requested.
	pub fn add(&mut self, page: Page, max: usize) -> bool {
		self.name = self.name.take().or(page.name);
		self.total = page.total.or(self.total);
		self.offset += page.items;
		self.last_full = page.items >= PAGE;
		self.tracks.extend(page.tracks);
		page.items > 0 && self.tracks.len() < max && self.more()
	}

	fn more(&self) -> bool {
		match self.total {
			Some(t) => self.offset < t,
			None => self.last_full,
		}
	}

	pub fn finish(mut self, max: usize) -> Resolved {
		let truncated = self.tracks.len() > max || self.more();
		self.tracks.truncate(max);
		Resolved { tracks: self.tracks, collection: self.name, truncated }
	}
}

/// For live tests: forces a hash and a token (fake ones, to exercise the retries).
#[cfg(test)]
pub(super) async fn force(op: Op, hash: &str, token: &str) {
	HASHES.lock().await[op.index()] = Some(hash.to_string());
	*SESSION.lock().await = Tokens {
		current: Some(Session { value: token.to_string(), expires: Instant::now() + Duration::from_secs(3600) }),
		refused: None,
	};
	*LOOKUP.lock().await = None;
}

/// Maximum number of pages read for `max` tracks: one per 100, plus a margin for skipped
/// items (episodes, removed tracks), which count towards the offset.
pub(super) fn page_budget(max: usize) -> usize {
	let pages = max.div_ceil(PAGE).max(1);
	pages + pages / 2 + 1
}

/// Reading stops if there is still no track after this many pages.
const EMPTY_PAGES: usize = 5;

/// Read in progress: token, hash and retries.
struct Reader<'a> {
	link: &'a Link,
	http: &'a reqwest::Client,
	op: Op,
	uri: String,
	token: String,
	hash: String,
	token_retried: bool,
	hash_retried: bool,
	/// Language of the errors.
	l: Lang,
}

impl Reader<'_> {
	/// One page. A rejected token is replaced once per page; an outdated hash is looked up
	/// only once for the whole read.
	async fn page(&mut self, offset: usize) -> Result<Page, String> {
		let v = loop {
			match query(self.http, &self.token, self.op, &self.hash, &self.uri, offset, self.l).await {
				Ok(v) => break v,
				Err(QueryError::Token) if !self.token_retried => {
					self.token_retried = true;
					forget(&self.token).await;
					self.token = refresh(self.link, self.http, &self.token, self.l).await?;
				}
				Err(QueryError::Hash) if !self.hash_retried => {
					self.hash_retried = true;
					self.hash = learn_hash(self.op, self.http, &self.hash, self.l).await?;
				}
				Err(QueryError::Token) => return Err(token_refused(self.l)),
				Err(QueryError::Hash) => return Err(query_refused(self.l)),
				Err(QueryError::Other(e)) => return Err(e),
			}
		};
		self.token_retried = false;
		parse_page(&v, self.op, self.l)
	}
}

/// Reads the whole playlist (or album), page by page, up to `max` tracks.
/// `html` is the already downloaded embed page, which provides the visitor token. If a page
/// fails after the first one, the tracks already read are kept and the list is marked
/// incomplete.
pub(super) async fn fetch(link: &Link, http: &reqwest::Client, max: usize, html: &str, l: Lang) -> Result<Resolved, String> {
	let op = Op::of(link.kind).ok_or(tr!(l, en: "link type not supported", fr: "type de lien non pris en charge"))?;
	let token = match token(html).await {
		Some(t) => t,
		None => refresh(link, http, "", l).await?,
	};
	let mut reader = Reader {
		link,
		http,
		op,
		uri: format!("spotify:{}:{}", link.kind.as_str(), link.id),
		token,
		hash: current_hash(op).await,
		token_retried: false,
		hash_retried: false,
		l,
	};
	let mut all = Collect::default();
	for n in 0..page_budget(max) {
		if n > 0 {
			if all.tracks.is_empty() && n >= EMPTY_PAGES {
				return Err(tr!(l,
					en: format!("no track in the first {} items", all.offset),
					fr: format!("aucun titre dans les {} premiers éléments", all.offset),
				));
			}
			tokio::time::sleep(PAGE_DELAY).await;
		}
		let page = reader.page(all.offset).await.and_then(|p| {
			// A page that does not start where expected would add duplicate tracks.
			match p.offset {
				Some(o) if o != all.offset => Err(tr!(l,
					en: format!("page {} received instead of {}", o, all.offset),
					fr: format!("page {} reçue au lieu de {}", o, all.offset),
				)),
				_ => Ok(p),
			}
		});
		let page = match page {
			Ok(p) => p,
			Err(e) if all.tracks.is_empty() => return Err(e),
			Err(e) => {
				tracing::warn!(
					"Spotify: reading {} stopped after {} tracks ({}), keeping the incomplete list",
					link.url(),
					all.tracks.len(),
					e
				);
				break;
			}
		};
		if !all.add(page, max) {
			break;
		}
	}
	Ok(all.finish(max))
}
