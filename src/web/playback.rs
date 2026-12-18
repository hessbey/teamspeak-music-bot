//! Player routes: state, actions and lyrics.

use super::*;

/// What the logged-in person may do (the UI relies on it to disable its controls).
#[derive(Debug, Serialize, PartialEq, Eq)]
struct Can {
	control: bool,
	admin: bool,
	/// Add playlists to the library (import, saved queue): any session. Editing them depends on each
	/// playlist (`added_by`).
	library: bool,
	settings: bool,
}

/// The logged-in person, recomputed on every request.
#[derive(Debug, Serialize)]
struct MeView {
	/// "password" | "teamspeak"
	kind: &'static str,
	/// Current TeamSpeak nickname; "Administrateur" (`access::OWNER_NAME`, stored data: the dashboard
	/// shows its own label for it) for the password session.
	name: String,
	/// The person's own TeamSpeak identifier; None for the password session.
	uid: Option<String>,
	role: access::Role,
	/// "present" | "absent" | "unknown"; always "present" for the password session.
	presence: &'static str,
	/// TeamSpeak: in the bot's channel; password session: false (not applicable).
	in_channel: bool,
	/// TeamSpeak channel the person is in; None for the password session or if they are absent.
	channel_id: Option<u64>,
	channel_name: Option<String>,
	/// `bot.admins` is empty: everyone has administrator rights.
	admins_open: bool,
	can: Can,
}

impl MeView {
	pub(super) fn new(c: &Caller, snap: &Snapshot) -> Self {
		let channel_id = c.ts.as_ref().and_then(|t| t.channel);
		Self {
			kind: if c.is_owner() { "password" } else { "teamspeak" },
			name: c.name.clone(),
			uid: c.uid().map(str::to_string),
			role: c.role,
			presence: c.presence().as_str(),
			in_channel: c.in_channel,
			channel_id,
			channel_name: channel_id.and_then(|id| snap.channels.iter().find(|ch| ch.id == id)).map(|ch| ch.name.clone()),
			admins_open: c.admins_open,
			can: Can { control: c.can_control(), admin: c.is_admin(), library: true, settings: c.can_configure() },
		}
	}
}

/// Saved playlist the current track was queued from, as seen by the viewer (who may take the track
/// out of it if they may edit it).
#[derive(Debug, Serialize)]
struct OriginView {
	id: String,
	name: String,
	/// Who added the playlist: nickname only, never the UID.
	added_by: Option<AdderName>,
	/// The viewer added it.
	mine: bool,
}

#[derive(Debug, Serialize)]
struct AdderName {
	name: String,
}

impl OriginView {
	/// `None` during a blind test (the playlist would give the answer away) and for a track not
	/// queued from a saved playlist.
	fn new(st: &AppState, c: &Caller, snap: &Snapshot) -> Option<Self> {
		if snap.blindtest.is_some() {
			return None;
		}
		let id = snap.current.as_ref()?.playlist.as_deref()?;
		let (name, mut added_by) = st.library.meta(id)?;
		current_adder(st, &mut added_by);
		Some(Self {
			id: id.to_string(),
			name,
			mine: crate::library::is_adder(c.uid(), added_by.as_ref()),
			added_by: added_by.map(|a| AdderName { name: a.name }),
		})
	}
}

#[derive(Serialize)]
struct StateView<'a> {
	#[serde(flatten)]
	snap: &'a Snapshot,
	me: MeView,
	origin: Option<OriginView>,
}

pub(super) async fn state_handler(State(st): State<St>, headers: HeaderMap) -> Response {
	let me = match require(&st, &headers, Op::State) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let mut snap = st.snapshot.read().unwrap().clone();
	if let Some(v) = &mut snap.video {
		v.can_manage = me.can_control() && manages_video(me.is_admin(), me.uid(), v.starter.as_deref());
	}
	let origin = OriginView::new(&st, &me, &snap);
	let me = MeView::new(&me, &snap);
	Json(StateView { snap: &snap, me, origin }).into_response()
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Action {
	Play {
		query: String,
		#[serde(default)]
		next: bool,
	},
	Pause,
	Resume,
	Skip,
	/// Take the current track (`id`: the one shown when clicked) out of its saved playlist, and
	/// skip it.
	Dislike {
		id: u64,
	},
	/// `id`: track shown when clicked; `position`: seconds from the start of the track.
	Seek {
		id: u64,
		position: u64,
	},
	Stop,
	Clear,
	Shuffle,
	Volume {
		value: u8,
	},
	Loop {
		mode: String,
	},
	Remove {
		id: u64,
	},
	Move {
		id: u64,
		to: usize,
	},
	Join {
		channel: u64,
	},
	Settings {
		idle: IdleConfig,
	},
	/// Christmas theme for everyone (saved like the other settings).
	Theme {
		#[serde(rename = "noel")]
		christmas: bool,
	},
}

impl Action {
	/// Right required by the action.
	pub(super) fn op(&self) -> Op {
		match self {
			Action::Play { .. } => Op::Play,
			Action::Pause => Op::Pause,
			Action::Resume => Op::Resume,
			Action::Skip => Op::Skip,
			Action::Dislike { .. } => Op::Dislike,
			Action::Seek { .. } => Op::Seek,
			Action::Stop => Op::Stop,
			Action::Clear => Op::Clear,
			Action::Shuffle => Op::Shuffle,
			Action::Volume { .. } => Op::Volume,
			Action::Loop { .. } => Op::Loop,
			Action::Remove { .. } => Op::Remove,
			Action::Move { .. } => Op::Move,
			Action::Join { .. } => Op::Join,
			Action::Settings { .. } => Op::Settings,
			Action::Theme { .. } => Op::Theme,
		}
	}
}

pub(super) async fn action(State(st): State<St>, headers: HeaderMap, JsonBody(a): JsonBody<Action>) -> Response {
	// Rights are checked before resolving a link (which can take several seconds).
	let me = match require(&st, &headers, a.op()) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	if let Action::Join { channel } = &a {
		if let Err(e) = me.check_join(*channel) {
			return web_err(e);
		}
	}
	if let Action::Dislike { id } = &a {
		// Quick check of the right to edit its playlist; the bot checks again.
		let playlist = st.snapshot.read().unwrap().current.as_ref().filter(|t| t.id == *id).and_then(|t| t.playlist.clone());
		if let Some((_, added_by)) = playlist.and_then(|p| st.library.meta(&p)) {
			if let Err(e) = me.check_playlist(access::Need::PlaylistEdit, added_by.as_ref()) {
				return web_err(e);
			}
		}
	}
	// During a blind test, only volume, idle behaviour settings and the theme remain allowed.
	if !matches!(a, Action::Volume { .. } | Action::Settings { .. } | Action::Theme { .. }) && blind_running(&st) {
		return running_error(me.lang);
	}
	let cmd = match a {
		Action::Play { query, next } => {
			let query = crate::text::clean_input(&query);
			if query.is_empty() || query.len() > 2000 {
				return json_err(
					StatusCode::BAD_REQUEST,
					tr!(me.lang, en: "Enter a link or search terms.", fr: "Donne un lien ou une recherche."),
				);
			}
			let cfg = st.cfg.read().unwrap().clone();
			match crate::resolve::resolve_to_play(&query, &cfg, &st.http, me.lang).await {
				Ok(tracks) => WebCmd::Add { tracks, front: next },
				Err(e) => return json_err(StatusCode::BAD_REQUEST, e),
			}
		}
		Action::Pause => WebCmd::Pause,
		Action::Resume => WebCmd::Resume,
		Action::Skip => WebCmd::Skip,
		Action::Dislike { id } => WebCmd::Dislike { id },
		Action::Seek { id, position } => WebCmd::Seek { id, secs: position },
		Action::Stop => WebCmd::Stop,
		Action::Clear => WebCmd::Clear,
		Action::Shuffle => WebCmd::Shuffle,
		Action::Volume { value } => WebCmd::Volume(value.min(100)),
		Action::Loop { mode } => WebCmd::Loop(match mode.as_str() {
			"off" => LoopMode::Off,
			"track" => LoopMode::Track,
			"queue" => LoopMode::Queue,
			_ => {
				return json_err(
					StatusCode::BAD_REQUEST,
					tr!(me.lang, en: "Unknown repeat mode.", fr: "Mode de répétition inconnu."),
				)
			}
		}),
		Action::Remove { id } => WebCmd::Remove(id),
		Action::Move { id, to } => WebCmd::Move { id, to },
		Action::Join { channel } => WebCmd::JoinChannel(channel),
		Action::Settings { mut idle } => {
			idle.sanitize();
			WebCmd::Settings(idle)
		}
		Action::Theme { christmas } => WebCmd::Ui(crate::config::UiConfig { christmas }),
	};
	match send_to_bot(&st, cmd, Requester::from(&me), me.lang).await {
		Ok(msg) => json_ok(msg),
		Err(e) => web_err(e),
	}
}

pub(super) async fn lyrics_handler(State(st): State<St>, headers: HeaderMap) -> Response {
	let me = match require(&st, &headers, Op::Lyrics) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	// Lyrics would give away the excerpt's title.
	if blind_running(&st) {
		return web_err(WebError::blindtest_running(engine::msg_no_lyrics(me.lang)));
	}
	let current = st.snapshot.read().unwrap().current.clone();
	let Some(track) = current else {
		return json_err(StatusCode::BAD_REQUEST, tr!(me.lang, en: "Nothing is playing.", fr: "Rien en cours de lecture."));
	};
	match crate::lyrics::find(&track.title, track.duration, &st.http, me.lang).await {
		// The track may change between two polls: the track identity lets the client file the lyrics
		// under the right track.
		Ok(l) => Json(serde_json::json!({
			"ok": true, "track_id": track.id, "track_title": track.title,
			"artist": l.artist, "title": l.title, "text": l.text,
			// [[start in seconds, line], ...] or null: karaoke display.
			"synced": l.synced.map(|v| v.into_iter().map(|(t, line)| serde_json::json!([t, line])).collect::<Vec<_>>()),
		}))
		.into_response(),
		Err(e) => json_err(StatusCode::NOT_FOUND, e),
	}
}

/// Sends a command to the bot loop and waits for its answer (15 s at most); `lang`: language of
/// the request, for the reply.
pub(super) async fn send_to_bot(st: &AppState, cmd: WebCmd, by: Requester, lang: crate::i18n::Lang) -> Result<String, WebError> {
	let (tx, rx) = oneshot::channel();
	st.bot.send(Internal::Web(WebRequest { cmd, by, lang }, tx)).map_err(|_| WebError::bot_unreachable(lang))?;
	match tokio::time::timeout(Duration::from_secs(15), rx).await {
		Ok(Ok(r)) => r,
		_ => Err(WebError::bot_unreachable(lang)),
	}
}
