//! Library of imported playlists (YouTube, Spotify, Apple Music, SoundCloud…), saved to
//! `library.json` next to the other data files.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::resolve::{Resolved, Source, TrackInfo};

/// Maximum number of playlists in the library.
pub const MAX_PLAYLISTS: usize = 200;
/// Maximum number of tracks per playlist.
pub const MAX_TRACKS: usize = 5000;
/// Maximum number of links a member may import at once (administrators: 20 from the dashboard,
/// no limit in the chat).
pub const MAX_MEMBER_LINKS: usize = 5;

/// Playlists a member may have added (and not deleted yet).
pub const MAX_MEMBER_PLAYLISTS: usize = 20;
/// Library slots kept for administrators: members cannot fill them.
pub const ADMIN_RESERVED: usize = 20;

/// Refusal of a second simultaneous import by the same member.
pub fn msg_import_busy(l: Lang) -> &'static str {
	tr!(l,
		en: "You already have an import running: wait for it to finish.",
		fr: "Tu as déjà un import en cours : attends qu'il se termine.",
	)
}

/// Refusal of an import while another one runs: another member's, or the administrators' slot.
pub fn msg_import_running(l: Lang) -> &'static str {
	tr!(l,
		en: "An import is already running, wait a few seconds.",
		fr: "Un import est déjà en cours, patiente quelques secondes.",
	)
}

/// Person who added a playlist: they may then edit it, like the administrators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedBy {
	/// TeamSpeak unique identifier.
	pub uid: String,
	/// Nickname at the time of adding (for display).
	pub name: String,
}

/// Who adds or edits a playlist, with their rights.
#[derive(Debug, Clone)]
pub struct Editor {
	/// TeamSpeak unique identifier; `None` for the password login.
	pub uid: Option<String>,
	pub name: String,
	/// Bot administrator, or password login.
	pub admin: bool,
}

impl Editor {
	/// Dashboard password login.
	pub fn owner() -> Self {
		Self { uid: None, name: crate::stats::DASHBOARD_REQUESTER.to_string(), admin: true }
	}

	pub fn may_edit(&self, added_by: Option<&AddedBy>) -> bool {
		may_edit(self.admin, self.uid.as_deref(), added_by)
	}

	/// Author recorded on a new playlist (none for the password login).
	fn added_by(&self) -> Option<AddedBy> {
		let uid = self.uid.as_deref().map(str::trim).filter(|u| !u.is_empty())?;
		let name: String = self.name.chars().filter(|c| !c.is_control()).collect();
		Some(AddedBy { uid: uid.to_string(), name: crate::text::truncate(name.trim(), 100) })
	}
}

/// The session with identifier `uid` added this playlist.
pub fn is_adder(uid: Option<&str>, added_by: Option<&AddedBy>) -> bool {
	matches!((uid.map(str::trim), added_by), (Some(u), Some(a)) if !u.is_empty() && a.uid == u)
}

/// Editing a playlist (rename, delete, update from its link): administrators and the password
/// login, or the person who added it. A playlist without a known author (added before the bot
/// recorded authors, or with the password) stays with the administrators.
pub fn may_edit(admin: bool, uid: Option<&str>, added_by: Option<&AddedBy>) -> bool {
	admin || is_adder(uid, added_by)
}

/// Reason for refusing to edit a playlist.
pub fn edit_refusal(added_by: Option<&AddedBy>, l: Lang) -> String {
	match added_by {
		Some(a) => tr!(l,
			en: format!("Reserved for bot administrators and {}, who added this playlist.", a.name),
			fr: format!("Réservé aux administrateurs du bot et à {}, qui a ajouté cette playlist.", a.name),
		),
		None => crate::access::msg_admin_only(l).to_string(),
	}
}

/// Refused re-import of a link already in the library.
fn update_refusal(p: &Playlist, l: Lang) -> String {
	match &p.added_by {
		Some(a) => tr!(l,
			en: format!(
				"already in the library (\"{}\"): only the bot administrators and {}, who added it, can update it.",
				p.name, a.name
			),
			fr: format!(
				"déjà dans la bibliothèque (« {} ») : seuls les administrateurs du bot et {}, qui l'a ajoutée, peuvent la mettre à jour.",
				p.name, a.name
			),
		),
		None => tr!(l,
			en: format!("already in the library (\"{}\"): only the bot administrators can update it.", p.name),
			fr: format!("déjà dans la bibliothèque (« {} ») : seuls les administrateurs du bot peuvent la mettre à jour.", p.name),
		),
	}
}

fn msg_not_found(l: Lang) -> &'static str {
	tr!(l, en: "playlist not found.", fr: "playlist introuvable.")
}

/// Restoring a track that is no longer in the removed list (already restored).
fn msg_not_removed(l: Lang) -> &'static str {
	tr!(l,
		en: "This track is no longer in the removed list.",
		fr: "Ce titre n'est plus dans la liste des titres retirés.",
	)
}

/// Putting a track back in a playlist that already holds `MAX_TRACKS` tracks.
fn msg_playlist_full(l: Lang) -> String {
	tr!(l,
		en: format!("The playlist is full ({} tracks).", MAX_TRACKS),
		fr: format!("La playlist est pleine ({} titres).", MAX_TRACKS),
	)
}

/// Removing a track from a playlist from which `MAX_TRACKS` tracks were already removed.
fn msg_removed_full(l: Lang) -> String {
	tr!(l,
		en: format!("{} tracks were already removed from this playlist: put some back first.", MAX_TRACKS),
		fr: format!("{} titres ont déjà été retirés de cette playlist : remettez-en d'abord.", MAX_TRACKS),
	)
}

/// Stable identity of a track, kept when its playlist is updated from its source: the track id for
/// Spotify, Apple Music and YouTube links (whatever the address variant or share parameters), the
/// link without its fragment otherwise, and the folded search for a track without a link. The
/// duration and the ISRC are left out: they differ between the ways a Spotify playlist is read.
pub fn track_key(t: &TrackInfo) -> String {
	let url = t.link.as_deref().or(match &t.source {
		Source::Url(u) => Some(u.as_str()),
		Source::Search { .. } => None,
	});
	match url.map(str::trim).filter(|u| !u.is_empty()) {
		Some(u) => url_key(u),
		None => match &t.source {
			Source::Search { query, .. } => format!("search:{}", crate::text::fold(query)),
			Source::Url(_) => format!("title:{}", crate::text::fold(&t.title)),
		},
	}
}

fn url_key(u: &str) -> String {
	if let Some(l) = crate::spotify::parse_link(u) {
		return match l.kind {
			crate::spotify::Kind::Track => format!("spotify:{}", l.id),
			_ => format!("url:{}", l.url()),
		};
	}
	if let Some(crate::apple::Link { kind: crate::apple::Kind::Song(id), .. }) = crate::apple::parse_link(u) {
		return format!("apple:{}", id);
	}
	if let Some(id) = youtube_id(u) {
		return format!("youtube:{}", id);
	}
	let u = u.split('#').next().unwrap_or(u);
	let (scheme, rest) = u.split_once("://").unwrap_or(("", u));
	let (host, path) = rest.split_once(['/', '?']).map_or((rest, ""), |(h, _)| (h, &rest[h.len()..]));
	let host = host.to_ascii_lowercase();
	// SoundCloud share parameters ("si", "in", "utm_*") say nothing about the track.
	let path = if host.ends_with("soundcloud.com") { path.split('?').next().unwrap_or(path) } else { path };
	let path = path.trim_end_matches('/');
	format!("url:{}://{}{}", scheme.to_ascii_lowercase(), host.trim_start_matches("www.").trim_start_matches("m."), path)
}

/// Video id of a YouTube or YouTube Music link (`watch?v=`, `youtu.be/`, `shorts/`, `embed/`,
/// `live/`).
fn youtube_id(u: &str) -> Option<&str> {
	let rest = u.split_once("://").map_or(u, |(_, r)| r);
	let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
	let host = host.to_ascii_lowercase();
	let host = host.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.");
	let id = match host {
		"youtu.be" => path.strip_prefix('/').map(|p| p.split(['?', '#', '/']).next().unwrap_or(p)),
		"youtube.com" | "youtube-nocookie.com" => {
			let (p, query) = path.split_once('?').unwrap_or((path, ""));
			let query = query.split('#').next().unwrap_or(query);
			query.split('&').find_map(|kv| kv.strip_prefix("v=")).or_else(|| {
				["/shorts/", "/embed/", "/live/", "/v/"]
					.iter()
					.find_map(|pre| p.strip_prefix(pre))
					.map(|id| id.split(['/', '#']).next().unwrap_or(id))
			})
		}
		_ => None,
	}?;
	(id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then_some(id)
}

/// Track taken out of a playlist because someone did not like it: it stays out when the playlist
/// is updated from its source, until it is restored.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovedTrack {
	/// `track_key` of the track.
	pub key: String,
	pub track: TrackInfo,
	/// When it was removed (Unix seconds).
	pub at: u64,
	/// Nickname of whoever removed it (never their UID).
	#[serde(default)]
	pub by: Option<String>,
	/// Position it had in the playlist, to put it back there.
	#[serde(default)]
	pub pos: usize,
}

/// Leaves out of `tracks` those removed from the playlist.
fn drop_removed(removed: &[RemovedTrack], tracks: &mut Vec<TrackInfo>) {
	if removed.is_empty() {
		return;
	}
	let keys: std::collections::HashSet<&str> = removed.iter().map(|r| r.key.as_str()).collect();
	tracks.retain(|t| !keys.contains(track_key(t).as_str()));
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
	pub id: String,
	pub name: String,
	/// Original link (empty for a playlist created from the queue).
	pub source_url: String,
	/// `youtube`, `spotify`, `apple`, `soundcloud`, `file` (saved from the queue) or `autre`
	/// (other).
	pub source: String,
	pub imported_at: u64,
	pub updated_at: u64,
	pub tracks: Vec<TrackInfo>,
	/// Person who added it (missing on playlists added before the bot recorded it, and on those
	/// added with the password).
	#[serde(default)]
	pub added_by: Option<AddedBy>,
	/// Tracks removed from it (oldest first): left out of every update from its source until they
	/// are restored. Holds nicknames only, it is sent as-is to the browser.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub removed: Vec<RemovedTrack>,
}

/// Author as sent to the browser: their nickname only, the UID never leaves the server.
#[derive(Serialize)]
struct PublicAdder<'a> {
	name: &'a str,
}

fn public_adder<S: serde::Serializer>(a: &Option<AddedBy>, s: S) -> Result<S::Ok, S::Error> {
	a.as_ref().map(|a| PublicAdder { name: &a.name }).serialize(s)
}

/// Summary shown in lists (without the tracks).
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
	pub id: String,
	pub name: String,
	pub source_url: String,
	pub source: String,
	pub imported_at: u64,
	pub updated_at: u64,
	pub count: usize,
	pub duration: u64,
	/// Tracks imported with their metadata (track name, artists or channel).
	pub with_meta: usize,
	/// Sent without the UID (nickname only).
	#[serde(serialize_with = "public_adder")]
	pub added_by: Option<AddedBy>,
	/// The viewing session added it (see `seen_by`).
	pub mine: bool,
	/// Tracks removed from it (`Playlist::removed`).
	pub removed_count: usize,
}

impl Summary {
	/// Summary as seen by the session with identifier `uid`: tells whether it added the playlist.
	pub fn seen_by(mut self, uid: Option<&str>) -> Self {
		self.mine = is_adder(uid, self.added_by.as_ref());
		self
	}
}

impl Playlist {
	pub fn summary(&self) -> Summary {
		Summary {
			id: self.id.clone(),
			name: self.name.clone(),
			source_url: self.source_url.clone(),
			source: self.source.clone(),
			imported_at: self.imported_at,
			updated_at: self.updated_at,
			count: self.tracks.len(),
			duration: self.tracks.iter().filter_map(|t| t.duration).sum(),
			with_meta: self.tracks.iter().filter(|t| t.meta.is_some()).count(),
			added_by: self.added_by.clone(),
			mine: false,
			removed_count: self.removed.len(),
		}
	}

	/// Full playlist as sent to the session with identifier `uid`: the author without their UID,
	/// and whether this session added it.
	pub fn public_view(&self, uid: Option<&str>) -> serde_json::Value {
		let mut v = serde_json::to_value(self).unwrap_or_default();
		if let Some(o) = v.as_object_mut() {
			o.insert("added_by".into(), serde_json::json!(self.added_by.as_ref().map(|a| PublicAdder { name: &a.name })));
			o.insert("mine".into(), is_adder(uid, self.added_by.as_ref()).into());
		}
		v
	}
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Data {
	playlists: Vec<Playlist>,
}

/// New playlist refused: library full; for a member, also the last slots (kept for the
/// administrators) and more than `MAX_MEMBER_PLAYLISTS` playlists in their name.
fn add_refusal(data: &Data, by: &Editor, l: Lang) -> Option<String> {
	let n = data.playlists.len();
	if n >= MAX_PLAYLISTS {
		return Some(tr!(l,
			en: format!("the library is full ({} playlists).", MAX_PLAYLISTS),
			fr: format!("la bibliothèque est pleine ({} playlists).", MAX_PLAYLISTS),
		));
	}
	if by.admin {
		return None;
	}
	if n >= MAX_PLAYLISTS - ADMIN_RESERVED {
		return Some(
			tr!(l,
				en: "the library is almost full: only the bot administrators can still add playlists.",
				fr: "la bibliothèque est presque pleine : seuls les administrateurs du bot peuvent encore ajouter des playlists.",
			)
			.into(),
		);
	}
	let mine = data.playlists.iter().filter(|p| is_adder(by.uid.as_deref(), p.added_by.as_ref())).count();
	if mine >= MAX_MEMBER_PLAYLISTS {
		return Some(tr!(l,
			en: format!("you have already added {} playlists: delete one before adding another.", MAX_MEMBER_PLAYLISTS),
			fr: format!(
				"tu as déjà ajouté {} playlists : supprimes-en une avant d'en ajouter une autre.",
				MAX_MEMBER_PLAYLISTS
			),
		));
	}
	None
}

pub struct Library {
	path: PathBuf,
	data: Mutex<Data>,
	/// Member whose import or update from a link is running (only one at a time).
	importing: Mutex<Option<String>>,
}

/// A member's running import: the slot is freed at the end, even on error.
pub struct ImportTicket {
	lib: Arc<Library>,
}

impl Drop for ImportTicket {
	fn drop(&mut self) {
		*self.lib.importing.lock().unwrap() = None;
	}
}

/// Member imports (dashboard and chat alike): one at a time, since each one runs yt-dlp or
/// queries the sites. Administrators are not subject to it and keep their own slot on the
/// dashboard. `Err`: reason for the refusal.
pub fn import_guard(lib: &Arc<Library>, by: &Editor, l: Lang) -> Result<Option<ImportTicket>, &'static str> {
	if by.admin {
		return Ok(None);
	}
	let key = match by.uid.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
		Some(u) => format!("uid:{}", u),
		None => format!("nom:{}", by.name),
	};
	let mut running = lib.importing.lock().unwrap();
	match running.as_deref() {
		Some(k) if k == key => Err(msg_import_busy(l)),
		Some(_) => Err(msg_import_running(l)),
		None => {
			*running = Some(key);
			Ok(Some(ImportTicket { lib: lib.clone() }))
		}
	}
}

/// Number of links in a single import: limited for members.
pub fn check_link_count(by: &Editor, n: usize, l: Lang) -> Result<(), String> {
	if !by.admin && n > MAX_MEMBER_LINKS {
		return Err(tr!(l,
			en: format!("{} links at most at a time.", MAX_MEMBER_LINKS),
			fr: format!("{} liens maximum à la fois.", MAX_MEMBER_LINKS),
		));
	}
	Ok(())
}

pub fn now() -> u64 {
	std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Origin of a link (for display and statistics).
pub fn source_of(url: &str) -> &'static str {
	let l = url.to_ascii_lowercase();
	if l.contains("youtube.com/") || l.contains("youtu.be/") {
		"youtube"
	} else if l.contains("spotify.com/") || l.starts_with("spotify:") || l.contains("spotify.link/") {
		"spotify"
	} else if l.contains("music.apple.com/") || l.contains("itunes.apple.com/") {
		"apple"
	} else if l.contains("soundcloud.com/") {
		"soundcloud"
	} else {
		"autre"
	}
}

/// Origin of a track: its link, otherwise (search) YouTube.
pub fn source_of_track(t: &TrackInfo) -> &'static str {
	match (&t.link, &t.source) {
		(Some(l), _) => source_of(l),
		(None, Source::Url(u)) => source_of(u),
		(None, Source::Search { .. }) => "youtube",
	}
}

/// Refuses an update that would make a playlist shrink sharply (partial result from a struggling
/// site): better to keep the old list than to lose tracks without noticing.
fn check_not_shrunk(old: usize, new: usize, l: Lang) -> Result<(), String> {
	if old > 5 && new < old / 2 {
		return Err(tr!(l,
			en: format!(
				"the source returned only {} of {} tracks: update cancelled as a precaution (try again later, \
				 or delete and import the playlist again if it really got shorter).",
				new, old
			),
			fr: format!(
				"la source n'a renvoyé que {} titre(s) sur {} : mise à jour annulée par précaution (réessaie plus tard, \
				 ou supprime puis réimporte la playlist si elle a vraiment rétréci).",
				new, old
			),
		));
	}
	Ok(())
}

/// Refuses to replace a playlist with a partially read list (struggling site) shorter than the
/// one already saved: retrying later will fetch it in full.
fn check_complete(old: usize, new: usize, in_part: bool, l: Lang) -> Result<(), String> {
	if in_part && new < old {
		return Err(tr!(l,
			en: format!(
				"the source could only be read in part ({} of the {} saved tracks): update cancelled, \
				 the old list is kept. Try again later.",
				new, old
			),
			fr: format!(
				"la source n'a pu être lue qu'en partie ({} titre(s) sur les {} enregistrés) : mise à jour annulée, \
				 l'ancienne liste est gardée. Réessaie plus tard.",
				new, old
			),
		));
	}
	Ok(())
}

/// Note added to the result of an incomplete import or update.
pub fn incomplete_note(truncated: bool, partial: bool, l: Lang) -> String {
	if partial {
		tr!(l,
			en: " Incomplete list: only part of the tracks could be read.",
			fr: " Liste incomplète : seule une partie des titres a pu être lue.",
		)
		.into()
	} else if truncated {
		tr!(l,
			en: format!(" Limit of {} tracks reached: the rest of the list was not imported.", MAX_TRACKS),
			fr: format!(" Limite de {} titres atteinte : la suite de la liste n'a pas été importée.", MAX_TRACKS),
		)
	} else {
		String::new()
	}
}

/// Canonical form of a playlist link, to recognise the same content shared several times
/// (`si=` share parameters, address variants, video played within a playlist…).
pub fn canonical_url(url: &str) -> String {
	let url = url.trim();
	if let Some(l) = crate::spotify::parse_link(url) {
		return l.url();
	}
	let lower = url.to_ascii_lowercase();
	let is_youtube = lower.contains("youtube.com/") || lower.contains("youtu.be/");
	if is_youtube {
		// list=ID → playlist page (except automatic "RD…" mixes, which belong to a single
		// video).
		if let Some(list) =
			url.split(['?', '&']).find_map(|kv| kv.strip_prefix("list=")).map(|v| v.split(['#', '&']).next().unwrap_or(v)).filter(
				|v| !v.is_empty() && !v.starts_with("RD") && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
			) {
			return format!("https://www.youtube.com/playlist?list={}", list);
		}
	}
	if crate::apple::parse_link(url).is_some() {
		// Without the share parameters, except "i=" (a specific track of an album).
		let (base, query) = url.split_once('?').unwrap_or((url, ""));
		let keep: Vec<&str> = query.split('&').filter(|kv| kv.starts_with("i=")).collect();
		return if keep.is_empty() { base.to_string() } else { format!("{}?{}", base, keep.join("&")) };
	}
	url.split('#').next().unwrap_or(url).to_string()
}

/// Name saved for a playlist (control characters removed, 100 characters at most); an empty
/// name gets a default one in `l` (the language of whoever names it).
fn clean_name(name: &str, l: Lang) -> String {
	let n: String = name.chars().filter(|c| !c.is_control()).collect();
	let n = n.trim();
	let n = if n.is_empty() { tr!(l, en: "Untitled playlist", fr: "Playlist sans nom") } else { n };
	crate::text::truncate(n, 100)
}

impl Library {
	pub fn load(path: &Path) -> Self {
		let data = match std::fs::read_to_string(path) {
			Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
				tracing::warn!("{} unreadable ({}): starting with an empty library", path.display(), e);
				let _ = std::fs::copy(path, path.with_extension("json.bak"));
				Data::default()
			}),
			Err(_) => Data::default(),
		};
		let mut data = data;
		for p in &mut data.playlists {
			if !p.source_url.is_empty() {
				p.source_url = canonical_url(&p.source_url);
			}
		}
		Self { path: path.to_path_buf(), data: Mutex::new(data), importing: Mutex::new(None) }
	}

	fn save(&self, data: &Data, l: Lang) -> Result<(), String> {
		let tmp = self.path.with_extension("tmp");
		let res = serde_json::to_vec(data)
			.map_err(|e| e.to_string())
			.and_then(|b| crate::settings::write_private(&tmp, &b).map_err(|e| e.to_string()))
			.and_then(|_| std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string()));
		res.map_err(|e| {
			tracing::warn!("Could not save {}: {}", self.path.display(), e);
			tr!(l, en: "could not save the playlist library.", fr: "impossible d’enregistrer les playlists.").to_string()
		})
	}

	/// Keep the previous playlist until the file has been replaced. The caller holds the
	/// library lock throughout, so readers never see an edit that failed to reach disk.
	fn save_edit(&self, data: &mut Data, index: usize, previous: Playlist, l: Lang) -> Result<(), String> {
		if let Err(e) = self.save(data, l) {
			data.playlists[index] = previous;
			return Err(e);
		}
		Ok(())
	}

	pub fn list(&self) -> Vec<Summary> {
		self.data.lock().unwrap().playlists.iter().map(Playlist::summary).collect()
	}

	pub fn get(&self, id: &str) -> Option<Playlist> {
		self.data.lock().unwrap().playlists.iter().find(|p| p.id == id).cloned()
	}

	/// Name and author of a playlist, without copying its tracks.
	pub fn meta(&self, id: &str) -> Option<(String, Option<AddedBy>)> {
		self.data.lock().unwrap().playlists.iter().find(|p| p.id == id).map(|p| (p.name.clone(), p.added_by.clone()))
	}

	/// Finds a playlist by its number (1 = first) or its name (exact, then partial).
	pub fn find(&self, query: &str) -> Option<Playlist> {
		let data = self.data.lock().unwrap();
		let q = query.trim().to_lowercase();
		// A number first means a position in the list, otherwise a name ("2024"…).
		if let Some(p) = q.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| data.playlists.get(i)) {
			return Some(p.clone());
		}
		data.playlists
			.iter()
			.find(|p| p.name.to_lowercase() == q)
			.or_else(|| data.playlists.iter().find(|p| p.name.to_lowercase().contains(&q)))
			.cloned()
	}

	/// Reason for refusing to add a new playlist for `by`, or `None`.
	pub fn add_refusal(&self, by: &Editor, l: Lang) -> Option<String> {
		add_refusal(&self.data.lock().unwrap(), by, l)
	}

	/// Playlist imported from this link (canonical form).
	pub fn by_url(&self, url: &str) -> Option<Playlist> {
		if url.is_empty() {
			return None;
		}
		self.data.lock().unwrap().playlists.iter().find(|p| p.source_url == url).cloned()
	}

	/// Saves a playlist imported by `by`. If this link was already imported, the playlist is
	/// updated, provided `by` may edit it. Returns the summary and `true` if it was just created.
	pub fn import(&self, url: &str, name: Option<&str>, res: Resolved, by: &Editor, l: Lang) -> Result<(Summary, bool), String> {
		if res.tracks.is_empty() {
			return Err(tr!(l, en: "no tracks found.", fr: "aucun titre trouvé.").into());
		}
		let in_part = res.read_in_part(MAX_TRACKS);
		let mut tracks = res.tracks;
		let name = clean_name(
			name.filter(|n| !n.trim().is_empty()).or(res.collection.as_deref()).unwrap_or_else(|| {
				if tracks.len() == 1 {
					&tracks[0].title
				} else {
					tr!(l, en: "Imported playlist", fr: "Playlist importée")
				}
			}),
			l,
		);
		let mut data = self.data.lock().unwrap();
		let t = now();
		if let Some(index) = data.playlists.iter().position(|p| !url.is_empty() && p.source_url == url) {
			let p = &mut data.playlists[index];
			if !by.may_edit(p.added_by.as_ref()) {
				return Err(update_refusal(p, l));
			}
			// Removed tracks stay out, and do not count as missing.
			drop_removed(&p.removed, &mut tracks);
			tracks.truncate(MAX_TRACKS);
			check_complete(p.tracks.len(), tracks.len(), in_part, l)?;
			check_not_shrunk(p.tracks.len(), tracks.len(), l)?;
			let previous = p.clone();
			p.tracks = tracks;
			p.updated_at = t;
			let s = p.summary().seen_by(by.uid.as_deref());
			self.save_edit(&mut data, index, previous, l)?;
			return Ok((s, false));
		}
		if let Some(e) = add_refusal(&data, by, l) {
			return Err(e);
		}
		tracks.truncate(MAX_TRACKS);
		let p = Playlist {
			id: crate::auth::random_token()[..12].to_string(),
			name,
			source_url: url.to_string(),
			source: if url.is_empty() { "file".into() } else { source_of(url).into() },
			imported_at: t,
			updated_at: t,
			tracks,
			added_by: by.added_by(),
			removed: Vec::new(),
		};
		let s = p.summary().seen_by(by.uid.as_deref());
		data.playlists.push(p);
		if let Err(e) = self.save(&data, l) {
			data.playlists.pop();
			return Err(e);
		}
		Ok((s, true))
	}

	/// Replaces the tracks of a playlist (resync).
	pub fn replace_tracks(&self, id: &str, res: Resolved, l: Lang) -> Result<Summary, String> {
		if res.tracks.is_empty() {
			return Err(tr!(l,
				en: "the source no longer has any readable track.",
				fr: "la source ne contient plus aucun titre lisible.",
			)
			.into());
		}
		let in_part = res.read_in_part(MAX_TRACKS);
		let mut tracks = res.tracks;
		let mut data = self.data.lock().unwrap();
		let index = data.playlists.iter().position(|p| p.id == id).ok_or(msg_not_found(l))?;
		let p = &mut data.playlists[index];
		// Checked under the lock: a track removed while the source was being read stays out too.
		drop_removed(&p.removed, &mut tracks);
		tracks.truncate(MAX_TRACKS);
		check_complete(p.tracks.len(), tracks.len(), in_part, l)?;
		check_not_shrunk(p.tracks.len(), tracks.len(), l)?;
		let previous = p.clone();
		p.tracks = tracks;
		p.updated_at = now();
		let s = p.summary();
		self.save_edit(&mut data, index, previous, l)?;
		Ok(s)
	}

	pub fn rename(&self, id: &str, name: &str, l: Lang) -> Result<Summary, String> {
		let mut data = self.data.lock().unwrap();
		let index = data.playlists.iter().position(|p| p.id == id).ok_or(msg_not_found(l))?;
		let p = &mut data.playlists[index];
		let previous = p.clone();
		p.name = clean_name(name, l);
		p.updated_at = now();
		let s = p.summary();
		self.save_edit(&mut data, index, previous, l)?;
		Ok(s)
	}

	/// Takes `info` out of playlist `id` for good (every copy of it), on behalf of `by` (nickname):
	/// it stays out of the updates from the source until it is restored. Removing it again changes
	/// nothing. Returns the playlist name.
	pub fn remove_track(&self, id: &str, info: &TrackInfo, by: &str, l: Lang) -> Result<String, String> {
		let key = track_key(info);
		let mut data = self.data.lock().unwrap();
		let index = data.playlists.iter().position(|p| p.id == id).ok_or(msg_not_found(l))?;
		let p = &mut data.playlists[index];
		let pos = p.tracks.iter().position(|t| track_key(t) == key);
		let track = pos.map_or_else(|| info.clone(), |i| p.tracks[i].clone());
		let known = p.removed.iter().any(|r| r.key == key);
		// Past the limit, an old entry would have to go and its track would come back with the next
		// update: refused instead.
		if !known && p.removed.len() >= MAX_TRACKS {
			return Err(msg_removed_full(l));
		}
		let previous = p.clone();
		p.tracks.retain(|t| track_key(t) != key);
		if !known {
			let by: String = by.chars().filter(|c| !c.is_control()).collect();
			let by = crate::text::truncate(by.trim(), 100);
			p.removed.push(RemovedTrack { key, track, at: now(), by: Some(by), pos: pos.unwrap_or(p.tracks.len()) });
		}
		p.updated_at = now();
		let name = p.name.clone();
		self.save_edit(&mut data, index, previous, l)?;
		Ok(name)
	}

	/// Puts a removed track (`key`: its `track_key`) back at its old position in playlist `id`; it
	/// is no longer left out of the updates from the source. Returns its title and the playlist name.
	pub fn restore_track(&self, id: &str, key: &str, l: Lang) -> Result<(String, String), String> {
		let mut data = self.data.lock().unwrap();
		let index = data.playlists.iter().position(|p| p.id == id).ok_or(msg_not_found(l))?;
		let p = &mut data.playlists[index];
		let i = p.removed.iter().position(|r| r.key == key).ok_or(msg_not_removed(l))?;
		let present = p.tracks.iter().any(|t| track_key(t) == key);
		// Checked before taking it out of the removed list, so that it is not lost.
		if !present && p.tracks.len() >= MAX_TRACKS {
			return Err(msg_playlist_full(l));
		}
		let previous = p.clone();
		let r = p.removed.remove(i);
		let title = r.track.title.clone();
		if !present {
			let at = r.pos.min(p.tracks.len());
			p.tracks.insert(at, r.track);
		}
		p.updated_at = now();
		let name = p.name.clone();
		self.save_edit(&mut data, index, previous, l)?;
		Ok((title, name))
	}

	/// Tests: fills the removed list of playlist `id` up to the limit with made-up tracks.
	#[cfg(test)]
	pub(crate) fn fill_removed(&self, id: &str) {
		let mut data = self.data.lock().unwrap();
		let p = data.playlists.iter_mut().find(|p| p.id == id).unwrap();
		while p.removed.len() < MAX_TRACKS {
			let t = TrackInfo {
				title: format!("gone{}", p.removed.len()),
				source: Source::Url(format!("https://youtu.be/gone{}", p.removed.len())),
				duration: None,
				link: None,
				meta: None,
			};
			p.removed.push(RemovedTrack { key: track_key(&t), track: t, at: 0, by: None, pos: 0 });
		}
	}

	pub fn delete(&self, id: &str, l: Lang) -> Result<String, String> {
		let mut data = self.data.lock().unwrap();
		let pos = data.playlists.iter().position(|p| p.id == id).ok_or(msg_not_found(l))?;
		let p = data.playlists.remove(pos);
		if let Err(e) = self.save(&data, l) {
			data.playlists.insert(pos, p);
			return Err(e);
		}
		Ok(p.name)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn track(t: &str) -> TrackInfo {
		TrackInfo {
			title: t.into(),
			source: Source::Url(format!("https://youtu.be/{}", t)),
			duration: Some(100),
			link: None,
			meta: None,
		}
	}

	#[test]
	fn import_update_rename_delete() {
		let dir = std::env::temp_dir().join(format!("lib-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("library.json");
		let lib = Library::load(&path);
		let res = Resolved { tracks: vec![track("a"), track("b")], collection: Some("Ma playlist".into()), truncated: false };
		let (s, created) = lib.import("https://www.youtube.com/playlist?list=X", None, res, &Editor::owner(), Lang::Fr).unwrap();
		assert!(created);
		assert_eq!(s.name, "Ma playlist");
		assert_eq!(s.source, "youtube");
		assert_eq!(s.count, 2);
		assert_eq!(s.duration, 200);
		assert_eq!(s.with_meta, 0);
		// Re-importing the same link: update, no duplicate.
		let res = Resolved { tracks: vec![track("c")], collection: Some("Ma playlist".into()), truncated: false };
		let (s2, created) = lib.import("https://www.youtube.com/playlist?list=X", None, res, &Editor::owner(), Lang::Fr).unwrap();
		assert!(!created);
		assert_eq!(s2.id, s.id);
		assert_eq!(lib.list().len(), 1);
		// Persistence.
		let lib2 = Library::load(&path);
		assert_eq!(lib2.get(&s.id).unwrap().tracks.len(), 1);
		assert_eq!(lib2.find("1").unwrap().id, s.id);
		assert_eq!(lib2.find("ma play").unwrap().id, s.id);
		lib2.rename(&s.id, "  Nouveau nom \u{7} ", Lang::Fr).unwrap();
		assert_eq!(lib2.get(&s.id).unwrap().name, "Nouveau nom");
		assert_eq!(lib2.delete(&s.id, Lang::Fr).unwrap(), "Nouveau nom");
		assert!(lib2.list().is_empty());
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn canonical_links() {
		assert_eq!(
			canonical_url("https://open.spotify.com/intl-fr/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc"),
			"https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"
		);
		assert_eq!(
			canonical_url("https://www.youtube.com/watch?v=abc&list=PLxyz_12-3&index=4&si=q"),
			"https://www.youtube.com/playlist?list=PLxyz_12-3"
		);
		assert_eq!(canonical_url("https://music.youtube.com/playlist?list=PLabc"), "https://www.youtube.com/playlist?list=PLabc");
		assert_eq!(
			canonical_url("https://www.youtube.com/watch?v=abc&list=RDabc"),
			"https://www.youtube.com/watch?v=abc&list=RDabc"
		);
		assert_eq!(
			canonical_url("https://music.apple.com/fr/playlist/x/pl.123?l=en&ls=1"),
			"https://music.apple.com/fr/playlist/x/pl.123"
		);
		assert_eq!(canonical_url("https://music.apple.com/fr/album/x/1?i=2&ls=1"), "https://music.apple.com/fr/album/x/1?i=2");
	}

	#[test]
	fn summary_counts_meta() {
		let mut with = track("m");
		with.meta = Some(crate::resolve::TrackMeta { track: Some("T".into()), artists: vec!["A".into()], channel: None });
		let p = Playlist {
			id: "x".into(),
			name: "P".into(),
			source_url: String::new(),
			source: "file".into(),
			imported_at: 0,
			updated_at: 0,
			tracks: vec![track("a"), with, track("b")],
			added_by: None,
			removed: Vec::new(),
		};
		assert_eq!(p.summary().with_meta, 1);
		// Files saved before metadata was added are still readable.
		let old: TrackInfo =
			serde_json::from_str(r#"{"title":"A - T","source":{"Url":"https://youtu.be/a"},"duration":10,"link":null}"#).unwrap();
		assert_eq!(old.meta, None);
		assert!(!serde_json::to_string(&old).unwrap().contains("meta"));
	}

	#[test]
	fn shrink_guard() {
		assert!(check_not_shrunk(100, 100, Lang::Fr).is_ok());
		assert!(check_not_shrunk(100, 60, Lang::Fr).is_ok());
		assert!(check_not_shrunk(100, 1, Lang::Fr).is_err());
		assert!(check_not_shrunk(4, 1, Lang::Fr).is_ok());
	}

	fn member(uid: &str, name: &str) -> Editor {
		Editor { uid: Some(uid.into()), name: name.into(), admin: false }
	}

	fn temp_path() -> (PathBuf, PathBuf) {
		let dir = std::env::temp_dir().join(format!("lib-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("library.json");
		(dir, path)
	}

	fn resolved(titles: &[&str]) -> Resolved {
		Resolved { tracks: titles.iter().map(|t| track(t)).collect(), collection: Some("Taverne".into()), truncated: false }
	}

	#[test]
	fn failed_writes_leave_the_library_unchanged() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let owner = Editor::owner();
		let url = "https://www.youtube.com/playlist?list=X";
		let (s, _) = lib.import(url, None, resolved(&["a", "b"]), &owner, Lang::En).unwrap();
		lib.remove_track(&s.id, &track("a"), "Arthur", Lang::En).unwrap();
		let before = std::fs::read(&path).unwrap();
		// A directory in place of the temporary file also fails when the test runs as root.
		let tmp = path.with_extension("tmp");
		std::fs::create_dir(&tmp).unwrap();
		assert!(lib.import("", None, resolved(&["x"]), &owner, Lang::En).is_err());
		assert!(lib.import(url, None, resolved(&["c"]), &owner, Lang::En).is_err());
		assert!(lib.replace_tracks(&s.id, resolved(&["d"]), Lang::En).is_err());
		assert_eq!(lib.rename(&s.id, "New", Lang::En).unwrap_err(), "could not save the playlist library.");
		assert!(lib.remove_track(&s.id, &track("b"), "Arthur", Lang::En).is_err());
		assert!(lib.restore_track(&s.id, &track_key(&track("a")), Lang::En).is_err());
		assert!(lib.delete(&s.id, Lang::Fr).is_err());
		assert_eq!(serde_json::to_vec(&*lib.data.lock().unwrap()).unwrap(), before);
		assert_eq!(std::fs::read(&path).unwrap(), before);

		std::fs::remove_dir(&tmp).unwrap();
		lib.rename(&s.id, "Retry", Lang::En).unwrap();
		assert_eq!(Library::load(&path).get(&s.id).unwrap().name, "Retry");
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn edit_rights() {
		let arthur = AddedBy { uid: "u1".into(), name: "Arthur".into() };
		// Administrators and the password login: always, known author or not.
		assert!(may_edit(true, None, None));
		assert!(may_edit(true, Some("u2"), Some(&arthur)));
		// The person who added it (spaces around the identifier ignored).
		assert!(may_edit(false, Some("u1"), Some(&arthur)));
		assert!(may_edit(false, Some(" u1 "), Some(&arthur)));
		// Someone else, or a playlist without a known author: refused.
		assert!(!may_edit(false, Some("u2"), Some(&arthur)));
		assert!(!may_edit(false, Some("U1"), Some(&arthur)), "exact comparison");
		assert!(!may_edit(false, Some("u1"), None));
		assert!(!may_edit(false, None, Some(&arthur)));
		assert!(!may_edit(false, Some(""), Some(&AddedBy { uid: String::new(), name: "x".into() })));
		assert_eq!(
			edit_refusal(Some(&arthur), Lang::Fr),
			"Réservé aux administrateurs du bot et à Arthur, qui a ajouté cette playlist."
		);
		assert_eq!(edit_refusal(None, Lang::Fr), crate::access::msg_admin_only(Lang::Fr));
	}

	#[test]
	fn adder_recorded_and_respected() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let url = "https://www.youtube.com/playlist?list=PLa";
		let arthur = member("u1", "Arthur\u{7}");
		let (s, created) = lib.import(url, None, resolved(&["a", "b"]), &arthur, Lang::Fr).unwrap();
		assert!(created);
		assert_eq!(s.added_by, Some(AddedBy { uid: "u1".into(), name: "Arthur".into() }));
		// Another member cannot update it by re-importing its link…
		let e = lib.import(url, None, resolved(&["c"]), &member("u2", "Perceval"), Lang::Fr).unwrap_err();
		assert!(e.starts_with("déjà dans la bibliothèque (« Taverne ») : seuls les administrateurs du bot et Arthur"), "{}", e);
		assert_eq!(lib.get(&s.id).unwrap().tracks.len(), 2);
		// … but its author and an administrator can (the author stays the same).
		lib.import(url, None, resolved(&["a", "b", "c"]), &arthur, Lang::Fr).unwrap();
		let admin = Editor { uid: Some("u9".into()), name: "Merlin".into(), admin: true };
		let (s2, created) = lib.import(url, None, resolved(&["a", "b", "c", "d"]), &admin, Lang::Fr).unwrap();
		assert!(!created);
		assert_eq!((s2.count, s2.added_by.unwrap().uid.as_str()), (4, "u1"));
		// Queue saved by a member: they are its author; with the password: no author.
		let (q, _) = lib.import("", Some("Ma file"), resolved(&["x"]), &member("u2", "Perceval"), Lang::Fr).unwrap();
		assert_eq!(q.added_by.unwrap().name, "Perceval");
		let (o, _) = lib.import("", Some("File du soir"), resolved(&["y"]), &Editor::owner(), Lang::Fr).unwrap();
		assert_eq!(o.added_by, None);
		// Kept after reload, rename and track update.
		let lib2 = Library::load(&path);
		lib2.rename(&s.id, "Autre nom", Lang::Fr).unwrap();
		lib2.replace_tracks(&s.id, resolved(&["a", "b", "c", "d", "e"]), Lang::Fr).unwrap();
		assert_eq!(Library::load(&path).get(&s.id).unwrap().added_by.unwrap().uid, "u1");
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn partial_read_keeps_longer_list() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let url = "https://open.spotify.com/playlist/37i9dQZF1DX4UtSsGT1Sbe";
		let titles: Vec<String> = (0..150).map(|i| format!("t{}", i)).collect();
		let all: Vec<&str> = titles.iter().map(String::as_str).collect();
		let (s, _) = lib.import(url, None, resolved(&all), &Editor::owner(), Lang::Fr).unwrap();
		assert_eq!(s.count, 150);
		// Source read in part (100 tracks): neither the resync nor a new import replaces the 150
		// saved tracks.
		let part = || Resolved { truncated: true, ..resolved(&all[..100]) };
		let e = lib.replace_tracks(&s.id, part(), Lang::Fr).unwrap_err();
		assert!(e.starts_with("la source n'a pu être lue qu'en partie (100 titre(s) sur les 150 enregistrés)"), "{}", e);
		assert!(lib.import(url, None, part(), &Editor::owner(), Lang::Fr).is_err());
		assert_eq!(lib.get(&s.id).unwrap().tracks.len(), 150);
		// Read in part but longer than before: kept.
		let mut more: Vec<&str> = all.clone();
		more.push("t150");
		let mut longer = resolved(&more);
		longer.truncated = true;
		assert_eq!(lib.replace_tracks(&s.id, longer, Lang::Fr).unwrap().count, 151);
		// Complete but shorter list: replaced (the playlist really changed).
		assert_eq!(lib.replace_tracks(&s.id, resolved(&all[..100]), Lang::Fr).unwrap().count, 100);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn incomplete_notes() {
		assert_eq!(incomplete_note(false, false, Lang::Fr), "");
		assert!(incomplete_note(true, true, Lang::Fr).contains("seule une partie"));
		assert!(incomplete_note(true, false, Lang::Fr).contains("Limite de 5000 titres"));
		let mut r = resolved(&["a", "b"]);
		assert!(!r.read_in_part(MAX_TRACKS));
		r.truncated = true;
		assert!(r.read_in_part(MAX_TRACKS));
		assert!(!r.read_in_part(2));
	}

	#[test]
	fn legacy_library_loads() {
		let (dir, path) = temp_path();
		// File written before the bot recorded who adds playlists.
		let old = r#"{"playlists":[{"id":"0123456789ab","name":"Ancienne","source_url":"https://www.youtube.com/playlist?list=PLold","source":"youtube","imported_at":1,"updated_at":2,"tracks":[{"title":"A - T","source":{"Url":"https://youtu.be/a"},"duration":10,"link":null}]}]}"#;
		std::fs::write(&path, old).unwrap();
		let lib = Library::load(&path);
		let p = lib.get("0123456789ab").unwrap();
		assert_eq!((p.name.as_str(), p.tracks.len(), p.added_by), ("Ancienne", 1, None));
		assert!(!path.with_extension("json.bak").exists(), "file read without error");
		// Reserved for administrators: a member cannot update it.
		let e = lib.import(&p.source_url, None, resolved(&["b"]), &member("u1", "Arthur"), Lang::Fr).unwrap_err();
		assert!(e.ends_with("seuls les administrateurs du bot peuvent la mettre à jour."), "{}", e);
		// Another write keeps all the content.
		lib.rename(&p.id, "Toujours là", Lang::Fr).unwrap();
		let again = Library::load(&path).get(&p.id).unwrap();
		assert_eq!((again.name.as_str(), again.tracks.len(), again.added_by), ("Toujours là", 1, None));
		// No removed track: nothing more is written.
		assert!(again.removed.is_empty());
		assert!(!std::fs::read_to_string(&path).unwrap().contains("removed"));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn one_import_per_member() {
		let (dir, path) = temp_path();
		let lib = Arc::new(Library::load(&path));
		let arthur = member("u1", "Arthur");
		let ticket = import_guard(&lib, &arthur, Lang::Fr).unwrap();
		assert!(ticket.is_some());
		assert_eq!(import_guard(&lib, &arthur, Lang::Fr).err(), Some(msg_import_busy(Lang::Fr)));
		// A single member import at a time, whoever the member is; administrators are not held
		// back.
		assert_eq!(import_guard(&lib, &member("u2", "Perceval"), Lang::Fr).err(), Some(msg_import_running(Lang::Fr)));
		let admin = Editor { uid: Some("u1".into()), name: "Arthur".into(), admin: true };
		assert!(import_guard(&lib, &admin, Lang::Fr).unwrap().is_none());
		assert!(import_guard(&lib, &Editor::owner(), Lang::Fr).unwrap().is_none());
		// Import finished: the slot is freed.
		drop(ticket);
		let other = import_guard(&lib, &member("u2", "Perceval"), Lang::Fr).unwrap();
		assert!(other.is_some());
		drop(other);
		assert!(import_guard(&lib, &arthur, Lang::Fr).is_ok());
		// Number of links: 5 for a member, no limit here for an administrator.
		assert!(check_link_count(&arthur, MAX_MEMBER_LINKS, Lang::Fr).is_ok());
		assert_eq!(check_link_count(&arthur, MAX_MEMBER_LINKS + 1, Lang::Fr).unwrap_err(), "5 liens maximum à la fois.");
		assert!(check_link_count(&admin, 50, Lang::Fr).is_ok());
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn member_quota() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let arthur = member("u1", "Arthur");
		let perceval = member("u2", "Perceval");
		let add = |by: &Editor, i: usize| lib.import("", Some(&format!("File {}", i)), resolved(&["a"]), by, Lang::Fr);
		let url = "https://www.youtube.com/playlist?list=PLq";
		lib.import(url, None, resolved(&["a"]), &arthur, Lang::Fr).unwrap();
		for i in 1..MAX_MEMBER_PLAYLISTS {
			add(&arthur, i).unwrap();
		}
		// No more room in their name: refused, but other members and the administrators can
		// still add playlists.
		let e = add(&arthur, 99).unwrap_err();
		assert_eq!(e, "tu as déjà ajouté 20 playlists : supprimes-en une avant d'en ajouter une autre.");
		assert_eq!(lib.add_refusal(&arthur, Lang::Fr), Some(e));
		assert!(lib.add_refusal(&perceval, Lang::Fr).is_none());
		add(&perceval, 0).unwrap();
		// Their playlists can still be updated from their link.
		let (s, created) = lib.import(url, None, resolved(&["a", "b"]), &arthur, Lang::Fr).unwrap();
		assert_eq!((created, s.count), (false, 2));
		// Once one of them is deleted, the slot is freed.
		let first = lib.list().into_iter().find(|s| s.name == "File 1").unwrap();
		lib.delete(&first.id, Lang::Fr).unwrap();
		add(&arthur, 100).unwrap();
		// The last slots go to the administrators.
		let owner = Editor::owner();
		while lib.list().len() < MAX_PLAYLISTS - ADMIN_RESERVED {
			let n = lib.list().len();
			add(&owner, 1000 + n).unwrap();
		}
		let e = add(&perceval, 1).unwrap_err();
		assert!(e.starts_with("la bibliothèque est presque pleine"), "{}", e);
		add(&owner, 5000).unwrap();
		let admin = Editor { uid: Some("u9".into()), name: "Merlin".into(), admin: true };
		add(&admin, 5001).unwrap();
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// The UID of the person who added a playlist is never sent to the browser.
	#[test]
	fn adder_uid_never_sent() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let (s, _) = lib.import("", Some("Ma file"), resolved(&["a"]), &member("secret-uid=", "Arthur"), Lang::Fr).unwrap();
		assert!(s.mine, "seen by its author");
		let json = serde_json::to_value(&s).unwrap();
		assert_eq!(json["added_by"], serde_json::json!({ "name": "Arthur" }));
		assert_eq!(json["mine"], true);
		let other = serde_json::to_string(&s.clone().seen_by(Some("u2"))).unwrap();
		assert!(!other.contains("secret-uid") && other.contains("\"mine\":false"), "{}", other);
		let p = lib.get(&s.id).unwrap();
		let view = p.public_view(Some("u2"));
		assert_eq!((view["added_by"].clone(), view["mine"].clone()), (serde_json::json!({ "name": "Arthur" }), false.into()));
		assert!(!view.to_string().contains("secret-uid"));
		assert_eq!(p.public_view(Some("secret-uid="))["mine"], true);
		assert_eq!(p.public_view(None)["mine"], false);
		// Neither does the list of removed tracks (nickname only).
		lib.remove_track(&s.id, &track("a"), "Perceval", Lang::Fr).unwrap();
		let view = lib.get(&s.id).unwrap().public_view(Some("u2")).to_string();
		assert!(view.contains("\"removed\":[{") && view.contains("Perceval") && !view.contains("secret-uid"), "{}", view);
		// The file itself keeps the UID.
		assert!(std::fs::read_to_string(&path).unwrap().contains("secret-uid="));
		let _ = std::fs::remove_dir_all(&dir);
	}

	fn with_link(title: &str, source: Source, link: Option<&str>) -> TrackInfo {
		TrackInfo { title: title.into(), source, duration: Some(100), link: link.map(str::to_string), meta: None }
	}

	#[test]
	fn track_keys() {
		let yt = |u: &str| track_key(&with_link("x", Source::Url(u.into()), Some(u)));
		let key = "youtube:dQw4w9WgXcQ";
		for u in [
			"https://www.youtube.com/watch?v=dQw4w9WgXcQ",
			"https://youtube.com/watch?v=dQw4w9WgXcQ&list=PLx&index=3",
			"https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=abc",
			"https://m.youtube.com/watch?feature=share&v=dQw4w9WgXcQ#t=10",
			"https://youtu.be/dQw4w9WgXcQ?t=42",
			"https://www.youtube.com/shorts/dQw4w9WgXcQ",
		] {
			assert_eq!(yt(u), key, "{}", u);
		}
		// Case matters in a video id.
		assert_ne!(yt("https://youtu.be/dqw4w9wgxcq"), key);
		// Spotify: the same track read through the API or the embed page (other duration and ISRC).
		let api = with_link(
			"A - T",
			Source::Search { query: "A - T".into(), duration: Some(200), isrc: Some("FR123".into()) },
			Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"),
		);
		let embed = with_link(
			"A, B - T",
			Source::Search { query: "A, B - T".into(), duration: Some(201), isrc: None },
			Some("https://open.spotify.com/intl-fr/track/4uLU6hMCjMI75M1A2tKUQC?si=x"),
		);
		assert_eq!(track_key(&api), "spotify:4uLU6hMCjMI75M1A2tKUQC");
		assert_eq!(track_key(&api), track_key(&embed));
		// Apple Music: a track of an album and the song page.
		let apple =
			|u: &str| track_key(&with_link("x", Source::Search { query: "x".into(), duration: None, isrc: None }, Some(u)));
		assert_eq!(apple("https://music.apple.com/us/album/x/1440857781?i=1440857795&uo=4"), "apple:1440857795");
		assert_eq!(apple("https://music.apple.com/fr/song/x/1440857795"), "apple:1440857795");
		// Other links: without fragment; SoundCloud also without its share parameters.
		let other = |u: &str| track_key(&with_link("x", Source::Url(u.into()), None));
		assert_eq!(other("https://SoundCloud.com/artist/song?si=abc&utm_source=x"), "url:https://soundcloud.com/artist/song");
		assert_eq!(other("https://m.soundcloud.com/artist/song/"), "url:https://soundcloud.com/artist/song");
		assert_eq!(other("http://127.0.0.1:8080/a.mp3?v=2#x"), "url:http://127.0.0.1:8080/a.mp3?v=2");
		assert_ne!(other("http://h/a.mp3?v=2"), other("http://h/a.mp3?v=3"));
		// Search without a link: folded text.
		let search =
			with_link("x", Source::Search { query: "Édith  Piaf - La Vie en rose".into(), duration: None, isrc: None }, None);
		assert_eq!(track_key(&search), "search:edith piaf la vie en rose");
	}

	fn titles(lib: &Library, id: &str) -> Vec<String> {
		lib.get(id).unwrap().tracks.into_iter().map(|t| t.title).collect()
	}

	/// A removed track stays out of every update from the source, does not count as missing, and
	/// can be put back.
	#[test]
	fn removed_tracks_stay_out() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let url = "https://www.youtube.com/playlist?list=PLrm";
		let all = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
		let (s, _) = lib.import(url, None, resolved(&all), &member("u1", "Arthur"), Lang::Fr).unwrap();
		for t in ["b", "c", "d", "e", "f", "g"] {
			assert_eq!(lib.remove_track(&s.id, &track(t), "Perceval", Lang::Fr).unwrap(), "Taverne");
		}
		// Removing it again changes nothing.
		lib.remove_track(&s.id, &track("b"), "Perceval", Lang::Fr).unwrap();
		assert_eq!(titles(&lib, &s.id), ["a", "h", "i", "j"]);
		let p = lib.get(&s.id).unwrap();
		assert_eq!(p.removed.len(), 6);
		assert_eq!((p.removed[0].by.as_deref(), p.removed[0].pos), (Some("Perceval"), 1));
		assert_eq!(p.summary().removed_count, 6);
		// More than half of the list removed: a full update still goes through, without them.
		assert_eq!(lib.replace_tracks(&s.id, resolved(&all), Lang::Fr).unwrap().count, 4);
		let (again, created) = lib.import(url, None, resolved(&all), &Editor::owner(), Lang::Fr).unwrap();
		assert_eq!((again.count, created), (4, false));
		assert_eq!(titles(&lib, &s.id), ["a", "h", "i", "j"]);
		// A new track in the source arrives; a partial read missing a kept one is still refused.
		assert_eq!(lib.replace_tracks(&s.id, resolved(&["a", "b", "h", "i", "j", "k"]), Lang::Fr).unwrap().count, 5);
		let part = Resolved { truncated: true, ..resolved(&["a", "b", "c", "h"]) };
		assert!(lib.replace_tracks(&s.id, part, Lang::Fr).unwrap_err().starts_with("la source n'a pu être lue qu'en partie"));
		// Only removed tracks left in the source: an empty list is accepted.
		let (s2, _) = lib.import("", Some("Deux"), resolved(&["x", "y"]), &Editor::owner(), Lang::Fr).unwrap();
		lib.remove_track(&s2.id, &track("x"), "Arthur", Lang::Fr).unwrap();
		lib.remove_track(&s2.id, &track("y"), "Arthur", Lang::Fr).unwrap();
		assert_eq!(lib.get(&s2.id).unwrap().tracks.len(), 0);
		// Kept on disk; restoring puts the track back where it was, and the next update keeps it.
		let lib = Library::load(&path);
		let key = track_key(&track("c"));
		assert_eq!(lib.restore_track(&s.id, &key, Lang::Fr).unwrap(), ("c".to_string(), "Taverne".to_string()));
		assert_eq!(titles(&lib, &s.id), ["a", "c", "h", "i", "j", "k"]);
		assert_eq!(lib.restore_track(&s.id, &key, Lang::Fr).unwrap_err(), msg_not_removed(Lang::Fr));
		assert_eq!(lib.restore_track(&s.id, &key, Lang::En).unwrap_err(), "This track is no longer in the removed list.");
		assert_eq!(lib.restore_track("missing", &key, Lang::Fr).unwrap_err(), "playlist introuvable.");
		assert_eq!(lib.replace_tracks(&s.id, resolved(&all), Lang::Fr).unwrap().count, 5);
		assert_eq!(titles(&lib, &s.id), ["a", "c", "h", "i", "j"]);
		assert_eq!(lib.get(&s.id).unwrap().removed.len(), 5);
		// A track no longer in the playlist (the source dropped it) is still kept out.
		lib.remove_track(&s.id, &track("zz"), "Arthur", Lang::Fr).unwrap();
		assert_eq!(lib.replace_tracks(&s.id, resolved(&["a", "c", "h", "i", "j", "zz"]), Lang::Fr).unwrap().count, 5);
		// Unknown playlist.
		assert_eq!(lib.remove_track("missing", &track("a"), "Arthur", Lang::En).unwrap_err(), "playlist not found.");
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// Every copy of a track is removed; restoring puts one back.
	#[test]
	fn removed_duplicates() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let (s, _) = lib.import("", Some("Doublons"), resolved(&["a", "b", "a", "c"]), &Editor::owner(), Lang::Fr).unwrap();
		lib.remove_track(&s.id, &track("a"), "Arthur", Lang::Fr).unwrap();
		assert_eq!(titles(&lib, &s.id), ["b", "c"]);
		lib.restore_track(&s.id, &track_key(&track("a")), Lang::Fr).unwrap();
		assert_eq!(titles(&lib, &s.id), ["a", "b", "c"]);
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// At the size limits nothing is lost silently: putting a track back in a full playlist is
	/// refused and keeps it in the removed list; removing one more track than the limit is refused
	/// instead of letting an old one come back.
	#[test]
	fn removed_at_the_limits() {
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let url = "https://www.youtube.com/playlist?list=PLbig";
		let all: Vec<String> = (0..=MAX_TRACKS).map(|i| format!("t{}", i)).collect();
		let all: Vec<&str> = all.iter().map(String::as_str).collect();
		let (s, _) = lib.import(url, Some("Big"), resolved(&all), &Editor::owner(), Lang::Fr).unwrap();
		lib.remove_track(&s.id, &track("t0"), "Arthur", Lang::Fr).unwrap();
		// The next update fills the playlist up to the limit again, without t0.
		assert_eq!(lib.replace_tracks(&s.id, resolved(&all), Lang::Fr).unwrap().count, MAX_TRACKS);
		let key = track_key(&track("t0"));
		assert_eq!(lib.restore_track(&s.id, &key, Lang::Fr).unwrap_err(), "La playlist est pleine (5000 titres).");
		assert_eq!(lib.restore_track(&s.id, &key, Lang::En).unwrap_err(), "The playlist is full (5000 tracks).");
		let p = lib.get(&s.id).unwrap();
		assert_eq!((p.tracks.len(), p.removed.len(), p.removed[0].key.as_str()), (MAX_TRACKS, 1, key.as_str()));
		// Room made: it goes back in.
		lib.remove_track(&s.id, &track("t1"), "Arthur", Lang::Fr).unwrap();
		assert_eq!(lib.restore_track(&s.id, &key, Lang::Fr).unwrap().0, "t0");
		assert_eq!(titles(&lib, &s.id)[0], "t0");
		// Removed list full: one more is refused, the playlist and the list stay as they were.
		lib.fill_removed(&s.id);
		let err = lib.remove_track(&s.id, &track("t2"), "Arthur", Lang::En).unwrap_err();
		assert_eq!(err, "5000 tracks were already removed from this playlist: put some back first.");
		assert_eq!(
			lib.remove_track(&s.id, &track("t2"), "Arthur", Lang::Fr).unwrap_err(),
			"5000 titres ont déjà été retirés de cette playlist : remettez-en d'abord."
		);
		let p = lib.get(&s.id).unwrap();
		assert_eq!(p.removed.len(), MAX_TRACKS);
		assert!(p.tracks.iter().any(|t| t.title == "t2"));
		assert_eq!(p.removed[0].key, track_key(&track("t1")));
		// One already in the list can still be removed again (nothing changes).
		lib.remove_track(&s.id, &track("t1"), "Arthur", Lang::Fr).unwrap();
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// A failure reason quoting a name chosen by a member does not inject BBCode into the chat.
	#[test]
	fn import_message_escapes_errors() {
		let r = ImportResult {
			url: "https://youtu.be/x".into(),
			ok: false,
			created: false,
			truncated: false,
			partial: false,
			playlist: None,
			error: Some("déjà dans la bibliothèque (« [url=https://evil.example]Clique[/url] »)".into()),
		};
		let m = import_message(&[r], Lang::Fr);
		assert!(!m.contains("[url") && m.contains("(url=https://evil.example)Clique(/url)"), "{}", m);
		assert!(m.starts_with("[color=red]Échec[/color] "));
	}

	#[test]
	fn sources() {
		assert_eq!(source_of("https://music.apple.com/fr/playlist/x/pl.1"), "apple");
		assert_eq!(source_of("https://open.spotify.com/playlist/x"), "spotify");
		assert_eq!(source_of("https://soundcloud.com/a/sets/b"), "soundcloud");
		assert_eq!(source_of("https://example.com/a.mp3"), "autre");
	}

	/// English texts: the main refusals and messages, checked against French words.
	#[test]
	fn english_texts() {
		use crate::i18n::tests::assert_english;
		let (dir, path) = temp_path();
		let lib = Library::load(&path);
		let url = "https://www.youtube.com/playlist?list=PLen";
		let arthur = member("u1", "Arthur");
		lib.import(url, None, resolved(&["a", "b"]), &arthur, Lang::En).unwrap();
		let e = lib.import(url, None, resolved(&["c"]), &member("u2", "Perceval"), Lang::En).unwrap_err();
		assert_eq!(
			e,
			"already in the library (\"Taverne\"): only the bot administrators and Arthur, who added it, can update it."
		);
		let (q, _) = lib.import("", Some("  "), resolved(&["x", "y"]), &Editor::owner(), Lang::En).unwrap();
		assert_eq!(q.name, "Taverne");
		let none = Resolved { collection: None, ..resolved(&["x", "y"]) };
		let (unnamed, _) = lib.import("", None, none, &Editor::owner(), Lang::En).unwrap();
		assert_eq!(unnamed.name, "Imported playlist");
		assert_eq!(lib.rename(&unnamed.id, " ", Lang::En).unwrap().name, "Untitled playlist");
		assert_eq!(lib.rename(&unnamed.id, " ", Lang::Fr).unwrap().name, "Playlist sans nom");
		assert_eq!(lib.delete("missing", Lang::En).unwrap_err(), "playlist not found.");
		assert_eq!(lib.delete("missing", Lang::Fr).unwrap_err(), "playlist introuvable.");
		let ok = ImportResult {
			url: url.into(),
			ok: true,
			created: true,
			truncated: false,
			partial: false,
			playlist: Some(q.clone()),
			error: None,
		};
		let failed = ImportResult::failed("https://x.example".into(), e.clone());
		let en = import_message(&[ok, failed], Lang::En);
		assert!(en.starts_with("[b]Imported[/b] \"Taverne\": 2 tracks."), "{}", en);
		let mut texts = vec![
			en,
			import_message(&[], Lang::En),
			e,
			check_not_shrunk(100, 1, Lang::En).unwrap_err(),
			check_complete(150, 100, true, Lang::En).unwrap_err(),
			incomplete_note(true, true, Lang::En),
			incomplete_note(true, false, Lang::En),
			edit_refusal(Some(&AddedBy { uid: "u1".into(), name: "Arthur".into() }), Lang::En),
			check_link_count(&arthur, 9, Lang::En).unwrap_err(),
			msg_import_busy(Lang::En).into(),
			msg_import_running(Lang::En).into(),
		];
		let mut full = Data::default();
		for i in 0..MAX_PLAYLISTS {
			full.playlists.push(Playlist {
				id: i.to_string(),
				name: "P".into(),
				source_url: String::new(),
				source: "file".into(),
				imported_at: 0,
				updated_at: 0,
				tracks: Vec::new(),
				added_by: Some(AddedBy { uid: "u1".into(), name: "Arthur".into() }),
				removed: Vec::new(),
			});
		}
		texts.push(add_refusal(&full, &arthur, Lang::En).unwrap());
		full.playlists.truncate(MAX_PLAYLISTS - ADMIN_RESERVED);
		texts.push(add_refusal(&full, &arthur, Lang::En).unwrap());
		full.playlists.truncate(MAX_MEMBER_PLAYLISTS);
		texts.push(add_refusal(&full, &arthur, Lang::En).unwrap());
		for t in &texts {
			assert_english(t);
		}
		let _ = std::fs::remove_dir_all(&dir);
	}
}

// ---------- Import (dashboard and chat) ----------

#[derive(Debug, Serialize)]
pub struct ImportResult {
	pub url: String,
	pub ok: bool,
	pub created: bool,
	/// The imported list is incomplete (track limit reached, or source read in part).
	pub truncated: bool,
	/// Incomplete without reaching the limit: the source could only be read in part (retrying
	/// later may help, unlike the limit).
	pub partial: bool,
	pub playlist: Option<Summary>,
	pub error: Option<String>,
}

impl ImportResult {
	fn failed(url: String, error: String) -> Self {
		ImportResult { url, ok: false, created: false, truncated: false, partial: false, playlist: None, error: Some(error) }
	}
}

/// Configuration used for imports: much longer playlists are accepted than for a plain
/// `!play`.
fn import_config(cfg: &crate::config::Config) -> crate::config::Config {
	let mut c = cfg.clone();
	c.bot.max_playlist = MAX_TRACKS;
	// A YouTube block must give an error, not a bogus SoundCloud playlist.
	c.tools.soundcloud_fallback = false;
	c
}

/// Imports one or more links for `by` (one at a time, so as not to overload the sites).
pub async fn import_urls(
	urls: &[String],
	name: Option<String>,
	cfg: &crate::config::Config,
	http: &reqwest::Client,
	lib: &Library,
	by: &Editor,
	l: Lang,
) -> Vec<ImportResult> {
	let cfg = import_config(cfg);
	let single = urls.len() == 1;
	let mut out = Vec::new();
	for raw in urls {
		let url = crate::text::clean_input(raw);
		if url.is_empty() {
			continue;
		}
		if !crate::resolve::is_url(&url) && !url.to_ascii_lowercase().starts_with("spotify:") {
			out.push(ImportResult::failed(url, tr!(l, en: "this is not a link.", fr: "ce n'est pas un lien.").into()));
			continue;
		}
		let url = canonical_url(&url);
		// Link already imported by someone else, or no room left for a new playlist: refused
		// without querying the site.
		let refusal = match lib.by_url(&url) {
			Some(p) => (!by.may_edit(p.added_by.as_ref())).then(|| update_refusal(&p, l)),
			None => lib.add_refusal(by, l),
		};
		if let Some(e) = refusal {
			out.push(ImportResult::failed(url, e));
			continue;
		}
		let res = match crate::resolve::resolve(&url, &cfg, http, l).await {
			Ok(r) => r,
			Err(e) => {
				out.push(ImportResult::failed(url, e));
				continue;
			}
		};
		let truncated = res.truncated;
		let partial = res.read_in_part(MAX_TRACKS);
		let name = if single { name.clone() } else { None };
		match lib.import(&url, name.as_deref(), res, by, l) {
			Ok((s, created)) => {
				out.push(ImportResult { url, ok: true, created, truncated, partial, playlist: Some(s), error: None })
			}
			Err(e) => out.push(ImportResult::failed(url, e)),
		}
	}
	out
}

/// Playlist reloaded from its original link.
pub struct Synced {
	pub playlist: Summary,
	/// Incomplete list (track limit reached, or source read in part).
	pub truncated: bool,
	/// Source read in part only.
	pub partial: bool,
}

/// Reloads a playlist from its original link. A partially read list does not replace a longer
/// list already saved.
pub async fn sync(
	id: &str,
	cfg: &crate::config::Config,
	http: &reqwest::Client,
	lib: &Library,
	l: Lang,
) -> Result<Synced, String> {
	let p = lib.get(id).ok_or(msg_not_found(l))?;
	if p.source_url.is_empty() {
		return Err(tr!(l,
			en: "this playlist has no original link (created from the queue).",
			fr: "cette playlist n'a pas de lien d'origine (créée depuis la file d'attente).",
		)
		.into());
	}
	let res = crate::resolve::resolve(&p.source_url, &import_config(cfg), http, l).await?;
	let (truncated, partial) = (res.truncated, res.read_in_part(MAX_TRACKS));
	Ok(Synced { playlist: lib.replace_tracks(id, res, l)?, truncated, partial })
}

/// Import result message for the chat.
pub fn import_message(results: &[ImportResult], l: Lang) -> String {
	use crate::text::escape;
	let mut lines = Vec::new();
	for r in results {
		match (&r.playlist, &r.error) {
			(Some(p), _) => {
				let (name, note) = (escape(&p.name), incomplete_note(r.truncated, r.partial, l));
				lines.push(tr!(l,
					en: format!(
						"[b]{}[/b] \"{}\": {} {}.{}",
						if r.created { "Imported" } else { "Updated" },
						name,
						p.count,
						l.plural(p.count as u64, "track", "tracks"),
						note
					),
					fr: format!(
						"[b]{}[/b] « {} » : {} titre(s).{}",
						if r.created { "Importée" } else { "Mise à jour" },
						name,
						p.count,
						note
					),
				))
			}
			// The reason may quote a playlist name or a nickname: it is escaped too.
			(None, Some(e)) => lines.push(tr!(l,
				en: format!("[color=red]Failed[/color] {}: {}", escape(&r.url), escape(e)),
				fr: format!("[color=red]Échec[/color] {} : {}", escape(&r.url), escape(e)),
			)),
			_ => {}
		}
	}
	if lines.is_empty() {
		tr!(l, en: "No link to import.", fr: "Aucun lien à importer.").into()
	} else {
		lines.join("\n")
	}
}
