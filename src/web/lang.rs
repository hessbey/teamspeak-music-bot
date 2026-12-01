//! Language of a dashboard request: the `Accept-Language` header the dashboard sends on every
//! request ("en" or "fr", the viewer's choice), or the bot language when it is absent or lists
//! no supported language.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::*;

/// Language of the request, to use for every text of the response:
/// `async fn handler(State(st): State<St>, ReqLang(lang): ReqLang, ...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ReqLang(pub(super) Lang);

impl FromRequestParts<St> for ReqLang {
	type Rejection = std::convert::Infallible;

	async fn from_request_parts(parts: &mut Parts, st: &St) -> Result<Self, Self::Rejection> {
		Ok(ReqLang(lang_of(st, &parts.headers)))
	}
}

/// Language of a request from its headers (for code that has the headers but not the extractor,
/// such as the middlewares).
pub(super) fn lang_of(st: &AppState, headers: &HeaderMap) -> Lang {
	header_lang(headers).unwrap_or_else(|| st.cfg.read().unwrap().lang())
}

/// Language named by the `Accept-Language` header, if it names a supported one.
pub(super) fn header_lang(headers: &HeaderMap) -> Option<Lang> {
	headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).and_then(Lang::from_accept_language)
}
