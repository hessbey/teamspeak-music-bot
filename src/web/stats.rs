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
		Ok(()) => {
			// The nicknames seen on the server only serve the history: forgotten with it.
			let people = st.people.clone();
			let _ = tokio::task::spawn_blocking(move || people.forget_sightings()).await;
			json_ok(tr!(l,
			en: "Statistics reset (a copy of the old history is kept).",
			fr: "Statistiques remises à zéro (une copie de l'ancien historique est gardée).",
			))
		}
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

#[derive(Deserialize)]
pub(super) struct AcceptBody {
	/// The suggestions accepted, as the page showed them (older plays, member they join).
	pub(super) pairs: Vec<MergeBody>,
}

/// Member identifier as `UserStats::id` makes it.
fn valid_id(id: &str) -> bool {
	id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `n` with its thousands separated ("10,000", "10 000").
fn grouped(n: usize, sep: &str) -> String {
	let digits = n.to_string();
	let mut out = String::new();
	for (i, c) in digits.chars().enumerate() {
		if i > 0 && (digits.len() - i).is_multiple_of(3) {
			out.push_str(sep);
		}
		out.push(c);
	}
	out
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
		MergeError::AlreadyMerged | MergeError::Cycle | MergeError::Changed => json_err(
			StatusCode::CONFLICT,
			tr!(l,
				en: "These members changed in the meantime: reload the page.",
				fr: "Ces membres ont changé entre-temps : recharge la page.",
			),
		),
		MergeError::Full => json_err(
			StatusCode::CONFLICT,
			tr!(l,
				en: format!("Too many merged members ({} at most): undo some first.", grouped(crate::people::MAX_MERGES, ",")),
				fr: format!("Trop de membres fusionnés ({} au maximum) : sépare-en d'abord.", grouped(crate::people::MAX_MERGES, "\u{202f}")),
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
		// The same nickname on both sides: the older plays (no identity) are marked in the message.
		let same = from.name == into.name;
		let from_name = (from.name.clone(), same && !from.linked);
		let into_name = (into.name.clone(), same && !into.linked);
		let into_key = into.key.clone();
		let (from, into) = ((from.key, from.name.as_str()), (into.key, into.name.as_str()));
		Some(people.add_merge(from, into, &admin, crate::library::now(), Some(&dir.merge_list)).map(|()| {
			// The name the merged member now shows under: the latest nickname of the two.
			(from_name, into_name, crate::stats::shown_name(&entries, &people.directory(), &into_key))
		}))
	})
	.await;
	match done {
		Ok(Some(Ok(((from, from_bare), (into, into_bare), shown)))) => {
			tracing::info!("Statistics: \"{}\" merged into \"{}\" by \"{}\"", from, into, me.name);
			let name = |n: &str, bare: bool| {
				let n = if n.is_empty() { crate::stats::unnamed(l) } else { crate::i18n::shown_name(n, l) };
				if bare {
					tr!(l, en: format!("{} (older plays)", n), fr: format!("{} (anciennes écoutes)", n))
				} else {
					n.to_string()
				}
			};
			let (from, into, shown) = (name(&from, from_bare), name(&into, into_bare), name(&shown, false));
			json_ok(tr!(l,
				en: format!("\"{}\" and \"{}\" are now one member, shown as \"{}\".", from, into, shown),
				fr: format!("« {} » et « {} » ne font plus qu'un, sous le nom « {} ».", from, into, shown),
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
		// The name as the list of merges shows it; the older plays of a nickname marked when the
		// other side has the same name.
		let views = crate::stats::merge_views(&history.load(), &dir, l);
		let name = views
			.into_iter()
			.find(|m| m.id == body.id)
			.map(|m| (m.from_linked || m.from != m.into, m.from))
			.unwrap_or_else(|| (true, crate::stats::unnamed(l).into()));
		people.remove_merge(|k| dir.id_of(k) == body.id).map(|_| name)
	})
	.await;
	match done {
		Ok(Ok((plain, name))) => {
			tracing::info!("Statistics: \"{}\" counted apart again by \"{}\"", name, me.name);
			let name = crate::i18n::shown_name(&name, l);
			let name = if plain {
				name.to_string()
			} else {
				tr!(l, en: format!("{} (older plays)", name), fr: format!("{} (anciennes écoutes)", name))
			};
			json_ok(tr!(l,
				en: format!("\"{}\" counts separately again.", name),
				fr: format!("« {} » compte de nouveau à part.", name),
			))
		}
		Ok(Err(e)) => merge_refused(e, l),
		Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l)),
	}
}

/// The merge tools of the Settings page: every member, the merges the bot suggests for the older
/// plays of nicknames, and the merges made.
pub(super) async fn stats_members(State(st): State<St>, headers: HeaderMap) -> Response {
	let l = match require(&st, &headers, Op::StatsMerge) {
		Ok(me) => me.lang,
		Err(e) => return web_err(e),
	};
	let (history, people) = (st.history.clone(), st.people.clone());
	let view = move || crate::stats::members_view(&history.load(), &people.directory(), l);
	match tokio::task::spawn_blocking(view).await {
		Ok(v) => Json(v).into_response(),
		Err(_) => {
			json_err(StatusCode::INTERNAL_SERVER_ERROR, tr!(l, en: "Statistics unavailable.", fr: "Statistiques indisponibles."))
		}
	}
}

/// Accepts suggested merges: each is recorded as an administrator's merge (undone the same way).
/// All of them or none: when one is no longer suggested as the page showed it (the history, the
/// nicknames seen or the merges changed since), nothing is merged and the page is to be reloaded.
pub(super) async fn stats_suggestions_accept(
	State(st): State<St>,
	headers: HeaderMap,
	JsonBody(body): JsonBody<AcceptBody>,
) -> Response {
	let me = match require(&st, &headers, Op::StatsMerge) {
		Ok(me) => me,
		Err(e) => return web_err(e),
	};
	let l = me.lang;
	if body.pairs.is_empty() || body.pairs.iter().any(|p| !valid_id(&p.from) || !valid_id(&p.into)) {
		return json_err(StatusCode::BAD_REQUEST, msg_invalid_request(l));
	}
	if body.pairs.len() > crate::people::MAX_MERGES {
		return merge_refused(MergeError::Full, l);
	}
	let (history, people) = (st.history.clone(), st.people.clone());
	let admin = me.name.clone();
	let done = tokio::task::spawn_blocking(move || {
		let dir = people.directory();
		let wanted: std::collections::HashSet<(&str, &str)> =
			body.pairs.iter().map(|p| (p.from.as_str(), p.into.as_str())).collect();
		let found: Vec<crate::stats::Suggested> = crate::stats::find_suggestions(&history.load(), &dir)
			.into_iter()
			.filter(|s| wanted.contains(&(dir.id_of(&s.from.key).as_str(), dir.id_of(&s.into.key).as_str())))
			.collect();
		if found.len() != wanted.len() {
			return Err(MergeError::Unknown);
		}
		let names: Vec<(String, String)> = found.iter().map(|s| (s.from.name.clone(), s.into.name.clone())).collect();
		let list = found
			.iter()
			.map(|s| ((s.from.key.clone(), s.from.name.as_str()), (s.into.key.clone(), s.into.name.as_str())))
			.collect();
		people.add_merges(list, &admin, crate::library::now(), Some(&dir.merge_list)).map(|()| names)
	})
	.await;
	match done {
		Ok(Ok(names)) => {
			for (from, into) in &names {
				tracing::info!("Statistics: \"{}\" (older plays) merged into \"{}\" by \"{}\"", from, into, me.name);
			}
			let msg = match names.as_slice() {
				[(from, into)] => {
					let (from, into) = (crate::i18n::shown_name(from, l), crate::i18n::shown_name(into, l));
					tr!(l,
						en: format!("The older plays of \"{}\" now count for \"{}\".", from, into),
						fr: format!("Les anciennes écoutes de « {} » comptent maintenant pour « {} ».", from, into),
					)
				}
				_ => tr!(l,
					en: format!("{} older nicknames merged with their member.", names.len()),
					fr: format!("{} anciens pseudos rattachés à leur membre.", names.len()),
				),
			};
			json_ok(msg)
		}
		Ok(Err(MergeError::Unknown)) => json_err(
			StatusCode::NOT_FOUND,
			tr!(l,
				en: "These suggestions changed in the meantime: reload the page.",
				fr: "Ces suggestions ont changé entre-temps : recharge la page.",
			),
		),
		Ok(Err(e)) => merge_refused(e, l),
		Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l)),
	}
}
