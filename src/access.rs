//! Dashboard access rights: who is calling (password or TeamSpeak), with which role, whether they
//! are still on the server and in the bot's channel, and what they are allowed to do.
//!
//! Nothing here reads the clock (the current time is passed in): web routes take a copy of the
//! state they need (sessions, Snapshot), release the locks, then call these functions.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use serde::Serialize;

use crate::config::BotConfig;
use crate::i18n::Lang;
use crate::library::{AddedBy, Editor};
use crate::web::{ClientInfo, Snapshot, WebError};

/// How long a person logged in through TeamSpeak may be absent (time to restart their client).
pub const ABSENCE_GRACE: Duration = Duration::from_secs(15);
/// How long a TeamSpeak session survives while the bot can no longer check presence.
pub const UNKNOWN_GRACE: Duration = Duration::from_secs(60);
/// Delay after the bot connects before the client list is considered complete.
pub const SETTLE: Duration = Duration::from_secs(5);
/// How long the reason a session was closed is still reported to its cookie.
pub const ENDED_KEEP: Duration = Duration::from_secs(120);
/// Total sessions: beyond this, no new TeamSpeak session is opened.
pub const MAX_SESSIONS: usize = 200;
/// Maximum password sessions (always possible: a TeamSpeak session never evicts them).
pub const MAX_PASSWORD_SESSIONS: usize = 20;
/// Maximum TeamSpeak sessions for the same identity.
pub const MAX_SESSIONS_PER_UID: usize = 5;
/// Maximum number of session-closed reasons kept.
const MAX_ENDED: usize = 1000;

/// Display name of a password session.
pub const OWNER_NAME: &str = "Administrateur";

pub fn msg_admin_only(l: Lang) -> &'static str {
	tr!(l, en: "Reserved for bot administrators.", fr: "Réservé aux administrateurs du bot.")
}

pub fn msg_owner_only(l: Lang) -> &'static str {
	tr!(l, en: "Reserved for the administrator password login.", fr: "Réservé à la connexion par mot de passe administrateur.")
}

/// Settings refused to a member: says where their identifier must be listed.
pub fn msg_settings_member(l: Lang) -> &'static str {
	tr!(l,
		en: "Reserved for bot administrators: your identifier must be listed in Settings › Chat and commands › Administrators.",
		fr: "Réservé aux administrateurs du bot : ton identifiant doit figurer dans Réglages › Chat et commandes › Administrateurs.",
	)
}

/// An administrator cannot remove their own identifier from the list.
pub fn msg_keep_self(l: Lang) -> &'static str {
	tr!(l,
		en: "Your identifier must stay in the administrator list: without it, you would lose access to the settings. Only the administrator password login can remove it.",
		fr: "Ton identifiant doit rester dans la liste des administrateurs : sans lui, tu perdrais l'accès aux réglages. Seule la connexion par mot de passe administrateur peut le retirer.",
	)
}

pub fn msg_own_channel(l: Lang) -> &'static str {
	tr!(l, en: "You can only bring the bot to your own channel.", fr: "Tu ne peux faire venir le bot que dans ton propre canal.")
}

/// Why a TeamSpeak session was closed. The reason is stored, and turned into a message only when
/// the closed session is looked up, in the language of that request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
	/// The person left the TeamSpeak server.
	Left,
	/// The bot could no longer check the person's presence.
	Unverifiable,
}

impl Ended {
	/// Stable code read by the dashboard.
	pub fn code(self) -> &'static str {
		match self {
			Ended::Left | Ended::Unverifiable => "ts_left",
		}
	}

	pub fn message(self, l: Lang) -> &'static str {
		match self {
			Ended::Left => tr!(l,
				en: "You left the TeamSpeak server: log in again.",
				fr: "Tu as quitté le serveur TeamSpeak : reconnecte-toi.",
			),
			Ended::Unverifiable => tr!(l,
				en: "The bot can no longer check that you are on TeamSpeak: log in again once it is back.",
				fr: "Le bot ne peut plus vérifier ta présence sur TeamSpeak : reconnecte-toi quand il sera revenu.",
			),
		}
	}
}

fn msg_too_many_sessions(l: Lang) -> &'static str {
	tr!(l, en: "Too many open sessions.", fr: "Trop de sessions ouvertes.")
}

// ---------- Roles ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
	/// Password session: full access, never subject to the channel rule.
	Owner,
	/// UID listed in `bot.admins` (everyone if the list is empty; settings are then reserved to the
	/// password session).
	Admin,
	Member,
}

/// Same rule as the TeamSpeak commands: empty list → everyone is an administrator.
pub fn uid_is_admin(bot: &BotConfig, uid: &str) -> bool {
	bot.admins.is_empty() || uid_is_listed(&bot.admins, uid)
}

/// UID written in the administrator list (exact match, surrounding whitespace ignored).
pub fn uid_is_listed(admins: &[String], uid: &str) -> bool {
	let uid = uid.trim();
	!uid.is_empty() && admins.iter().any(|a| a.trim() == uid)
}

/// Explicitly listed administrator: may access settings through a TeamSpeak login.
pub fn uid_can_configure(bot: &BotConfig, uid: &str) -> bool {
	uid_is_listed(&bot.admins, uid)
}

/// Settings refused to a TeamSpeak session whose identifier is not in the list (empty or not): the
/// message says what to do and includes the identifier.
pub fn settings_refusal(bot: &BotConfig, uid: &str, l: Lang) -> WebError {
	if bot.admins.is_empty() {
		WebError::forbidden(tr!(l,
			en: format!(
				"The administrator list is empty: everyone can use the commands, but the settings stay reserved for the administrator password login. To open them through TeamSpeak, add your identifier ({}) in Settings › Chat and commands › Administrators, from a password login.",
				uid
			),
			fr: format!(
				"La liste des administrateurs est vide : tout le monde peut utiliser les commandes, mais les réglages restent réservés à la connexion par mot de passe administrateur. Pour y accéder par TeamSpeak, ajoute ton identifiant ({}) dans Réglages › Chat et commandes › Administrateurs, depuis une connexion par mot de passe.",
				uid
			),
		))
	} else {
		WebError::forbidden(msg_settings_member(l))
	}
}

/// New administrator list sent by a TeamSpeak session: its own identifier must remain in it
/// (otherwise it would lose access to the settings by mistake).
pub fn check_keeps_self(uid: &str, new_admins: &[String], l: Lang) -> Result<(), WebError> {
	if uid_is_listed(new_admins, uid) {
		Ok(())
	} else {
		Err(WebError::forbidden(msg_keep_self(l)))
	}
}

// ---------- Presence ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceKind {
	Present,
	Absent,
	Unknown,
}

impl PresenceKind {
	pub fn as_str(self) -> &'static str {
		match self {
			PresenceKind::Present => "present",
			PresenceKind::Absent => "absent",
			PresenceKind::Unknown => "unknown",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
	Present {
		clid: u16,
		name: String,
		channel: u64,
	},
	/// The bot is not connected, or has only just connected (client list incomplete).
	Unknown,
	Absent,
}

impl Presence {
	pub fn kind(&self) -> PresenceKind {
		match self {
			Presence::Present { .. } => PresenceKind::Present,
			Presence::Absent => PresenceKind::Absent,
			Presence::Unknown => PresenceKind::Unknown,
		}
	}
}

/// Copy of what the Snapshot knows about clients, taken for the duration of one request.
#[derive(Debug, Clone, Default)]
pub struct PresenceView {
	pub connected: bool,
	pub connected_at: Option<Instant>,
	pub clients: Vec<ClientInfo>,
	/// The bot's channel.
	pub channel_id: u64,
}

impl PresenceView {
	pub fn of(s: &Snapshot) -> Self {
		Self { connected: s.connected, connected_at: s.connected_at, clients: s.clients.clone(), channel_id: s.channel_id }
	}

	/// Whether the client list can be trusted (bot connected for at least `SETTLE`).
	pub fn reliable(&self, now: Instant) -> bool {
		self.connected && self.connected_at.is_some_and(|at| now.saturating_duration_since(at) >= SETTLE)
	}
}

/// Where is the person with UID `uid`? If their identity is connected twice, the client in the
/// bot's channel wins, otherwise the one with the lowest client id.
pub fn presence(uid: &str, view: &PresenceView, now: Instant) -> Presence {
	if !view.reliable(now) {
		return Presence::Unknown;
	}
	let mine = view.clients.iter().filter(|c| c.uid == uid);
	let best = mine.min_by_key(|c| (c.channel != view.channel_id, c.clid));
	match best {
		Some(c) => Presence::Present { clid: c.clid, name: c.name.clone(), channel: c.channel },
		None => Presence::Absent,
	}
}

// ---------- Sessions ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionKind {
	Password,
	/// `name`: last nickname seen (shown while the person is absent). Opened by validating a login
	/// code.
	Ts {
		uid: String,
		name: String,
	},
}

#[derive(Debug, Clone)]
pub struct Session {
	pub expires: Instant,
	/// Public session identifier (16 hex digits), distinct from the token: used as the player key for
	/// password sessions. Never the token itself.
	pub sid: String,
	pub kind: SessionKind,
	/// Since when the UID has not been seen on the server (TeamSpeak sessions).
	pub absent_since: Option<Instant>,
	/// Since when the bot has been unable to check presence (TeamSpeak sessions).
	pub unknown_since: Option<Instant>,
	pub created: Instant,
}

impl Session {
	fn uid(&self) -> Option<&str> {
		match &self.kind {
			SessionKind::Ts { uid, .. } => Some(uid),
			SessionKind::Password => None,
		}
	}

	/// Applies a presence observation. `Err`: the session must be closed, for this reason.
	fn observe(&mut self, p: &Presence, now: Instant) -> Result<(), Ended> {
		let SessionKind::Ts { name, .. } = &mut self.kind else { return Ok(()) };
		match p {
			Presence::Present { name: current, .. } => {
				self.absent_since = None;
				self.unknown_since = None;
				if name != current {
					*name = current.clone();
				}
			}
			Presence::Absent => {
				self.unknown_since = None;
				let since = *self.absent_since.get_or_insert(now);
				if now.saturating_duration_since(since) > ABSENCE_GRACE {
					return Err(Ended::Left);
				}
			}
			Presence::Unknown => {
				let since = *self.unknown_since.get_or_insert(now);
				if now.saturating_duration_since(since) > UNKNOWN_GRACE {
					return Err(Ended::Unverifiable);
				}
			}
		}
		Ok(())
	}
}

/// Result of a token lookup.
#[derive(Debug)]
pub enum Lookup {
	Live(Session),
	/// Recently closed session: the reason to report.
	Ended(Ended),
	Missing,
}

/// Open sessions (keyed by cookie token) and reasons for recent closures, under a single lock.
#[derive(Default)]
pub struct Sessions {
	live: HashMap<String, Session>,
	ended: HashMap<String, (Ended, Instant)>,
}

impl Sessions {
	fn prune(&mut self, now: Instant) {
		self.live.retain(|_, s| s.expires > now);
		self.ended.retain(|_, (_, at)| now.saturating_duration_since(*at) < ENDED_KEEP);
	}

	fn oldest(&self, pred: impl Fn(&Session) -> bool) -> Option<String> {
		self.live.iter().filter(|(_, s)| pred(s)).min_by_key(|(_, s)| s.created).map(|(k, _)| k.clone())
	}

	/// Opens a session. Password: the oldest password session is evicted beyond the quota.
	/// TeamSpeak: the oldest session of that UID is evicted beyond 5; refused once the total is
	/// reached (refusal in language `l`). Returns the public session identifier.
	pub fn open(&mut self, token: String, kind: SessionKind, ttl: Duration, now: Instant, l: Lang) -> Result<String, WebError> {
		self.prune(now);
		match &kind {
			SessionKind::Password => {
				while self.live.values().filter(|s| s.kind == SessionKind::Password).count() >= MAX_PASSWORD_SESSIONS {
					let Some(k) = self.oldest(|s| s.kind == SessionKind::Password) else { break };
					self.live.remove(&k);
				}
			}
			SessionKind::Ts { uid, .. } => {
				let same = self.live.values().filter(|s| s.uid() == Some(uid)).count();
				let freed = usize::from(same >= MAX_SESSIONS_PER_UID);
				if self.live.len() - freed >= MAX_SESSIONS {
					return Err(WebError::new(StatusCode::SERVICE_UNAVAILABLE, "too_many_sessions", msg_too_many_sessions(l)));
				}
				while self.live.values().filter(|s| s.uid() == Some(uid)).count() >= MAX_SESSIONS_PER_UID {
					let Some(k) = self.oldest(|s| s.uid() == Some(uid)) else { break };
					self.live.remove(&k);
				}
			}
		}
		let sid = crate::auth::random_token()[..16].to_string();
		self.ended.remove(&token);
		self.live.insert(
			token,
			Session { expires: now + ttl, sid: sid.clone(), kind, absent_since: None, unknown_since: None, created: now },
		);
		Ok(sid)
	}

	/// Copy of this token's session (an expired session is removed).
	pub fn lookup(&mut self, token: &str, now: Instant) -> Lookup {
		match self.live.get(token) {
			Some(s) if s.expires > now => return Lookup::Live(s.clone()),
			Some(_) => {
				self.live.remove(token);
			}
			None => {}
		}
		match self.ended.get(token) {
			Some((why, at)) if now.saturating_duration_since(*at) < ENDED_KEEP => Lookup::Ended(*why),
			Some(_) => {
				self.ended.remove(token);
				Lookup::Missing
			}
			None => Lookup::Missing,
		}
	}

	/// Records a presence observation for this token and returns the updated session, or closes it.
	pub fn observe(&mut self, token: &str, p: &Presence, now: Instant) -> Lookup {
		let Some(s) = self.live.get_mut(token) else { return self.lookup(token, now) };
		match s.observe(p, now) {
			Ok(()) => Lookup::Live(s.clone()),
			Err(why) => {
				self.end(token, why, now);
				Lookup::Ended(why)
			}
		}
	}

	fn end(&mut self, token: &str, why: Ended, now: Instant) {
		if let Some(s) = self.live.remove(token) {
			if let SessionKind::Ts { name, .. } = &s.kind {
				tracing::info!("Dashboard: TeamSpeak session of '{}' closed ({})", name, why.message(Lang::En));
			}
		}
		if self.ended.len() >= MAX_ENDED {
			let oldest = self.ended.iter().min_by_key(|(_, (_, at))| *at).map(|(k, _)| k.clone());
			if let Some(k) = oldest {
				self.ended.remove(&k);
			}
		}
		self.ended.insert(token.to_string(), (why, now));
	}

	/// Periodic sweep: removes expired sessions and applies the presence rules to every TeamSpeak
	/// session (even without a request from it).
	pub fn sweep(&mut self, view: &PresenceView, now: Instant) {
		self.prune(now);
		let mut cut = Vec::new();
		for (tok, s) in self.live.iter_mut() {
			let Some(uid) = s.uid() else { continue };
			let p = presence(uid, view, now);
			if let Err(why) = s.observe(&p, now) {
				cut.push((tok.clone(), why));
			}
		}
		for (tok, why) in cut {
			self.end(&tok, why, now);
		}
	}

	pub fn remove(&mut self, token: &str) {
		self.live.remove(token);
		self.ended.remove(token);
	}

	/// Password changed: the other password sessions are closed, TeamSpeak sessions stay open.
	pub fn close_other_passwords(&mut self, keep: Option<&str>) {
		self.live.retain(|k, s| s.kind != SessionKind::Password || Some(k.as_str()) == keep);
	}

	#[cfg(test)]
	fn count(&self, pred: impl Fn(&Session) -> bool) -> usize {
		self.live.values().filter(|s| pred(s)).count()
	}
}

// ---------- Caller ----------

#[derive(Debug, Clone)]
pub struct TsIdentity {
	pub uid: String,
	pub clid: Option<u16>,
	/// Channel the person is in (only known while they are present).
	pub channel: Option<u64>,
	pub presence: PresenceKind,
}

/// Who is making the request, recomputed on every request.
#[derive(Debug, Clone)]
pub struct Caller {
	/// Public session identifier (player key in the blind test).
	pub sid: String,
	pub role: Role,
	/// `None` for a password session.
	pub ts: Option<TsIdentity>,
	/// Current TeamSpeak nickname, or "Administrateur".
	pub name: String,
	/// TeamSpeak client is in the bot's channel.
	pub in_channel: bool,
	pub bot_connected: bool,
	/// `bot.admins` is empty: everyone is an administrator for commands.
	pub admins_open: bool,
	/// Access to settings: password session, or explicitly listed administrator.
	configure: bool,
	/// Settings refusal (message specific to the case: member, or empty list).
	settings_refusal: Option<String>,
	/// Language of the request (`Accept-Language`, or the bot language): every message of the
	/// checks below, and of the route that made this caller, uses it.
	pub lang: Lang,
}

/// Right required by a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
	/// Any session.
	Any,
	/// Control the music: be in the bot's channel (except for the password session).
	Control,
	/// Bot administrator.
	Admin,
	/// Administrator and in the bot's channel.
	AdminControl,
	/// Edit a library playlist: administrator, or the person who added it. Without the playlist,
	/// `check` only lets administrators through; routes use `check_playlist` with its author.
	PlaylistEdit,
	/// Settings: password session, or administrator explicitly listed in `bot.admins`.
	Settings,
	/// Password session only.
	Owner,
}

impl Caller {
	/// Caller for a session, given the observed presence (`None` for the password session).
	pub fn new(session: &Session, presence: Option<&Presence>, view: &PresenceView, bot: &BotConfig, lang: Lang) -> Self {
		let bot_connected = view.connected;
		let admins_open = bot.admins.is_empty();
		match &session.kind {
			SessionKind::Password => Self {
				sid: session.sid.clone(),
				role: Role::Owner,
				ts: None,
				name: OWNER_NAME.to_string(),
				in_channel: false,
				bot_connected,
				admins_open,
				configure: true,
				settings_refusal: None,
				lang,
			},
			SessionKind::Ts { uid, name } => {
				let p = presence.cloned().unwrap_or(Presence::Unknown);
				let role = if uid_is_admin(bot, uid) { Role::Admin } else { Role::Member };
				let configure = uid_can_configure(bot, uid);
				let settings_refusal = (!configure).then(|| settings_refusal(bot, uid, lang).message);
				let (clid, channel, name) = match &p {
					Presence::Present { clid, name, channel } => (Some(*clid), Some(*channel), name.clone()),
					_ => (None, None, name.clone()),
				};
				Self {
					sid: session.sid.clone(),
					role,
					in_channel: bot_connected && channel == Some(view.channel_id),
					ts: Some(TsIdentity { uid: uid.clone(), clid, channel, presence: p.kind() }),
					name,
					bot_connected,
					admins_open,
					configure,
					settings_refusal,
					lang,
				}
			}
		}
	}

	pub fn is_owner(&self) -> bool {
		self.role == Role::Owner
	}

	pub fn is_admin(&self) -> bool {
		matches!(self.role, Role::Owner | Role::Admin)
	}

	/// May read and change settings (password session, or listed administrator).
	pub fn can_configure(&self) -> bool {
		self.configure
	}

	/// The person's TeamSpeak UID (`None` for the password session).
	pub fn uid(&self) -> Option<&str> {
		self.ts.as_ref().map(|t| t.uid.as_str())
	}

	pub fn presence(&self) -> PresenceKind {
		self.ts.as_ref().map_or(PresenceKind::Present, |t| t.presence)
	}

	/// May control the music (password session, or present in the channel of the connected bot).
	pub fn can_control(&self) -> bool {
		self.is_owner() || (self.bot_connected && self.presence() == PresenceKind::Present && self.in_channel)
	}

	fn check_control(&self, channel_name: &str) -> Result<(), WebError> {
		if self.is_owner() {
			return Ok(());
		}
		if !self.bot_connected || self.presence() == PresenceKind::Unknown {
			return Err(WebError::bot_offline(self.lang));
		}
		if !self.can_control() {
			return Err(WebError::not_in_channel(channel_name, self.lang));
		}
		Ok(())
	}

	/// Quick check for a route (`channel_name`: name of the bot's channel, for the message). The bot
	/// re-checks against its live state, and that check is authoritative.
	pub fn check(&self, need: Need, channel_name: &str) -> Result<(), WebError> {
		match need {
			Need::Any => Ok(()),
			Need::Owner if self.is_owner() => Ok(()),
			Need::Owner => Err(WebError::forbidden(msg_owner_only(self.lang))),
			Need::Settings if self.configure => Ok(()),
			Need::Settings => Err(WebError::forbidden(
				self.settings_refusal.clone().unwrap_or_else(|| msg_settings_member(self.lang).to_string()),
			)),
			Need::Admin | Need::AdminControl | Need::PlaylistEdit if !self.is_admin() => {
				Err(WebError::forbidden(msg_admin_only(self.lang)))
			}
			Need::Admin | Need::PlaylistEdit => Ok(()),
			Need::Control | Need::AdminControl => self.check_control(channel_name),
		}
	}

	/// May edit a playlist added by `added_by` (see `library::may_edit`).
	pub fn may_edit_playlist(&self, added_by: Option<&AddedBy>) -> bool {
		crate::library::may_edit(self.is_admin(), self.uid(), added_by)
	}

	/// Check for a route that touches a playlist whose author is known: for `Need::PlaylistEdit`, the
	/// person who added it is allowed too; the channel rule does not apply.
	pub fn check_playlist(&self, need: Need, added_by: Option<&AddedBy>) -> Result<(), WebError> {
		match need {
			Need::PlaylistEdit if self.may_edit_playlist(added_by) => Ok(()),
			Need::PlaylistEdit => Err(WebError::forbidden(crate::library::edit_refusal(added_by, self.lang))),
			other => self.check(other, ""),
		}
	}

	/// Move the bot to channel `target`: password session, anywhere; administrator, only to their own
	/// channel.
	pub fn check_join(&self, target: u64) -> Result<(), WebError> {
		self.check(Need::Admin, "")?;
		if self.is_owner() {
			return Ok(());
		}
		if !self.bot_connected || self.presence() == PresenceKind::Unknown {
			return Err(WebError::bot_offline(self.lang));
		}
		match self.ts.as_ref().and_then(|t| t.channel) {
			Some(c) if c == target => Ok(()),
			_ => Err(WebError::forbidden(msg_own_channel(self.lang))),
		}
	}
}

impl From<&Caller> for Editor {
	/// Author of a library addition: their TeamSpeak identifier and current nickname; none for the
	/// password session.
	fn from(c: &Caller) -> Self {
		if c.is_owner() {
			return Editor::owner();
		}
		Editor { uid: c.uid().map(str::to_string), name: c.name.clone(), admin: c.is_admin() }
	}
}

// ---------- Route matrix ----------

/// Dashboard route (or `/api/action` action) that requires a right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
	State,
	Lyrics,
	Play,
	Pause,
	Resume,
	Skip,
	/// Take the current track out of its saved playlist and skip it: the bot additionally checks the
	/// right to edit that playlist.
	Dislike,
	/// Jump to a position in the current track.
	Seek,
	Shuffle,
	Loop,
	Remove,
	Move,
	Stop,
	Clear,
	Volume,
	/// The target channel is additionally checked by `Caller::check_join`.
	Join,
	Settings,
	/// Christmas theme (a setting shared by the whole dashboard).
	Theme,
	ConfigGet,
	ConfigPost,
	Password,
	PlaylistsList,
	PlaylistGet,
	PlaylistImport,
	PlaylistFromQueue,
	PlaylistSync,
	PlaylistRename,
	PlaylistDelete,
	/// Put a removed track back in its playlist.
	PlaylistRestore,
	/// Play a playlist at the end of the queue or next.
	PlaylistPlay,
	/// Play a playlist, replacing the queue.
	PlaylistReplace,
	Stats,
	StatsReset,
	/// Merge two members of the statistics, accept a suggested merge or undo one, and list the
	/// members, suggestions and merges for it.
	StatsMerge,
	/// State of the blind test game.
	BlindView,
	BlindStart,
	BlindJoin,
	BlindGuess,
	/// Skip a round or stop the game: the engine additionally checks the role (game starter,
	/// administrator, password session).
	BlindSkip,
	BlindStop,
	Leaderboard,
	LeaderboardReset,
}

impl Op {
	pub fn need(self) -> Need {
		use Op::*;
		match self {
			State | Lyrics | PlaylistsList | PlaylistGet | Stats | BlindView | Leaderboard => Need::Any,
			// Adding a playlist to the library does not touch the music: anyone, from anywhere.
			PlaylistImport | PlaylistFromQueue => Need::Any,
			Play | Pause | Resume | Skip | Dislike | Seek | Shuffle | Loop | Remove | Move | PlaylistPlay => Need::Control,
			BlindStart | BlindJoin | BlindGuess | BlindSkip | BlindStop => Need::Control,
			Stop | Clear | Volume | PlaylistReplace => Need::AdminControl,
			PlaylistSync | PlaylistRename | PlaylistDelete | PlaylistRestore => Need::PlaylistEdit,
			Join => Need::Admin,
			Settings | Theme | ConfigGet | ConfigPost | StatsReset | StatsMerge | LeaderboardReset => Need::Settings,
			Password => Need::Owner,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const BOT_CHAN: u64 = 1;
	const OTHER_CHAN: u64 = 2;

	fn client(clid: u16, uid: &str, name: &str, channel: u64) -> ClientInfo {
		ClientInfo { clid, uid: uid.into(), name: name.into(), channel }
	}

	fn view(t0: Instant, clients: Vec<ClientInfo>) -> PresenceView {
		PresenceView { connected: true, connected_at: Some(t0), clients, channel_id: BOT_CHAN }
	}

	fn ts(uid: &str) -> SessionKind {
		SessionKind::Ts { uid: uid.into(), name: "Arthur".into() }
	}

	const TTL: Duration = Duration::from_secs(3600);

	#[test]
	fn admins() {
		let mut bot = BotConfig::default();
		assert!(uid_is_admin(&bot, "abc="), "empty list: everyone");
		assert!(!uid_can_configure(&bot, "abc="), "empty list: settings for the password only");
		bot.admins = vec![" abc= ".into()];
		assert!(uid_is_admin(&bot, "abc="));
		assert!(uid_can_configure(&bot, "abc="));
		assert!(!uid_is_admin(&bot, "xyz="));
		assert!(!uid_can_configure(&bot, "xyz="));
		assert!(!uid_is_admin(&bot, "ABC="), "exact comparison");
	}

	#[test]
	fn list_reliable_after_settle() {
		let t0 = Instant::now();
		let v = view(t0, vec![client(7, "u1", "Arthur", BOT_CHAN)]);
		// Right after connecting, the list may be incomplete: no code is sent.
		assert!(!v.reliable(t0));
		assert!(!v.reliable(t0 + SETTLE - Duration::from_millis(1)));
		assert!(v.reliable(t0 + SETTLE));
		assert!(!PresenceView { connected: false, ..v.clone() }.reliable(t0 + SETTLE));
		assert!(!PresenceView { connected_at: None, ..v }.reliable(t0 + SETTLE));
	}

	#[test]
	fn presence_rules() {
		let t0 = Instant::now();
		let later = t0 + Duration::from_secs(10);
		let v = view(t0, vec![client(7, "u1", "Arthur", OTHER_CHAN), client(3, "u2", "Lancelot", OTHER_CHAN)]);
		// List not reliable yet, or bot offline.
		assert_eq!(presence("u1", &v, t0 + Duration::from_secs(4)), Presence::Unknown);
		assert_eq!(presence("u1", &PresenceView { connected_at: None, ..v.clone() }, later), Presence::Unknown);
		assert_eq!(presence("u1", &PresenceView { connected: false, ..v.clone() }, later), Presence::Unknown);
		assert_eq!(presence("u1", &v, later), Presence::Present { clid: 7, name: "Arthur".into(), channel: OTHER_CHAN });
		assert_eq!(presence("u9", &v, later), Presence::Absent);
		// Identity connected twice: the client in the bot's channel first, otherwise the lowest client id.
		let mut two = v.clone();
		two.clients.push(client(9, "u1", "Arthur (2)", BOT_CHAN));
		two.clients.push(client(5, "u1", "Arthur (3)", OTHER_CHAN));
		assert_eq!(presence("u1", &two, later), Presence::Present { clid: 9, name: "Arthur (2)".into(), channel: BOT_CHAN });
		two.clients.retain(|c| c.clid != 9);
		assert_eq!(presence("u1", &two, later), Presence::Present { clid: 5, name: "Arthur (3)".into(), channel: OTHER_CHAN });
	}

	#[test]
	fn sweep_cuts_absent_and_unverifiable() {
		let t0 = Instant::now();
		let mut s = Sessions::default();
		s.open("pw".into(), SessionKind::Password, TTL, t0, Lang::Fr).unwrap();
		s.open("a".into(), ts("u1"), TTL, t0, Lang::Fr).unwrap();
		s.open("b".into(), ts("u2"), TTL, t0, Lang::Fr).unwrap();
		let present = view(t0, vec![client(1, "u1", "Arthur le Roi", BOT_CHAN), client(2, "u2", "Perceval", BOT_CHAN)]);
		let at = |secs: u64| t0 + Duration::from_secs(secs);
		s.sweep(&present, at(10));
		match s.lookup("a", at(10)) {
			Lookup::Live(sess) => assert_eq!(sess.kind, SessionKind::Ts { uid: "u1".into(), name: "Arthur le Roi".into() }),
			other => panic!("{:?}", other),
		}
		// u1 leaves: read-only for 15 s, then closed.
		let gone = view(t0, vec![client(2, "u2", "Perceval", BOT_CHAN)]);
		s.sweep(&gone, at(20));
		assert!(matches!(s.lookup("a", at(20)), Lookup::Live(ref x) if x.absent_since == Some(at(20))));
		s.sweep(&gone, at(35));
		assert!(matches!(s.lookup("a", at(35)), Lookup::Live(_)), "exactly 15 s: still tolerated");
		s.sweep(&gone, at(36));
		match s.lookup("a", at(36)) {
			Lookup::Ended(why) => {
				assert_eq!(why, Ended::Left);
				assert_eq!(
					(why.code(), why.message(Lang::Fr)),
					("ts_left", "Tu as quitté le serveur TeamSpeak : reconnecte-toi.")
				);
			}
			other => panic!("{:?}", other),
		}
		// Back within 15 s: the absence is forgotten.
		s.sweep(&view(t0, vec![]), at(40));
		s.sweep(&present, at(50));
		s.sweep(&view(t0, vec![]), at(60));
		assert!(matches!(s.lookup("b", at(70)), Lookup::Live(_)));
		// Bot offline: 60 s grace period; password sessions are never closed.
		s.sweep(&present, at(70));
		let offline = PresenceView { connected: false, ..present.clone() };
		s.sweep(&offline, at(100));
		s.sweep(&offline, at(160));
		assert!(matches!(s.lookup("b", at(160)), Lookup::Live(ref x) if x.unknown_since == Some(at(100))));
		s.sweep(&offline, at(161));
		match s.lookup("b", at(161)) {
			Lookup::Ended(why) => assert_eq!(
				(why.code(), why.message(Lang::Fr)),
				("ts_left", "Le bot ne peut plus vérifier ta présence sur TeamSpeak : reconnecte-toi quand il sera revenu.")
			),
			other => panic!("{:?}", other),
		}
		// The reason is kept for 2 min, then "login required".
		assert!(matches!(s.lookup("b", at(161 + 119)), Lookup::Ended(..)));
		assert!(matches!(s.lookup("b", at(161 + 120)), Lookup::Missing));
		s.sweep(&offline, at(3000));
		assert!(matches!(s.lookup("pw", at(3000)), Lookup::Live(_)), "password session never cut");
		// Regular expiry.
		assert!(matches!(s.lookup("pw", at(3600)), Lookup::Missing));
	}

	#[test]
	fn observe_on_request() {
		let t0 = Instant::now();
		let mut s = Sessions::default();
		s.open("a".into(), ts("u1"), TTL, t0, Lang::Fr).unwrap();
		let at = |secs: u64| t0 + Duration::from_secs(secs);
		assert!(matches!(s.observe("a", &Presence::Absent, at(1)), Lookup::Live(_)));
		assert!(matches!(s.observe("a", &Presence::Absent, at(17)), Lookup::Ended(Ended::Left)));
		assert!(matches!(s.observe("a", &Presence::Absent, at(18)), Lookup::Ended(Ended::Left)));
		assert!(matches!(s.observe("x", &Presence::Absent, at(18)), Lookup::Missing));
		// A new login with the same cookie clears the reason.
		s.open("a".into(), ts("u1"), TTL, at(20), Lang::Fr).unwrap();
		assert!(matches!(s.lookup("a", at(20)), Lookup::Live(_)));
		s.remove("a");
		assert!(matches!(s.lookup("a", at(20)), Lookup::Missing));
	}

	#[test]
	fn session_caps() {
		let t0 = Instant::now();
		let at = |n: usize| t0 + Duration::from_millis(n as u64);
		let mut s = Sessions::default();
		// 5 sessions per UID: the oldest one of that UID is evicted.
		for i in 0..6 {
			s.open(format!("u1-{}", i), ts("u1"), TTL, at(i), Lang::Fr).unwrap();
		}
		assert_eq!(s.count(|x| x.uid() == Some("u1")), MAX_SESSIONS_PER_UID);
		assert!(matches!(s.lookup("u1-0", at(10)), Lookup::Missing));
		assert!(matches!(s.lookup("u1-1", at(10)), Lookup::Live(_)));
		// 20 password sessions: the oldest password session is evicted.
		for i in 0..21 {
			s.open(format!("pw-{}", i), SessionKind::Password, TTL, at(10 + i), Lang::Fr).unwrap();
		}
		assert_eq!(s.count(|x| x.kind == SessionKind::Password), MAX_PASSWORD_SESSIONS);
		assert!(matches!(s.lookup("pw-0", at(40)), Lookup::Missing));
		assert_eq!(s.count(|x| x.uid() == Some("u1")), MAX_SESSIONS_PER_UID, "no TeamSpeak session evicted");
		// Total reached: new TeamSpeak session refused...
		let mut n = 0;
		while s.live.len() < MAX_SESSIONS {
			s.open(format!("x-{}", n), ts(&format!("x{}", n)), TTL, at(100 + n), Lang::Fr).unwrap();
			n += 1;
		}
		let err = s.open("refus".into(), ts("nouveau"), TTL, at(1000), Lang::Fr).unwrap_err();
		assert_eq!((err.status, err.code), (StatusCode::SERVICE_UNAVAILABLE, Some("too_many_sessions")));
		// ...unless it replaces a session of the same UID (5 already open)...
		s.open("u1-6".into(), ts("u1"), TTL, at(1001), Lang::Fr).unwrap();
		assert_eq!(s.live.len(), MAX_SESSIONS);
		// ...and a password session always gets through, without evicting a TeamSpeak session.
		let ts_before = s.count(|x| x.uid().is_some());
		s.open("pw-new".into(), SessionKind::Password, TTL, at(1002), Lang::Fr).unwrap();
		assert_eq!(s.count(|x| x.uid().is_some()), ts_before);
		assert!(matches!(s.lookup("pw-new", at(1003)), Lookup::Live(_)));
		// Expired sessions free up room.
		assert!(s.open("plus-tard".into(), ts("nouveau"), TTL, t0 + TTL + Duration::from_secs(1), Lang::Fr).is_ok());
	}

	#[test]
	fn password_change_keeps_ts_sessions() {
		let t0 = Instant::now();
		let mut s = Sessions::default();
		s.open("moi".into(), SessionKind::Password, TTL, t0, Lang::Fr).unwrap();
		s.open("autre".into(), SessionKind::Password, TTL, t0, Lang::Fr).unwrap();
		s.open("ts".into(), ts("u1"), TTL, t0, Lang::Fr).unwrap();
		s.close_other_passwords(Some("moi"));
		assert!(matches!(s.lookup("moi", t0), Lookup::Live(_)));
		assert!(matches!(s.lookup("autre", t0), Lookup::Missing));
		assert!(matches!(s.lookup("ts", t0), Lookup::Live(_)));
	}

	#[test]
	fn session_ids() {
		let t0 = Instant::now();
		let mut s = Sessions::default();
		let a = s.open("a".repeat(64), SessionKind::Password, TTL, t0, Lang::Fr).unwrap();
		let b = s.open("b".repeat(64), SessionKind::Password, TTL, t0, Lang::Fr).unwrap();
		assert_eq!(a.len(), 16);
		assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
		assert_ne!(a, b);
		assert!(!"a".repeat(64).contains(&a));
	}

	/// Test caller: role, in the bot's channel or not, presence, bot connected. An administrator is
	/// listed explicitly (see `caller_in` for an empty list).
	fn caller(role: Role, in_channel: bool, presence: PresenceKind, connected: bool) -> Caller {
		let admins: &[&str] = match role {
			Role::Member => &["quelqu-un-d-autre"],
			Role::Admin => &["autre", " u1 "],
			Role::Owner => &[],
		};
		caller_in(role, in_channel, presence, connected, admins)
	}

	fn caller_in(role: Role, in_channel: bool, presence: PresenceKind, connected: bool, admins: &[&str]) -> Caller {
		let t0 = Instant::now();
		let later = t0 + Duration::from_secs(10);
		let bot = BotConfig { admins: admins.iter().map(|a| a.to_string()).collect(), ..Default::default() };
		let chan = if in_channel { BOT_CHAN } else { OTHER_CHAN };
		let clients = match presence {
			PresenceKind::Present => vec![client(4, "u1", "Arthur", chan)],
			_ => vec![],
		};
		let mut v = view(t0, clients);
		v.connected = connected && presence != PresenceKind::Unknown;
		let (kind, p) = if role == Role::Owner {
			v.connected = connected;
			(SessionKind::Password, None)
		} else {
			(ts("u1"), Some(super::presence("u1", &v, later)))
		};
		let session =
			Session { expires: later + TTL, sid: "0".repeat(16), kind, absent_since: None, unknown_since: None, created: t0 };
		let c = Caller::new(&session, p.as_ref(), &v, &bot, Lang::Fr);
		assert_eq!(c.role, role);
		assert_eq!(c.presence(), if role == Role::Owner { PresenceKind::Present } else { presence });
		c
	}

	#[test]
	fn route_matrix() {
		use Op::*;
		use PresenceKind::{Absent as Ab, Present as Pr, Unknown as Un};
		use Role::{Admin as A, Member as M, Owner as O};
		// Expected result: None = allowed, Some(code) = refused.
		let ok: Option<&str> = None;
		let forbidden = Some("forbidden");
		let nic = Some("not_in_channel");
		let off = Some("bot_offline");
		#[rustfmt::skip]
		let table: &[(Op, Role, bool, PresenceKind, Option<&str>)] = &[
			// Read-only: everyone, even outside the channel or absent.
			(State, M, false, Ab, ok), (State, M, false, Un, ok), (Lyrics, M, false, Pr, ok),
			(PlaylistsList, M, false, Pr, ok), (PlaylistGet, M, false, Ab, ok), (Stats, M, false, Pr, ok),
			// Ordinary music actions: in the channel (except for the password session).
			(Play, M, true, Pr, ok), (Play, M, false, Pr, nic), (Play, M, false, Ab, nic), (Play, M, false, Un, off),
			(Pause, A, false, Pr, nic), (Resume, M, true, Pr, ok), (Skip, M, true, Pr, ok), (Shuffle, M, false, Pr, nic),
			(Loop, M, true, Pr, ok), (Remove, M, true, Pr, ok), (Move, A, false, Pr, nic), (PlaylistPlay, M, true, Pr, ok),
			(Play, O, false, Pr, ok), (Skip, O, false, Pr, ok), (PlaylistPlay, O, false, Pr, ok),
			(Seek, M, true, Pr, ok), (Seek, A, false, Pr, nic), (Seek, M, false, Un, off), (Seek, O, false, Pr, ok),
			(Dislike, M, true, Pr, ok), (Dislike, A, false, Pr, nic), (Dislike, M, false, Un, off), (Dislike, O, false, Pr, ok),
			// Restricted music actions: administrator and in the channel.
			(Stop, M, true, Pr, forbidden), (Stop, M, false, Pr, forbidden), (Stop, A, true, Pr, ok), (Stop, A, false, Pr, nic),
			(Clear, A, true, Pr, ok), (Clear, A, true, Un, off), (Volume, A, false, Ab, nic), (Volume, M, true, Pr, forbidden),
			(PlaylistReplace, M, true, Pr, forbidden), (PlaylistReplace, A, true, Pr, ok), (PlaylistReplace, O, false, Pr, ok),
			(Stop, O, false, Pr, ok), (Volume, O, false, Pr, ok),
			// Adding to the library: everyone, no channel rule.
			(PlaylistImport, A, false, Pr, ok), (PlaylistImport, A, false, Un, ok), (PlaylistImport, M, true, Pr, ok),
			(PlaylistImport, M, false, Pr, ok), (PlaylistImport, M, false, Ab, ok), (PlaylistImport, M, false, Un, ok),
			(PlaylistImport, O, false, Pr, ok), (PlaylistFromQueue, A, false, Ab, ok), (PlaylistFromQueue, M, false, Pr, ok),
			(PlaylistFromQueue, M, true, Pr, ok), (PlaylistFromQueue, O, false, Pr, ok),
			// Editing a playlist without knowing its author: administrators, no channel rule (for the person
			// who added it, see `playlist_edit_rights`).
			(PlaylistSync, M, false, Pr, forbidden), (PlaylistRename, A, false, Pr, ok), (PlaylistSync, A, false, Un, ok),
			(PlaylistDelete, M, true, Pr, forbidden), (PlaylistDelete, O, false, Pr, ok),
			(PlaylistRestore, M, true, Pr, forbidden), (PlaylistRestore, A, false, Ab, ok), (PlaylistRestore, O, false, Pr, ok),
			// Settings and resets: password session or listed administrator, no channel rule.
			(Settings, A, false, Pr, ok), (ConfigGet, A, false, Ab, ok), (ConfigPost, A, false, Un, ok),
			(StatsReset, A, true, Pr, ok), (Settings, M, true, Pr, forbidden), (ConfigGet, M, true, Pr, forbidden),
			(ConfigPost, M, true, Pr, forbidden), (StatsReset, M, true, Pr, forbidden),
			(Settings, O, false, Pr, ok), (ConfigGet, O, false, Pr, ok), (ConfigPost, O, false, Pr, ok), (StatsReset, O, false, Pr, ok),
			// Merging members of the statistics: same rights as the reset.
			(StatsMerge, A, false, Ab, ok), (StatsMerge, M, true, Pr, forbidden), (StatsMerge, O, false, Pr, ok),
			// Christmas theme: same rights as the other settings.
			(Theme, A, false, Pr, ok), (Theme, A, false, Ab, ok), (Theme, M, true, Pr, forbidden), (Theme, O, false, Pr, ok),
			// Dashboard password: password session only.
			(Password, A, true, Pr, forbidden), (Password, M, true, Pr, forbidden), (Password, O, false, Pr, ok),
			// Blind test: viewing for everyone, playing in the channel, leaderboard reset like the other settings.
			(BlindView, M, false, Ab, ok), (BlindView, M, false, Un, ok), (Leaderboard, M, false, Pr, ok),
			(BlindStart, M, true, Pr, ok), (BlindStart, M, false, Pr, nic), (BlindStart, A, false, Pr, nic),
			(BlindStart, M, false, Un, off), (BlindStart, O, false, Pr, ok),
			(BlindJoin, M, true, Pr, ok), (BlindJoin, M, false, Pr, nic), (BlindJoin, O, false, Pr, ok),
			(BlindGuess, M, true, Pr, ok), (BlindGuess, M, false, Ab, nic), (BlindGuess, M, true, Un, off),
			(BlindSkip, M, true, Pr, ok), (BlindSkip, A, false, Pr, nic), (BlindStop, M, true, Pr, ok),
			(BlindStop, M, false, Pr, nic), (BlindStop, O, false, Pr, ok),
			(LeaderboardReset, A, false, Pr, ok), (LeaderboardReset, M, true, Pr, forbidden),
			(LeaderboardReset, O, false, Pr, ok),
		];
		for &(op, role, in_channel, presence, expected) in table {
			let c = caller(role, in_channel, presence, true);
			let got = c.check(op.need(), "Taverne").err().and_then(|e| e.code);
			assert_eq!(got, expected, "{:?} by {:?} (in channel: {}, {:?})", op, role, in_channel, presence);
		}
		// Bot offline: the password session still passes the check (the bot answers by itself).
		assert_eq!(caller(O, false, Pr, false).check(Need::Control, "Taverne").err().map(|e| e.code), None);
		assert_eq!(caller(A, true, Un, false).check(Need::AdminControl, "Taverne").unwrap_err().code, off);
		// Messages.
		let e = caller(M, false, Pr, true).check(Need::Control, "Taverne").unwrap_err();
		assert_eq!(e.message, "Rejoins le canal « Taverne » du bot dans TeamSpeak pour interagir avec la musique.");
		assert_eq!(caller(M, true, Pr, true).check(Need::Admin, "").unwrap_err().message, msg_admin_only(Lang::Fr));
		assert_eq!(caller(A, true, Pr, true).check(Need::Owner, "").unwrap_err().message, msg_owner_only(Lang::Fr));
		assert_eq!(caller(M, true, Pr, true).check(Need::Settings, "").unwrap_err().message, msg_settings_member(Lang::Fr));
	}

	/// Editing a playlist (update, rename, delete): administrators and the password session, or the
	/// person who added it; a playlist without a known author stays with the administrators. The
	/// channel rule never applies.
	/// Route, role, in the bot's channel, presence, playlist author, expected code.
	type EditRow<'a> = (Op, Role, bool, PresenceKind, Option<&'a AddedBy>, Option<&'static str>);

	#[test]
	fn playlist_edit_rights() {
		use Op::*;
		use PresenceKind::{Absent as Ab, Present as Pr, Unknown as Un};
		use Role::{Admin as A, Member as M, Owner as O};
		// The test caller has UID u1.
		let mine = AddedBy { uid: "u1".into(), name: "Arthur".into() };
		let theirs = AddedBy { uid: "u2".into(), name: "Perceval".into() };
		let ok: Option<&str> = None;
		let forbidden = Some("forbidden");
		#[rustfmt::skip]
		let table: &[EditRow] = &[
			// The person who added it: from anywhere, even when absent for a few seconds.
			(PlaylistSync, M, false, Pr, Some(&mine), ok), (PlaylistRename, M, true, Pr, Some(&mine), ok),
			(PlaylistDelete, M, false, Ab, Some(&mine), ok), (PlaylistDelete, M, false, Un, Some(&mine), ok),
			(PlaylistRestore, M, false, Pr, Some(&mine), ok), (PlaylistRestore, M, true, Pr, Some(&theirs), forbidden),
			(PlaylistRestore, M, true, Pr, None, forbidden), (PlaylistRestore, A, false, Pr, Some(&theirs), ok),
			// Someone else: refused.
			(PlaylistSync, M, true, Pr, Some(&theirs), forbidden), (PlaylistRename, M, false, Pr, Some(&theirs), forbidden),
			(PlaylistDelete, M, true, Pr, Some(&theirs), forbidden),
			// Playlist with no known author (older entry, or added by the password session): administrators.
			(PlaylistSync, M, true, Pr, None, forbidden), (PlaylistRename, M, true, Pr, None, forbidden),
			(PlaylistDelete, M, true, Pr, None, forbidden),
			(PlaylistSync, A, false, Pr, None, ok), (PlaylistRename, A, false, Pr, Some(&theirs), ok),
			(PlaylistDelete, A, false, Un, Some(&theirs), ok),
			(PlaylistSync, O, false, Pr, None, ok), (PlaylistDelete, O, false, Pr, Some(&theirs), ok),
			// Other routes do not depend on the author.
			(PlaylistPlay, M, false, Pr, Some(&mine), Some("not_in_channel")), (PlaylistGet, M, false, Pr, Some(&theirs), ok),
			(PlaylistReplace, M, true, Pr, Some(&mine), forbidden),
		];
		for &(op, role, in_channel, presence, added_by, expected) in table {
			let c = caller(role, in_channel, presence, true);
			let got = c.check_playlist(op.need(), added_by).err().and_then(|e| e.code);
			assert_eq!(
				got, expected,
				"{:?} by {:?} (in channel: {}, {:?}, author {:?})",
				op, role, in_channel, presence, added_by
			);
		}
		// Messages: the author is named when known.
		let m = caller(M, true, Pr, true);
		assert_eq!(
			m.check_playlist(Need::PlaylistEdit, Some(&theirs)).unwrap_err().message,
			"Réservé aux administrateurs du bot et à Perceval, qui a ajouté cette playlist."
		);
		assert_eq!(m.check_playlist(Need::PlaylistEdit, None).unwrap_err().message, msg_admin_only(Lang::Fr));
		// Empty administrator list: everyone is an administrator, so everyone can edit everything.
		let open = caller_in(Role::Admin, false, Pr, true, &[]);
		assert!(open.check_playlist(Need::PlaylistEdit, Some(&theirs)).is_ok());
		// Author of an addition: UID and nickname of the TeamSpeak session, none for the password session.
		let e = Editor::from(&m);
		assert_eq!((e.uid.as_deref(), e.name.as_str(), e.admin), (Some("u1"), "Arthur", false));
		assert!(Editor::from(&caller(A, false, Pr, true)).admin);
		let o = Editor::from(&caller(O, false, Pr, true));
		assert_eq!((o.uid, o.admin), (None, true));
	}

	/// Empty administrator list: everyone is an administrator for commands, but only the password
	/// session and listed administrators can access the settings.
	#[test]
	fn open_admin_list() {
		use Op::*;
		let c = caller_in(Role::Admin, true, PresenceKind::Present, true, &[]);
		assert!(c.is_admin() && !c.can_configure() && c.admins_open);
		for op in [Stop, Volume, PlaylistImport, PlaylistDelete] {
			assert!(c.check(op.need(), "Taverne").is_ok(), "{:?}", op);
		}
		for op in [Settings, Theme, ConfigGet, ConfigPost, StatsReset, StatsMerge, LeaderboardReset, Password] {
			assert_eq!(c.check(op.need(), "").unwrap_err().code, Some("forbidden"), "{:?}", op);
		}
		let e = c.check(Need::Settings, "").unwrap_err();
		assert!(e.message.starts_with("La liste des administrateurs est vide"), "{}", e.message);
		assert!(e.message.contains("(u1)"), "the identifier is given: {}", e.message);
		assert!(e.message.contains("Réglages › Chat et commandes › Administrateurs"));
		// Listed: access to settings, but not to the dashboard password.
		let listed = caller(Role::Admin, false, PresenceKind::Present, true);
		assert!(listed.can_configure() && !listed.admins_open);
		assert_eq!(listed.check(Need::Owner, "").unwrap_err().message, msg_owner_only(Lang::Fr));
		// Password session: always.
		let o = caller_in(Role::Owner, false, PresenceKind::Present, true, &[]);
		assert!(o.can_configure() && o.check(Need::Settings, "").is_ok());
	}

	#[test]
	fn keeps_self_in_admin_list() {
		let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
		assert!(check_keeps_self("u1", &v(&["u2", "u1"]), Lang::Fr).is_ok());
		assert!(check_keeps_self("u1", &v(&["  u1\t"]), Lang::Fr).is_ok(), "surrounding spaces ignored");
		let e = check_keeps_self("u1", &v(&["u2"]), Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.message.as_str()), (Some("forbidden"), msg_keep_self(Lang::Fr)));
		assert!(check_keeps_self("u1", &[], Lang::Fr).is_err(), "clearing the list also removes the identifier");
		assert!(check_keeps_self("u1", &v(&["U1"]), Lang::Fr).is_err(), "exact comparison");
		assert!(check_keeps_self("u1", &v(&["u1x"]), Lang::Fr).is_err());
		assert!(!uid_is_listed(&v(&["", " "]), ""), "an empty identifier is never listed");
	}

	#[test]
	fn join_rules() {
		let o = caller(Role::Owner, false, PresenceKind::Present, true);
		assert!(o.check_join(OTHER_CHAN).is_ok() && o.check_join(BOT_CHAN).is_ok());
		// Administrator outside the bot's channel: only to their own channel.
		let a = caller(Role::Admin, false, PresenceKind::Present, true);
		assert!(a.check_join(OTHER_CHAN).is_ok());
		let e = a.check_join(99).unwrap_err();
		assert_eq!((e.code, e.message.as_str()), (Some("forbidden"), msg_own_channel(Lang::Fr)));
		assert_eq!(
			caller(Role::Admin, false, PresenceKind::Absent, true).check_join(OTHER_CHAN).unwrap_err().code,
			Some("forbidden")
		);
		assert_eq!(
			caller(Role::Admin, false, PresenceKind::Unknown, true).check_join(OTHER_CHAN).unwrap_err().code,
			Some("bot_offline")
		);
		assert_eq!(
			caller(Role::Member, false, PresenceKind::Present, true).check_join(OTHER_CHAN).unwrap_err().message,
			msg_admin_only(Lang::Fr)
		);
	}

	/// Refusals follow the language of the caller; English ones are plain English.
	#[test]
	fn english_refusals() {
		let mut t = caller(Role::Member, false, PresenceKind::Present, true);
		t.lang = Lang::En;
		let e = t.check(Need::Control, "Tavern").unwrap_err();
		assert_eq!(e.message, "Join the bot's channel \"Tavern\" in TeamSpeak to control the music.");
		let mut texts =
			vec![e.message, t.check(Need::Admin, "").unwrap_err().message, t.check(Need::Owner, "").unwrap_err().message];
		let mut s = Sessions::default();
		let t0 = Instant::now();
		while s.live.len() < MAX_SESSIONS {
			let n = s.live.len();
			s.open(format!("x-{}", n), ts(&format!("x{}", n)), TTL, t0, Lang::En).unwrap();
		}
		texts.push(s.open("y".into(), ts("y"), TTL, t0, Lang::En).unwrap_err().message);
		texts.push(Ended::Left.message(Lang::En).into());
		texts.push(Ended::Unverifiable.message(Lang::En).into());
		for m in &texts {
			crate::i18n::tests::assert_english(m);
		}
		assert_eq!(s.open("y".into(), ts("y"), TTL, t0, Lang::Fr).unwrap_err().message, "Trop de sessions ouvertes.");
	}

	#[test]
	fn caller_identity() {
		let c = caller(Role::Admin, true, PresenceKind::Present, true);
		assert!(c.in_channel && c.can_control() && c.is_admin() && !c.is_owner());
		let ts = c.ts.unwrap();
		assert_eq!((ts.uid.as_str(), ts.clid, ts.channel), ("u1", Some(4), Some(BOT_CHAN)));
		assert_eq!(c.name, "Arthur");
		let absent = caller(Role::Member, false, PresenceKind::Absent, true);
		assert!(!absent.can_control());
		assert_eq!(absent.name, "Arthur", "last known nickname");
		assert_eq!(absent.ts.unwrap().channel, None);
		let o = caller(Role::Owner, false, PresenceKind::Present, false);
		assert!(o.can_control() && o.is_admin() && o.ts.is_none());
		assert_eq!(o.name, OWNER_NAME);
	}
}
