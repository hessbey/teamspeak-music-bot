//! "I don't like this one": the current track leaves the saved playlist it was played from, for
//! good (updates from the source leave it out too), and is skipped. Same rights as editing that
//! playlist; it can be put back from the dashboard.

use super::*;
use crate::library::Editor;

/// Why the current track could not be taken out of its playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DislikeRefusal {
	/// A blind test is running: it would give away the answer.
	Blind,
	Idle,
	/// The track shown on the dashboard is no longer the current one.
	Changed,
	/// Not played from a saved playlist.
	NotFromPlaylist,
	/// Its playlist was deleted in the meantime.
	PlaylistGone,
	/// Not allowed to edit that playlist (reason in the request language).
	Forbidden(String),
	/// The playlist refused it (too many tracks already removed; reason in the request language).
	Refused(String),
}

/// Track taken out of its playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Disliked {
	pub(super) title: String,
	pub(super) playlist: String,
}

impl Bot {
	/// Takes the current track out of the saved playlist it was played from and skips it, on behalf
	/// of `by`. `expect`: id of the track the request was about (dashboard), refused if another one
	/// plays now.
	pub(super) fn dislike_current(&mut self, by: &Editor, expect: Option<u64>, l: Lang) -> Result<Disliked, DislikeRefusal> {
		if self.player.is_blind() || self.blind_running() {
			return Err(DislikeRefusal::Blind);
		}
		let Some(cur) = self.player.current.as_ref() else { return Err(DislikeRefusal::Idle) };
		if expect.is_some_and(|id| id != cur.id) {
			return Err(DislikeRefusal::Changed);
		}
		let Some(id) = cur.playlist.clone() else { return Err(DislikeRefusal::NotFromPlaylist) };
		let Some((_, added_by)) = self.library.meta(&id) else { return Err(DislikeRefusal::PlaylistGone) };
		if !by.may_edit(added_by.as_ref()) {
			return Err(DislikeRefusal::Forbidden(crate::library::edit_refusal(added_by.as_ref(), l)));
		}
		let info = cur.info.clone();
		let playlist = self.library.remove_track(&id, &info, &by.name, l).map_err(|e| {
			if self.library.meta(&id).is_none() {
				DislikeRefusal::PlaylistGone
			} else {
				DislikeRefusal::Refused(e)
			}
		})?;
		let (track, copies) = self.player.drop_current(Who::new(&by.name, by.uid.clone())).ok_or(DislikeRefusal::Idle)?;
		tracing::info!(
			"\"{}\" removed from playlist \"{}\" by \"{}\" ({} more queued cop{} dropped)",
			track.info.title,
			playlist,
			by.name,
			copies,
			if copies == 1 { "y" } else { "ies" }
		);
		Ok(Disliked { title: track.info.title, playlist })
	}
}

/// Rights of a dashboard requester on the library: administrator right read from the current
/// configuration; a password session has every right.
pub(super) fn editor_for(by: &Requester, bot: &crate::config::BotConfig) -> Editor {
	match by.uid.as_deref() {
		Some(uid) => Editor { uid: Some(uid.to_string()), name: by.name.clone(), admin: crate::access::uid_is_admin(bot, uid) },
		None => Editor::owner(),
	}
}

/// Chat reply to `!dislike` (BBCode, names escaped). `dashboard`: whether the dashboard is on,
/// the only place where a removed track can be put back.
pub(super) fn dislike_chat(r: &Result<Disliked, DislikeRefusal>, prefix: &str, dashboard: bool, l: Lang) -> String {
	match r {
		Ok(d) => {
			let (title, playlist) = (escape(&d.title), escape(&d.playlist));
			let done = tr!(l,
				en: format!("👎 {} removed from \"{}\" and skipped.", title, playlist),
				fr: format!("👎 {} retiré de « {} » et passé.", title, playlist),
			);
			if !dashboard {
				return done;
			}
			let undo = tr!(l,
				en: "It can be put back from the dashboard (Playlists page).",
				fr: "Il peut être remis depuis le tableau de bord (page Playlists).",
			);
			format!("{} {}", done, undo)
		}
		Err(DislikeRefusal::NotFromPlaylist) => tr!(l,
			en: format!("This track was not played from a saved playlist: {}skip to skip it.", prefix),
			fr: format!("Ce titre ne vient pas d'une playlist enregistrée : {}skip pour le passer.", prefix),
		),
		Err(DislikeRefusal::Forbidden(why) | DislikeRefusal::Refused(why)) => format!("[color=red]{}[/color]", escape(why)),
		Err(e) => refusal_text(e, l).to_string(),
	}
}

/// Dashboard answer to the "remove from the playlist" button (plain text).
pub(super) fn dislike_web(r: Result<Disliked, DislikeRefusal>, l: Lang) -> std::result::Result<String, WebError> {
	match r {
		Ok(d) => Ok(tr!(l,
			en: format!("\"{}\" removed from \"{}\" (it can be put back from the Playlists page).", d.title, d.playlist),
			fr: format!("« {} » retiré de « {} » (il peut être remis depuis la page Playlists).", d.title, d.playlist),
		)),
		Err(DislikeRefusal::Blind) => Err(WebError::blindtest_running(blind::msg_running(l))),
		Err(DislikeRefusal::Forbidden(why)) => Err(WebError::forbidden(why)),
		Err(DislikeRefusal::Refused(why)) => Err(why.into()),
		Err(DislikeRefusal::Changed) => Err(WebError::track_changed_removed(l)),
		Err(DislikeRefusal::NotFromPlaylist) => Err(tr!(l,
			en: "This track was not played from a saved playlist.",
			fr: "Ce titre ne vient pas d'une playlist enregistrée.",
		)
		.into()),
		Err(e) => Err(refusal_text(&e, l).into()),
	}
}

/// Texts shared by the chat and the dashboard.
fn refusal_text(e: &DislikeRefusal, l: Lang) -> &'static str {
	match e {
		DislikeRefusal::Blind => blind::msg_running(l),
		DislikeRefusal::Idle => msg_nothing_playing(l),
		DislikeRefusal::PlaylistGone => tr!(l, en: "Its playlist no longer exists.", fr: "Sa playlist n'existe plus."),
		DislikeRefusal::Changed => tr!(l,
			en: "The track changed in the meantime: nothing was removed.",
			fr: "Le titre a changé entre-temps : rien n'a été retiré.",
		),
		DislikeRefusal::NotFromPlaylist => tr!(l,
			en: "This track was not played from a saved playlist.",
			fr: "Ce titre ne vient pas d'une playlist enregistrée.",
		),
		DislikeRefusal::Forbidden(_) => crate::access::msg_admin_only(l),
		DislikeRefusal::Refused(_) => tr!(l, en: "Refused.", fr: "Refusé."),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::i18n::tests::assert_english;
	use axum::http::StatusCode;

	fn ok() -> Result<Disliked, DislikeRefusal> {
		Ok(Disliked { title: "Song [b]x[/b]".into(), playlist: "Tavern".into() })
	}

	#[test]
	fn messages_in_both_languages() {
		assert_eq!(
			dislike_chat(&ok(), "!", true, Lang::Fr),
			"👎 Song (b)x(/b) retiré de « Tavern » et passé. Il peut être remis depuis le tableau de bord (page Playlists)."
		);
		assert_eq!(
			dislike_chat(&Err(DislikeRefusal::NotFromPlaylist), "!", true, Lang::Fr),
			"Ce titre ne vient pas d'une playlist enregistrée : !skip pour le passer."
		);
		assert_eq!(dislike_chat(&Err(DislikeRefusal::Idle), "!", true, Lang::Fr), "Rien en cours de lecture.");
		assert_eq!(dislike_chat(&Err(DislikeRefusal::Forbidden("[x]".into())), "!", true, Lang::Fr), "[color=red](x)[/color]");
		// Without the dashboard, nothing points to it.
		assert_eq!(dislike_chat(&ok(), "!", false, Lang::Fr), "👎 Song (b)x(/b) retiré de « Tavern » et passé.");
		assert_eq!(dislike_chat(&ok(), "!", false, Lang::En), "👎 Song (b)x(/b) removed from \"Tavern\" and skipped.");
		// Refused by the playlist: its reason, as is.
		let full = DislikeRefusal::Refused("Plein [b].".into());
		assert_eq!(dislike_chat(&Err(full.clone()), "!", true, Lang::Fr), "[color=red]Plein (b).[/color]");
		let e = dislike_web(Err(full), Lang::Fr).unwrap_err();
		assert_eq!((e.status, e.code, e.message.as_str()), (StatusCode::BAD_REQUEST, None, "Plein [b]."));
		assert_eq!(
			dislike_web(ok(), Lang::Fr).unwrap(),
			"« Song [b]x[/b] » retiré de « Tavern » (il peut être remis depuis la page Playlists)."
		);
		let e = dislike_web(Err(DislikeRefusal::Changed), Lang::Fr).unwrap_err();
		assert_eq!((e.status, e.code), (StatusCode::CONFLICT, Some("track_changed")));
		assert_eq!(e.message, "Le titre a changé entre-temps : rien n'a été retiré.");
		let e = dislike_web(Err(DislikeRefusal::Blind), Lang::Fr).unwrap_err();
		assert_eq!((e.status, e.code), (StatusCode::CONFLICT, Some("blindtest_running")));
		let e = dislike_web(Err(DislikeRefusal::Forbidden("Non.".into())), Lang::Fr).unwrap_err();
		assert_eq!((e.status, e.code, e.message.as_str()), (StatusCode::FORBIDDEN, Some("forbidden"), "Non."));
		let e = dislike_web(Err(DislikeRefusal::PlaylistGone), Lang::Fr).unwrap_err();
		assert_eq!((e.status, e.code, e.message.as_str()), (StatusCode::BAD_REQUEST, None, "Sa playlist n'existe plus."));
	}

	#[test]
	fn english_messages() {
		let all = [
			DislikeRefusal::Blind,
			DislikeRefusal::Idle,
			DislikeRefusal::Changed,
			DislikeRefusal::NotFromPlaylist,
			DislikeRefusal::PlaylistGone,
			DislikeRefusal::Forbidden("Reserved.".into()),
			DislikeRefusal::Refused("Refused.".into()),
		];
		let mut texts = vec![dislike_chat(&ok(), "!", true, Lang::En), dislike_web(ok(), Lang::En).unwrap()];
		for e in all {
			texts.push(dislike_chat(&Err(e.clone()), "!", true, Lang::En));
			texts.push(dislike_web(Err(e.clone()), Lang::En).unwrap_err().message);
			if !matches!(e, DislikeRefusal::Forbidden(_) | DislikeRefusal::Refused(_)) {
				assert_ne!(
					dislike_chat(&Err(e.clone()), "!", true, Lang::En),
					dislike_chat(&Err(e.clone()), "!", true, Lang::Fr),
					"{:?}",
					e
				);
			}
		}
		assert_eq!(
			texts[0],
			"👎 Song (b)x(/b) removed from \"Tavern\" and skipped. It can be put back from the dashboard (Playlists page)."
		);
		for t in &texts {
			assert_english(t);
		}
	}
}
