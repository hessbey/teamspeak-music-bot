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
pub(super) async fn static_file(uri: axum::http::Uri) -> Response {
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
			return ([(header::CONTENT_TYPE, ctype), (header::CACHE_CONTROL, cache)], data).into_response();
		}
	}
	match embedded_file("404.html") {
		Some((ctype, data)) => (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, ctype)], data).into_response(),
		None => (StatusCode::NOT_FOUND, "").into_response(),
	}
}
