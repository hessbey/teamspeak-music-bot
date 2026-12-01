//! Dashboard pages and assets (Next.js static export embedded in the binary).

use super::*;

mod embedded {
	include!(concat!(env!("OUT_DIR"), "/dashboard.rs"));
}

fn embedded_file(path: &str) -> Option<(&'static str, &'static [u8])> {
	embedded::FILES.iter().find(|(p, _, _)| *p == path).map(|(_, t, d)| (*t, *d))
}

/// Former page addresses, redirected to their new one (bookmarks, links in older messages).
const MOVED: &[(&str, &str)] = &[("reglages", "/settings")];

/// Serves the dashboard pages and assets: `/` → index.html, `/stats` → stats.html, etc.
pub(super) async fn static_file(State(st): State<St>, uri: axum::http::Uri) -> Response {
	let bot = st.cfg.read().unwrap().lang();
	serve(&uri, bot)
}

/// Opening tag of every exported page (`pages/_document.tsx`).
const HTML_TAG: &[u8] = b"<html lang=\"en\"";

/// Writes the bot language into a page: `<html lang="fr" data-bot-lang="fr"`. The dashboard reads
/// it before its first paint (lib/i18n/react.tsx), so a visitor who has not picked a language
/// sees the bot language at once instead of the browser language until the bot answers.
pub(super) fn with_bot_lang(page: &[u8], bot: Lang) -> Vec<u8> {
	let tag = format!("<html lang=\"{0}\" data-bot-lang=\"{0}\"", bot.code());
	match page.windows(HTML_TAG.len()).position(|w| w == HTML_TAG) {
		Some(i) => [&page[..i], tag.as_bytes(), &page[i + HTML_TAG.len()..]].concat(),
		None => page.to_vec(),
	}
}

pub(super) fn serve(uri: &axum::http::Uri, bot: Lang) -> Response {
	let path = uri.path().trim_start_matches('/');
	if path.split('/').any(|seg| seg == ".." || seg.starts_with('.')) || path.starts_with("api/") {
		return (StatusCode::NOT_FOUND, "").into_response();
	}
	// Permanent redirect; the browser keeps the `#section` part of the address.
	if let Some((_, to)) = MOVED.iter().find(|(from, _)| path.trim_end_matches('/') == *from) {
		let to = match uri.query() {
			Some(q) => format!("{}?{}", to, q),
			None => to.to_string(),
		};
		return (StatusCode::PERMANENT_REDIRECT, [(header::LOCATION, to)]).into_response();
	}
	let candidates = if path.is_empty() {
		vec!["index.html".to_string()]
	} else {
		vec![
			path.to_string(),
			format!("{}.html", path.trim_end_matches('/')),
			format!("{}/index.html", path.trim_end_matches('/')),
		]
	};
	for c in &candidates {
		if let Some((ctype, data)) = embedded_file(c) {
			let cache = if c.starts_with("_next/static/") {
				"public, max-age=31536000, immutable"
			} else if c.starts_with("fonts/") {
				"public, max-age=604800"
			} else {
				"no-store"
			};
			if c.ends_with(".html") {
				let page = with_bot_lang(data, bot);
				return ([(header::CONTENT_TYPE, ctype), (header::CACHE_CONTROL, cache)], page).into_response();
			}
			return ([(header::CONTENT_TYPE, ctype), (header::CACHE_CONTROL, cache)], data).into_response();
		}
	}
	match embedded_file("404.html") {
		Some((ctype, data)) => (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, ctype)], with_bot_lang(data, bot)).into_response(),
		None => (StatusCode::NOT_FOUND, "").into_response(),
	}
}
