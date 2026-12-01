//! Playlist library routes.

use super::*;

pub(super) fn valid_id(id: &str) -> bool {
	id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) async fn playlists_list(State(st): State<St>, headers: HeaderMap) -> Response {
	let me = match require(&st, &headers, Op::PlaylistsList) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let list: Vec<_> = st.library.list().into_iter().map(|s| s.seen_by(me.uid())).collect();
	Json(list).into_response()
}

pub(super) async fn playlist_get(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
	let me = match require(&st, &headers, Op::PlaylistGet) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let Some(p) = st.library.get(&id).filter(|_| valid_id(&id)) else {
		return json_err(StatusCode::NOT_FOUND, "Playlist introuvable.");
	};
	// Its content would give away the answers of the running blind test.
	let source = crate::library::canonical_url(&p.source_url);
	if st.blind.lock().playlist_locked(&p.id, Some(&source)) {
		return json_err_code(StatusCode::LOCKED, "locked", MSG_PLAYLIST_LOCKED);
	}
	// The UID of the person who added it is never exposed: only their nickname.
	Json(p.public_view(me.uid())).into_response()
}

#[derive(Deserialize)]
pub(super) struct ImportBody {
	pub(super) urls: Vec<String>,
	#[serde(default)]
	pub(super) name: Option<String>,
}

/// Slot for an import or an update from a link, released when done.
struct ImportPlace<'a> {
	/// Member: one member import at a time (dashboard and chat combined).
	_member: Option<crate::library::ImportTicket>,
	/// Administrator or password session: a separate slot of their own (one at a time).
	_admin: Option<tokio::sync::SemaphorePermit<'a>>,
}

/// Takes an import slot for `by`: members never block administrators.
fn import_place<'a>(st: &'a AppState, by: &Editor, l: Lang) -> Result<ImportPlace<'a>, WebError> {
	let busy = |msg: &str| WebError::new(StatusCode::TOO_MANY_REQUESTS, "import_busy", msg);
	if let Some(ticket) = crate::library::import_guard(&st.library, by, l).map_err(busy)? {
		return Ok(ImportPlace { _member: Some(ticket), _admin: None });
	}
	let permit = st.import_slots.try_acquire().map_err(|_| busy(crate::library::msg_import_running(l)))?;
	Ok(ImportPlace { _member: None, _admin: Some(permit) })
}

pub(super) async fn playlists_import(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<ImportBody>) -> Response {
	let me = match require(&st, &headers, Op::PlaylistImport) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let by = Editor::from(&me);
	let urls: Vec<String> = body.urls.iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).collect();
	if urls.is_empty() {
		return json_err(StatusCode::BAD_REQUEST, "Colle au moins un lien de playlist.");
	}
	if urls.len() > 20 || urls.iter().any(|u| u.len() > 2000) {
		return json_err(StatusCode::BAD_REQUEST, "20 liens maximum à la fois.");
	}
	if let Err(e) = crate::library::check_link_count(&by, urls.len(), me.lang) {
		return json_err(StatusCode::BAD_REQUEST, e);
	}
	let canonical: Vec<String> = urls.iter().map(|u| crate::library::canonical_url(u)).collect();
	if canonical.iter().any(|u| st.blind.lock().uses_source(u)) {
		return web_err(WebError::blindtest_running(engine::msg_import_locked(me.lang)));
	}
	let _place = match import_place(&st, &by, me.lang) {
		Ok(p) => p,
		Err(e) => return web_err(e),
	};
	let cfg = st.cfg.read().unwrap().clone();
	let name = body.name.filter(|n| !n.trim().is_empty() && n.len() <= 300);
	let results = crate::library::import_urls(&urls, name, &cfg, &st.http, &st.library, &by, me.lang).await;
	let ok = results.iter().any(|r| r.ok);
	Json(serde_json::json!({ "ok": ok, "results": results })).into_response()
}

/// Route that edits a playlist: session, existing playlist, then the right to edit it
/// (administrator, password session, or the person who added it).
fn require_edit(st: &AppState, headers: &HeaderMap, op: Op, id: &str) -> Result<(Caller, crate::library::Playlist), WebError> {
	let c = caller(st, headers)?;
	let Some(p) = st.library.get(id).filter(|_| valid_id(id)) else {
		return Err(WebError {
			status: StatusCode::NOT_FOUND,
			code: None,
			message: "Playlist introuvable.".into(),
			retry_in: None,
		});
	};
	c.check_playlist(op.need(), p.added_by.as_ref())?;
	Ok((c, p))
}

pub(super) async fn playlist_sync(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
	let (me, p) = match require_edit(&st, &headers, Op::PlaylistSync, &id) {
		Ok(x) => x,
		Err(e) => return web_err(e),
	};
	// Like re-importing its link: refused for a playlist used by the running game.
	if st.blind.lock().playlist_locked(&p.id, Some(&crate::library::canonical_url(&p.source_url))) {
		return web_err(WebError::blindtest_running(engine::msg_import_locked(me.lang)));
	}
	let _place = match import_place(&st, &Editor::from(&me), me.lang) {
		Ok(p) => p,
		Err(e) => return web_err(e),
	};
	let cfg = st.cfg.read().unwrap().clone();
	match crate::library::sync(&id, &cfg, &st.http, &st.library, me.lang).await {
		Ok(r) => {
			let s = r.playlist.seen_by(me.uid());
			let message = format!(
				"« {} » mise à jour : {} titres.{}",
				s.name,
				s.count,
				crate::library::incomplete_note(r.truncated, r.partial, me.lang)
			);
			Json(serde_json::json!({
				"ok": true, "message": message, "truncated": r.truncated, "partial": r.partial, "playlist": s
			}))
			.into_response()
		}
		Err(e) => json_err(StatusCode::BAD_REQUEST, e),
	}
}

#[derive(Deserialize)]
pub(super) struct RenameBody {
	pub(super) name: String,
}

pub(super) async fn playlist_rename(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Path(id): axum::extract::Path<String>,
	JsonBody(body): JsonBody<RenameBody>,
) -> Response {
	if let Err(e) = require_edit(&st, &headers, Op::PlaylistRename, &id) {
		return web_err(e);
	}
	if body.name.len() > 300 {
		return json_err(StatusCode::BAD_REQUEST, "Requête invalide.");
	}
	match st.library.rename(&id, &body.name, lang_of(&st, &headers)) {
		Ok(s) => json_ok(format!("Renommée en « {} ».", s.name)),
		Err(e) => json_err(StatusCode::BAD_REQUEST, e),
	}
}

pub(super) async fn playlist_delete(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
	if let Err(e) = require_edit(&st, &headers, Op::PlaylistDelete, &id) {
		return web_err(e);
	}
	if st.blind.lock().playlist_locked(&id, None) {
		return web_err(WebError::blindtest_running(MSG_PLAYLIST_LOCKED));
	}
	match st.library.delete(&id, lang_of(&st, &headers)) {
		Ok(name) => json_ok(format!("« {} » supprimée.", name)),
		Err(e) => json_err(StatusCode::BAD_REQUEST, e),
	}
}

#[derive(Deserialize)]
pub(super) struct PlayBody {
	pub(super) mode: PlayMode,
	#[serde(default)]
	pub(super) shuffle: bool,
}

pub(super) async fn playlist_play(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Path(id): axum::extract::Path<String>,
	JsonBody(body): JsonBody<PlayBody>,
) -> Response {
	let mode_op = if body.mode == PlayMode::Replace { Op::PlaylistReplace } else { Op::PlaylistPlay };
	let me = match require(&st, &headers, mode_op) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let Some(p) = st.library.get(&id).filter(|_| valid_id(&id)) else {
		return json_err(StatusCode::NOT_FOUND, "Playlist introuvable.");
	};
	if blind_running(&st) {
		return running_error(lang_of(&st, &headers));
	}
	let cmd = WebCmd::PlayTracks { name: p.name, tracks: p.tracks, mode: body.mode, shuffle: body.shuffle };
	match send_to_bot(&st, cmd, Requester::from(&me), lang_of(&st, &headers)).await {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}

#[derive(Deserialize)]
pub(super) struct SaveQueueBody {
	pub(super) name: String,
}

pub(super) async fn playlist_from_queue(
	State(st): State<St>,
	headers: HeaderMap,
	JsonBody(body): JsonBody<SaveQueueBody>,
) -> Response {
	let me = match require(&st, &headers, Op::PlaylistFromQueue) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	if body.name.trim().is_empty() || body.name.len() > 300 {
		return json_err(StatusCode::BAD_REQUEST, "Donne un nom à la playlist.");
	}
	// The queue is set aside during the game.
	if blind_running(&st) {
		return running_error(lang_of(&st, &headers));
	}
	match send_to_bot(&st, WebCmd::SaveQueue(body.name), Requester::from(&me), lang_of(&st, &headers)).await {
		Ok(m) => json_ok(m),
		Err(e) => web_err(e),
	}
}
