//! Blind test routes.

use super::*;

pub(super) fn msg_playlist_locked(l: Lang) -> &'static str {
	tr!(l, en: "Playlist used by the running blind test.", fr: "Playlist utilisée par le blind test en cours.")
}
/// Maximum candidates kept after the draw (30 rounds at most, plus spares for unplayable tracks).
const MAX_POOL: usize = 300;

pub(super) fn blind_running(st: &AppState) -> bool {
	st.blind.lock().is_running()
}

pub(super) fn running_error(l: Lang) -> Response {
	web_err(WebError::blindtest_running(engine::msg_running(l)))
}

/// Player: the TeamSpeak identity, or the password session.
fn player_key(c: &Caller) -> PlayerKey {
	match &c.ts {
		Some(t) => PlayerKey::Uid(t.uid.clone()),
		None => PlayerKey::Session(c.sid.clone()),
	}
}

/// Folded nicknames of the people connected to the server, except those with UID `uid` (copied
/// from the Snapshot, lock released right away).
fn other_names(st: &AppState, uid: Option<&str>) -> Vec<String> {
	let clients = st.snapshot.read().unwrap().clients.clone();
	clients.iter().filter(|c| Some(c.uid.as_str()) != uid).map(|c| crate::text::fold(&c.name)).collect()
}

/// Suggested player name: the TeamSpeak nickname (truncated to 24 characters).
fn suggested_name(c: &Caller) -> String {
	c.name.chars().take(24).collect::<String>().trim().to_string()
}

pub(super) async fn blind_get(State(st): State<St>, headers: HeaderMap) -> Response {
	let me = match require(&st, &headers, Op::BlindView) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let viewer = Viewer {
		key: player_key(&me),
		can_play: me.can_control(),
		is_admin: me.is_admin(),
		is_owner: me.is_owner(),
		suggested_name: suggested_name(&me),
	};
	let view = st.blind.lock().poll(&viewer, Instant::now(), now_ms(), me.lang);
	Json(view).into_response()
}

#[derive(Deserialize)]
pub(super) struct BlindStartBody {
	pub(super) playlists: Vec<String>,
	pub(super) rounds: Option<u32>,
	pub(super) round_secs: Option<u64>,
	pub(super) reveal_secs: Option<u64>,
	pub(super) lobby_secs: Option<u64>,
	pub(super) name: Option<String>,
}

/// Game settings, with bounds checking (errors in language `l`).
fn blind_settings(body: &BlindStartBody, l: Lang) -> Result<(engine::Settings, Vec<String>), &'static str> {
	let rounds = body.rounds.unwrap_or(10);
	let round_secs = body.round_secs.unwrap_or(30);
	let reveal_secs = body.reveal_secs.unwrap_or(5);
	let lobby_secs = body.lobby_secs.unwrap_or(120);
	if !(3..=30).contains(&rounds) {
		return Err(tr!(l, en: "Number of rounds: 3 to 30.", fr: "Nombre de manches : de 3 à 30."));
	}
	if !(10..=60).contains(&round_secs) {
		return Err(tr!(l, en: "Round length: 10 to 60 seconds.", fr: "Durée d'une manche : de 10 à 60 secondes."));
	}
	if !(3..=15).contains(&reveal_secs) {
		return Err(tr!(l, en: "Reveal: 3 to 15 seconds.", fr: "Révélation : de 3 à 15 secondes."));
	}
	if lobby_secs > 300 {
		return Err(tr!(l, en: "Lobby: 0 to 300 seconds.", fr: "Salle d'attente : de 0 à 300 secondes."));
	}
	let mut ids: Vec<String> = Vec::new();
	for id in &body.playlists {
		if !valid_id(id) {
			return Err(tr!(l, en: "Invalid playlist.", fr: "Playlist invalide."));
		}
		if !ids.contains(id) {
			ids.push(id.clone());
		}
	}
	if ids.is_empty() || ids.len() > 20 {
		return Err(tr!(l, en: "Pick 1 to 20 playlists.", fr: "Choisis de 1 à 20 playlists."));
	}
	Ok((engine::Settings { playlists: Vec::new(), source_urls: Vec::new(), rounds, round_secs, reveal_secs, lobby_secs }, ids))
}

/// Draw: the playlists' tracks without duplicates, shuffled; tracks from the last 2 games are
/// avoided if enough remain.
pub(super) fn draw_pool(
	playlists: &[crate::library::Playlist],
	recent: &std::collections::HashSet<String>,
	rounds: u32,
) -> Vec<Candidate> {
	use rand::seq::SliceRandom;
	let mut seen = std::collections::HashSet::new();
	let mut pool = Vec::new();
	for p in playlists {
		for info in &p.tracks {
			let key = crate::blindtest::meta::dedupe_key(info);
			if seen.insert(key.clone()) {
				pool.push(Candidate { playlist_name: p.name.clone(), info: info.clone(), key });
			}
		}
	}
	pool.shuffle(&mut rand::rng());
	let fresh: Vec<Candidate> = pool.iter().filter(|c| !recent.contains(&c.key)).cloned().collect();
	if fresh.len() >= rounds as usize + 5 {
		pool = fresh;
	}
	pool.truncate(MAX_POOL);
	pool
}

pub(super) async fn blind_start(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<BlindStartBody>) -> Response {
	let me = match require(&st, &headers, Op::BlindStart) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let (mut settings, ids) = match blind_settings(&body, me.lang) {
		Ok(s) => s,
		Err(msg) => return invalid(msg),
	};
	let name = match engine::clean_player_name(body.name.as_deref().unwrap_or(&suggested_name(&me)), me.lang) {
		Ok(n) => n,
		Err(e) => return web_err(e),
	};
	let uid = me.ts.as_ref().map(|t| t.uid.as_str());
	if other_names(&st, uid).contains(&crate::text::fold(&name)) {
		return json_err_code(StatusCode::CONFLICT, "name_taken", engine::msg_name_other(me.lang));
	}
	let mut playlists = Vec::new();
	for id in &ids {
		let Some(p) = st.library.get(id) else {
			return json_err_code(StatusCode::NOT_FOUND, "not_found", msg_playlist_not_found(me.lang));
		};
		settings.playlists.push((p.id.clone(), p.name.clone()));
		if !p.source_url.trim().is_empty() {
			settings.source_urls.push(crate::library::canonical_url(&p.source_url));
		}
		playlists.push(p);
	}
	let pool = draw_pool(&playlists, &st.blind_store.recent_keys(), settings.rounds);
	if pool.len() < 3 {
		return invalid(tr!(me.lang,
			en: "The chosen playlists need at least 3 different tracks.",
			fr: "Il faut au moins 3 titres différents dans les playlists choisies.",
		));
	}
	if blind_running(&st) {
		return web_err(WebError::blindtest_running(engine::msg_already(me.lang)));
	}
	if st.snapshot.read().unwrap().listeners == Some(0) {
		return web_err(WebError::channel_empty(me.lang));
	}
	let cmd = WebCmd::BlindStart { settings, pool, key: player_key(&me), name };
	match send_to_bot(&st, cmd, Requester::from(&me), me.lang).await {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}

#[derive(Deserialize)]
pub(super) struct JoinBody {
	pub(super) name: String,
}

pub(super) async fn blind_join(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<JoinBody>) -> Response {
	let me = match require(&st, &headers, Op::BlindJoin) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let others = other_names(&st, me.ts.as_ref().map(|t| t.uid.as_str()));
	let r = st.blind.lock().join(&player_key(&me), &body.name, &others, Instant::now(), now_ms(), me.lang);
	match r {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}

#[derive(Deserialize)]
pub(super) struct GuessBody {
	pub(super) text: String,
}

pub(super) async fn blind_guess(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<GuessBody>) -> Response {
	// Order of arrival: the time of reception, before taking any lock.
	let received = Instant::now();
	let me = match require(&st, &headers, Op::BlindGuess) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let r = st.blind.lock().guess(&player_key(&me), &body.text, received, now_ms(), me.lang);
	match r {
		Ok(g) => Json(g).into_response(),
		Err(e) => web_err(e),
	}
}

/// Optional body of "Skip": the round and phase shown when the button was clicked.
#[derive(Deserialize, Default)]
pub(super) struct SkipBody {
	#[serde(default)]
	pub(super) round: Option<u32>,
	#[serde(default)]
	pub(super) phase: Option<String>,
}

pub(super) async fn blind_skip(State(st): State<St>, headers: HeaderMap, body: axum::body::Bytes) -> Response {
	let me = match require(&st, &headers, Op::BlindSkip) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	// Empty body: the current phase is skipped, whatever it is.
	let body = if body.iter().all(u8::is_ascii_whitespace) {
		SkipBody::default()
	} else {
		match serde_json::from_slice::<SkipBody>(&body) {
			Ok(b) => b,
			Err(_) => return invalid(msg_invalid_request(me.lang)),
		}
	};
	if !blind_running(&st) {
		return json_err_code(StatusCode::CONFLICT, "no_game", engine::msg_no_game(me.lang));
	}
	let cmd = WebCmd::BlindSkip { key: player_key(&me), name: me.name.clone(), round: body.round, phase: body.phase };
	match send_to_bot(&st, cmd, Requester::from(&me), me.lang).await {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}

pub(super) async fn blind_stop(State(st): State<St>, headers: HeaderMap) -> Response {
	let me = match require(&st, &headers, Op::BlindStop) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	if !blind_running(&st) {
		return json_err_code(StatusCode::CONFLICT, "no_game", engine::msg_no_game(me.lang));
	}
	let cmd = WebCmd::BlindStop { key: player_key(&me), name: me.name.clone() };
	match send_to_bot(&st, cmd, Requester::from(&me), me.lang).await {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}

pub(super) async fn blind_leaderboard(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Query(q): axum::extract::Query<StatsQuery>,
) -> Response {
	let l = match require(&st, &headers, Op::Leaderboard) {
		Ok(me) => me.lang,
		Err(e) => return web_err(e),
	};
	let days = q.days.unwrap_or(3650).clamp(1, 3650);
	let store = st.blind_store.clone();
	match tokio::task::spawn_blocking(move || crate::blindtest::store::leaderboard(&store.load(), crate::library::now(), days))
		.await
	{
		Ok(v) => Json(v).into_response(),
		Err(_) => {
			json_err(StatusCode::INTERNAL_SERVER_ERROR, tr!(l, en: "Leaderboard unavailable.", fr: "Classement indisponible."))
		}
	}
}

pub(super) async fn blind_leaderboard_reset(State(st): State<St>, headers: HeaderMap) -> Response {
	let l = match require(&st, &headers, Op::LeaderboardReset) {
		Ok(me) => me.lang,
		Err(e) => return web_err(e),
	};
	if blind_running(&st) {
		return running_error(l);
	}
	let store = st.blind_store.clone();
	match tokio::task::spawn_blocking(move || store.reset()).await {
		Ok(Ok(())) => {
			json_ok(tr!(l, en: "Leaderboard reset (a copy is kept).", fr: "Classement remis à zéro (une copie est gardée)."))
		}
		Ok(Err(e)) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
		Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l)),
	}
}
