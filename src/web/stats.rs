//! Listening statistics routes.

use super::*;

#[derive(Deserialize)]
pub(super) struct StatsQuery {
	pub(super) days: Option<u64>,
}

pub(super) async fn stats_get(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Query(q): axum::extract::Query<StatsQuery>,
) -> Response {
	let l = match require(&st, &headers, Op::Stats) {
		Ok(me) => me.lang,
		Err(e) => return web_err(e),
	};
	let days = q.days.unwrap_or(30).clamp(1, 3650);
	let history = st.history.clone();
	match tokio::task::spawn_blocking(move || crate::stats::compute(&history.load(), crate::library::now(), days)).await {
		Ok(v) => Json(v).into_response(),
		Err(_) => {
			json_err(StatusCode::INTERNAL_SERVER_ERROR, tr!(l, en: "Statistics unavailable.", fr: "Statistiques indisponibles."))
		}
	}
}

pub(super) async fn stats_reset(State(st): State<St>, headers: HeaderMap) -> Response {
	let l = match require(&st, &headers, Op::StatsReset) {
		Ok(me) => me.lang,
		Err(e) => return web_err(e),
	};
	match st.history.reset() {
		Ok(()) => json_ok(tr!(l,
			en: "Statistics reset (a copy of the old history is kept).",
			fr: "Statistiques remises à zéro (une copie de l'ancien historique est gardée).",
		)),
		Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
	}
}
