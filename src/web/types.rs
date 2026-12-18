//! Data exchanged between the web server and the bot loop: state snapshots, commands,
//! requesters and errors.

use super::*;

#[derive(Debug, Clone, Serialize, Default)]
pub struct TrackView {
	pub id: u64,
	pub title: String,
	pub link: Option<String>,
	pub duration: Option<u64>,
	pub requested_by: String,
	/// Saved playlist (library id) the track was queued from.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub playlist: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ChannelView {
	pub id: u64,
	pub name: String,
	pub depth: usize,
	pub users: Vec<String>,
}

/// TeamSpeak client visible to the bot (excluding the bot itself and ServerQuery clients, UID known).
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
	pub clid: u16,
	/// TeamSpeak UID in base64 (same encoding as `on_message`).
	pub uid: String,
	pub name: String,
	pub channel: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Default)]
pub struct FilterStatus {
	pub sponsor: Option<&'static str>,
	pub skipped_ms: u64,
	pub skipped_segments: u64,
	pub twitch: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoAction {
	Pause,
	Resume,
	Seek(u64),
	Jump(i64),
	Stop,
}

pub fn manages_video(admin: bool, uid: Option<&str>, starter: Option<&str>) -> bool {
	admin || (uid.is_some() && uid == starter)
}

#[derive(Debug, Clone, Copy, Serialize, Default)]
pub struct VideoPlayback {
	pub duration_ms: u64,
	pub position_ms: u64,
	pub paused: bool,
	pub seeking: bool,
	#[serde(skip)]
	pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct VideoStatus {
	pub session: String,
	#[serde(skip)]
	pub starter: Option<String>,
	pub can_manage: bool,
	pub playback: Option<VideoPlayback>,
	pub filters: FilterStatus,
	pub platform: &'static str,
	pub phase: &'static str,
	pub viewers: usize,
	pub limit: usize,
	pub height: u16,
	pub fps: f64,
	pub source_fps: Option<f64>,
	pub encoders: Vec<(&'static str, u32)>,
}

/// Bot state shown by the dashboard (updated by the bot several times per second).
#[derive(Debug, Clone, Serialize, Default)]
pub struct Snapshot {
	pub video: Option<VideoStatus>,
	pub video_enabled: bool,
	pub video_failed: bool,
	pub video_error: Option<&'static str>,
	pub version: &'static str,
	pub connected: bool,
	pub server_name: String,
	pub bot_name: String,
	pub channel_id: u64,
	pub home_channel_id: u64,
	pub channels: Vec<ChannelView>,
	pub current: Option<TrackView>,
	pub position: u64,
	pub paused: bool,
	/// Seeking within the current track: `position` is already the target position, but the audio
	/// is not there yet (the position does not advance).
	pub seeking: bool,
	pub auto_paused: bool,
	pub away: bool,
	pub volume: u8,
	pub max_volume: u8,
	pub loop_mode: &'static str,
	pub queue: Vec<TrackView>,
	pub queue_len: usize,
	pub queue_duration: u64,
	pub idle: IdleConfig,
	pub youtube_blocked: bool,
	/// The TeamSpeak server address is set.
	pub configured: bool,
	pub public_messages: bool,
	/// Visible TeamSpeak clients (never sent as-is to the browser).
	#[serde(skip)]
	pub clients: Vec<ClientInfo>,
	/// When the client list became reliable (connection, or end of a reconnection).
	#[serde(skip)]
	pub connected_at: Option<Instant>,
	/// People (excluding the bot and ServerQuery clients) in the bot's channel; None = not measured yet.
	#[serde(skip)]
	pub listeners: Option<u32>,
	/// People in the bot's channel who are listening (sound not muted, not away, bot not muted for
	/// them): same definition as for listening time.
	pub listening: Vec<String>,
	/// Blind test running: `queue` is empty, `queue_len` and `queue_duration` describe the queue that
	/// was set aside.
	pub queue_hidden: bool,
	/// Summary of the running blind test game.
	pub blindtest: Option<Brief>,
	/// Dashboard Christmas theme (shared setting, applied live on every page).
	#[serde(rename = "noel")]
	pub christmas: bool,
	/// Bot language: the dashboard default for viewers who have not picked one.
	pub lang: crate::i18n::Lang,
}

/// Commands sent by the dashboard to the bot.
pub enum WebCmd {
	Add {
		tracks: Resolved,
		front: bool,
	},
	Pause,
	Resume,
	Skip,
	/// Takes the track with id `id` out of the saved playlist it was played from and skips it
	/// (refused if it is no longer the current one).
	Dislike {
		id: u64,
	},
	/// Seek to `secs` seconds in the track with id `id` (refused if it is no longer the current one).
	Seek {
		id: u64,
		secs: u64,
	},
	Stop,
	Clear,
	Shuffle,
	Volume(u8),
	Loop(LoopMode),
	Remove(u64),
	Move {
		id: u64,
		to: usize,
	},
	JoinChannel(u64),
	Settings(IdleConfig),
	/// Shared dashboard appearance (Christmas theme).
	Ui(crate::config::UiConfig),
	VideoSettings(crate::config::VideoConfig),
	VideoStart(String),
	VideoControl {
		session: Option<String>,
		action: VideoAction,
	},
	ApplyConfig(Box<crate::panel_config::ConfigEdit>),
	SetPasswordHash(String),
	/// Plays saved playlist `id`.
	PlayTracks {
		id: String,
		name: String,
		tracks: Vec<crate::resolve::TrackInfo>,
		mode: PlayMode,
		shuffle: bool,
	},
	SaveQueue(String),
	/// Private message sent immediately (login code), bypassing the send queue: the recipient must
	/// still have this UID, and the reply waits for TeamSpeak's result.
	SendPrivate {
		clid: u16,
		uid: String,
		text: String,
	},
	/// Start a blind test (candidates already drawn by the route; `name`: validated player name).
	BlindStart {
		settings: engine::Settings,
		pool: Vec<Candidate>,
		key: PlayerKey,
		name: String,
	},
	/// Skip the round (`name`: display name if the person is not playing). `round` / `phase`: the
	/// round and phase the person was looking at; if the game has moved on since, nothing happens.
	BlindSkip {
		key: PlayerKey,
		name: String,
		round: Option<u32>,
		phase: Option<String>,
	},
	BlindStop {
		key: PlayerKey,
		name: String,
	},
}

/// Who makes a request from the dashboard. `uid == None`: password session (exempt from the
/// channel rule).
#[derive(Debug, Clone)]
pub struct Requester {
	/// Current TeamSpeak nickname, or `DASHBOARD_REQUESTER` for a password session.
	pub name: String,
	/// TeamSpeak UID (base64) of the person logged in with a code.
	pub uid: Option<String>,
	/// Client to notify privately if playback fails.
	pub notify: Option<Notify>,
}

impl Requester {
	/// Request made with the dashboard administrator password.
	pub fn dashboard() -> Self {
		Self { name: crate::stats::DASHBOARD_REQUESTER.to_string(), uid: None, notify: None }
	}
}

impl From<&Caller> for Requester {
	/// Person logged in through TeamSpeak: their current nickname, and their client for private
	/// notifications; password session: `DASHBOARD_REQUESTER`.
	fn from(c: &Caller) -> Self {
		match &c.ts {
			Some(ts) => Self {
				name: c.name.clone(),
				uid: Some(ts.uid.clone()),
				notify: ts.clid.map(|clid| Notify { clid, uid: Some(ts.uid.clone()) }),
			},
			None => Self::dashboard(),
		}
	}
}

/// TeamSpeak client to notify privately. The UID, when known, is checked at send time: a client
/// id may have been reassigned to someone else in the meantime.
#[derive(Debug, Clone)]
pub struct Notify {
	pub clid: u16,
	pub uid: Option<String>,
}

/// Dashboard command together with its author and the language of the request (for the reply
/// and the error messages sent back to that person).
pub struct WebRequest {
	pub cmd: WebCmd,
	pub by: Requester,
	pub lang: crate::i18n::Lang,
}

/// Error returned to the dashboard: HTTP status, stable code (read by the UI) and a message in
/// the language of the request.
#[derive(Debug, Clone)]
pub struct WebError {
	pub status: StatusCode,
	pub code: Option<&'static str>,
	pub message: String,
	/// Seconds before retrying is allowed (429 refusals).
	pub retry_in: Option<u64>,
}

impl From<String> for WebError {
	fn from(message: String) -> Self {
		Self { status: StatusCode::BAD_REQUEST, code: None, message, retry_in: None }
	}
}

impl From<&str> for WebError {
	fn from(message: &str) -> Self {
		message.to_string().into()
	}
}

impl fmt::Display for WebError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl WebError {
	pub fn new(status: StatusCode, code: &'static str, msg: impl Into<String>) -> Self {
		Self { status, code: Some(code), message: msg.into(), retry_in: None }
	}

	/// Sets the delay before retrying is allowed.
	pub fn retry_in(mut self, secs: u64) -> Self {
		self.retry_in = Some(secs);
		self
	}

	/// Bot offline or reconnecting.
	pub fn bot_offline(l: Lang) -> Self {
		Self::new(
			StatusCode::SERVICE_UNAVAILABLE,
			"bot_offline",
			tr!(l, en: "The bot is not connected to TeamSpeak.", fr: "Le bot n'est pas connecté à TeamSpeak."),
		)
	}

	/// The bot loop did not answer in time (or no longer exists).
	pub fn bot_unreachable(l: Lang) -> Self {
		Self::new(
			StatusCode::SERVICE_UNAVAILABLE,
			"bot_offline",
			tr!(l, en: "The bot is not responding.", fr: "Le bot ne répond pas."),
		)
	}

	/// Action not possible during a blind test game.
	pub fn blindtest_running(msg: impl Into<String>) -> Self {
		Self::new(StatusCode::CONFLICT, "blindtest_running", msg)
	}

	/// The requester is not in the bot's channel (`channel`: name of the bot's channel).
	pub fn not_in_channel(channel: &str, l: Lang) -> Self {
		Self::new(
			StatusCode::FORBIDDEN,
			"not_in_channel",
			tr!(l,
				en: format!("Join the bot's channel \"{}\" in TeamSpeak to control the music.", channel),
				fr: format!("Rejoins le canal « {} » du bot dans TeamSpeak pour interagir avec la musique.", channel),
			),
		)
	}

	/// Nobody is listening in the bot's channel (a blind test cannot start).
	pub fn channel_empty(l: Lang) -> Self {
		Self::new(
			StatusCode::CONFLICT,
			"channel_empty",
			tr!(l, en: "Nobody is listening in the bot's channel.", fr: "Personne n'écoute dans le canal du bot."),
		)
	}

	/// Missing right.
	pub fn forbidden(msg: impl Into<String>) -> Self {
		Self::new(StatusCode::FORBIDDEN, "forbidden", msg)
	}

	/// The track targeted by the request is no longer the current one.
	pub fn track_changed(l: Lang) -> Self {
		Self::new(
			StatusCode::CONFLICT,
			"track_changed",
			tr!(l,
				en: "The track changed in the meantime: playback was not moved.",
				fr: "Le titre a changé entre-temps : la lecture n'a pas été déplacée.",
			),
		)
	}

	/// The track to take out of its playlist is no longer the current one.
	pub fn track_changed_removed(l: Lang) -> Self {
		Self::new(
			StatusCode::CONFLICT,
			"track_changed",
			tr!(l,
				en: "The track changed in the meantime: nothing was removed.",
				fr: "Le titre a changé entre-temps : rien n'a été retiré.",
			),
		)
	}

	/// Seeking is not possible in this track (live stream, unknown duration).
	pub fn not_seekable(l: Lang) -> Self {
		Self::new(
			StatusCode::BAD_REQUEST,
			"not_seekable",
			tr!(l,
				en: "Cannot seek in a live stream or a track of unknown length.",
				fr: "Impossible de se déplacer dans un direct ou un titre dont la durée est inconnue.",
			),
		)
	}
}

pub type WebReply = oneshot::Sender<Result<String, WebError>>;

/// How to play a saved playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayMode {
	/// Clears the queue and plays the playlist.
	Replace,
	/// Appends to the end of the queue.
	Append,
	/// Adds to the front of the queue.
	Next,
}

/// Unix time in milliseconds.
pub fn now_ms() -> u64 {
	std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
