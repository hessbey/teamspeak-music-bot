//! Listening statistics routes.

use super::*;
use crate::people::MergeError;

#[derive(Deserialize)]
pub(super) struct StatsQuery {
	pub(super) days: Option<u64>,
}

pub(super) async fn stats_get(
	State(st): State<St>,
	headers: HeaderMap,
	axum::extract::Query(q): axum::extract::Query<StatsQuery>,
) -> Response {
	let (l, admin) = match require(&st, &headers, Op::Stats) {
		Ok(me) => (me.lang, me.can_configure()),
		Err(e) => return web_err(e),
	};
	let days = q.days.unwrap_or(30).clamp(1, 3650);
	let (history, people) = (st.history.clone(), st.people.clone());
	let compute = move || crate::stats::compute_with(&history.load(), &people.directory(), crate::library::now(), days, admin);
	match tokio::task::spawn_blocking(compute).await {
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

#[derive(Deserialize)]
pub(super) struct MergeBody {
	pub(super) from: String,
	pub(super) into: String,
}

#[derive(Deserialize)]
pub(super) struct UnmergeBody {
	pub(super) id: String,
}

/// Member identifier as `UserStats::id` makes it.
fn valid_id(id: &str) -> bool {
	id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn member_gone(l: Lang) -> Response {
	json_err(
		StatusCode::NOT_FOUND,
		tr!(l,
			en: "This member is no longer in the statistics: reload the page.",
			fr: "Ce membre n'est plus dans les statistiques : recharge la page.",
		),
	)
}

fn merge_refused(e: MergeError, l: Lang) -> Response {
	match e {
		MergeError::Same => {
			json_err(StatusCode::BAD_REQUEST, tr!(l, en: "These are already the same member.", fr: "C'est déjà le même membre."))
		}
		MergeError::AlreadyMerged | MergeError::Cycle => json_err(
			StatusCode::CONFLICT,
			tr!(l,
				en: "These members changed in the meantime: reload the page.",
				fr: "Ces membres ont changé entre-temps : recharge la page.",
			),
		),
		MergeError::Full => json_err(
			StatusCode::CONFLICT,
			tr!(l,
				en: format!("Too many merged members ({} at most): undo some first.", crate::people::MAX_MERGES),
				fr: format!("Trop de membres fusionnés ({} au maximum) : sépare-en d'abord.", crate::people::MAX_MERGES),
			),
		),
		MergeError::Unknown => member_gone(l),
		MergeError::Save(_) => json_err(
			StatusCode::INTERNAL_SERVER_ERROR,
			tr!(l, en: "The change could not be saved.", fr: "Le changement n'a pas pu être enregistré."),
		),
	}
}

/// "These two members are the same person": all of `from`'s statistics now count for `into`.
pub(super) async fn stats_merge(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<MergeBody>) -> Response {
	let me = match require(&st, &headers, Op::StatsMerge) {
		Ok(me) => me,
		Err(e) => return web_err(e),
	};
	let l = me.lang;
	if !valid_id(&body.from) || !valid_id(&body.into) {
		return json_err(StatusCode::BAD_REQUEST, msg_invalid_request(l));
	}
	if body.from == body.into {
		return merge_refused(MergeError::Same, l);
	}
	let (history, people) = (st.history.clone(), st.people.clone());
	let admin = me.name.clone();
	let done = tokio::task::spawn_blocking(move || {
		let entries = history.load();
		let dir = people.directory();
		let found = crate::stats::find_people(&entries, &dir, &[&body.from, &body.into]);
		let [Some(from), Some(into)] = <[_; 2]>::try_from(found).ok()? else { return Some(Err(MergeError::Unknown)) };
		Some(people.add_merge(from.0, into.0, &admin, crate::library::now()).map(|()| (from.1, into.1)))
	})
	.await;
	match done {
		Ok(Some(Ok((from, into)))) => {
			tracing::info!("Statistics: \"{}\" merged into \"{}\" by \"{}\"", from, into, me.name);
			let (from, into) = (crate::i18n::shown_name(&from, l), crate::i18n::shown_name(&into, l));
			json_ok(tr!(l,
				en: format!("\"{}\" now counts as \"{}\".", from, into),
				fr: format!("« {} » compte maintenant comme « {} ».", from, into),
			))
		}
		Ok(Some(Err(e))) => merge_refused(e, l),
		Ok(None) | Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l)),
	}
}

/// Undoes a merge: the member counts apart again.
pub(super) async fn stats_unmerge(State(st): State<St>, headers: HeaderMap, JsonBody(body): JsonBody<UnmergeBody>) -> Response {
	let me = match require(&st, &headers, Op::StatsMerge) {
		Ok(me) => me,
		Err(e) => return web_err(e),
	};
	let l = me.lang;
	if !valid_id(&body.id) {
		return json_err(StatusCode::BAD_REQUEST, msg_invalid_request(l));
	}
	let people = st.people.clone();
	let history = st.history.clone();
	let done = tokio::task::spawn_blocking(move || {
		let dir = people.directory();
		// The name as the list of merges shows it.
		let views = crate::stats::merge_views(&history.load(), &dir);
		let name = views.into_iter().find(|m| m.id == body.id).map(|m| m.from).unwrap_or_default();
		people.remove_merge(|k| dir.id_of(k) == body.id).map(|_| name)
	})
	.await;
	match done {
		Ok(Ok(name)) => {
			tracing::info!("Statistics: \"{}\" counted apart again by \"{}\"", name, me.name);
			let name = crate::i18n::shown_name(&name, l);
			json_ok(tr!(l,
				en: format!("\"{}\" counts separately again.", name),
				fr: format!("« {} » compte de nouveau à part.", name),
			))
		}
		Ok(Err(e)) => merge_refused(e, l),
		Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l)),
	}
}
