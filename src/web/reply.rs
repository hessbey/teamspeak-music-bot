//! JSON responses shared by the routes.

use super::*;

pub(super) fn json_err(status: StatusCode, msg: impl Into<String>) -> Response {
	(status, Json(serde_json::json!({ "ok": false, "error": msg.into() }))).into_response()
}

/// Error produced by a route, with its stable code.
pub(super) fn json_err_code(status: StatusCode, code: &'static str, msg: impl Into<String>) -> Response {
	(status, Json(serde_json::json!({ "ok": false, "error": msg.into(), "code": code }))).into_response()
}

/// Rate-limit error (429): the visitor may retry in `retry_in` seconds.
pub(super) fn json_err_retry(status: StatusCode, code: &'static str, msg: impl Into<String>, retry_in: u64) -> Response {
	(status, Json(serde_json::json!({ "ok": false, "error": msg.into(), "code": code, "retry_in": retry_in }))).into_response()
}

/// Response for a typed error (from the bot or a route).
pub(super) fn web_err(e: WebError) -> Response {
	match (e.code, e.retry_in) {
		(Some(code), Some(secs)) => json_err_retry(e.status, code, e.message, secs),
		(Some(code), None) => json_err_code(e.status, code, e.message),
		(None, _) => json_err(e.status, e.message),
	}
}

pub(super) fn json_ok(msg: impl Into<String>) -> Response {
	Json(serde_json::json!({ "ok": true, "message": msg.into() })).into_response()
}

pub(super) fn msg_invalid_request(l: Lang) -> &'static str {
	tr!(l, en: "Invalid request.", fr: "Requête invalide.")
}

pub(super) fn msg_internal_error(l: Lang) -> &'static str {
	tr!(l, en: "Internal error.", fr: "Erreur interne.")
}

pub(super) fn msg_playlist_not_found(l: Lang) -> &'static str {
	tr!(l, en: "Playlist not found.", fr: "Playlist introuvable.")
}
