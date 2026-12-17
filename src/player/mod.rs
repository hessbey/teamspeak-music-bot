//! Queue and playback: yt-dlp → ffmpeg (48 kHz stereo PCM) → Opus → TeamSpeak.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Stdio;

use audiopus::coder::Encoder;
use audiopus::{Application, Bitrate, Channels, SampleRate, Signal};
use rand::seq::SliceRandom;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tsproto_packets::packets::{AudioData, CodecType, OutAudio, OutPacket};

use crate::config::{AudioConfig, ToolsConfig};
use crate::i18n::Lang;
use crate::info_cache;
use crate::resolve::{self, Source, TrackInfo};
use crate::stats::Who;
use crate::text::{escape, fmt_duration};
use crate::web::Notify;

mod decode;

use self::decode::*;

/// 20 ms at 48 kHz.
pub const FRAME_SAMPLES: usize = 960;
/// Interleaved (stereo) samples per frame.
const FRAME_LEN: usize = FRAME_SAMPLES * 2;
const FRAME_BYTES: usize = FRAME_LEN * 2;
/// Number of consecutive failures before playback stops.
const MAX_FAILURES: u32 = 5;
/// Maximum number of listeners counted for a single track.
const MAX_HEARD: usize = 64;
/// Frames per second (20 ms each).
const FRAMES_PER_SEC: u64 = 50;
/// Length of an excerpt's fade-out (40 frames = 0.8 s).
const FADE_FRAMES: u32 = 40;
/// Past this position (s), a YouTube track resumed after a blind test is played from its direct
/// link with HTTP seeking instead of being decoded from the start.
const SEEK_MIN_SECS: u64 = 120;
/// Below this position (s), an interrupted track restarts from the beginning.
const RESUME_MIN_SECS: u64 = 3;
/// The next track is prepared (link chosen, stream info extracted) once the current one has
/// played this many frames (1 s: its own start is not slowed down)...
const PREPARE_AFTER_FRAMES: u64 = FRAMES_PER_SEC;
/// ... and has at most this long left (s), so that the prepared info is still fresh when its turn
/// comes (`info_cache::MAX_AGE`).
const PREPARE_AHEAD_SECS: u64 = 20 * 60;
/// How often (frames) playback checks whether the next track can be prepared.
const PREPARE_CHECK_FRAMES: u64 = 5 * FRAMES_PER_SEC;

type Frame = Box<[i16]>;

/// Key of a listener in `Player::heard`: their identity, or their nickname when there is none.
fn heard_key(w: &Who) -> String {
	match &w.uid {
		Some(u) => u.clone(),
		None => format!("\0{}", w.name),
	}
}

/// Listening of a track for the history: seconds per nickname, and the identity behind each one.
/// Two identities ending the track under the same nickname (only through a nickname change during
/// the track) are added up, without an identity: the statistics then count that line like one
/// written before identities were recorded (for the nickname's only known identity, if any).
fn heard_by_name(heard: HashMap<String, (String, u64)>) -> (BTreeMap<String, u64>, BTreeMap<String, String>) {
	let mut secs: BTreeMap<String, u64> = BTreeMap::new();
	let mut uids: BTreeMap<String, Option<String>> = BTreeMap::new();
	for (key, (name, frames)) in heard {
		let s = frames * FRAME_SAMPLES as u64 / 48_000;
		if s == 0 {
			continue;
		}
		let uid = (!key.starts_with('\0')).then_some(key);
		*secs.entry(name.clone()).or_default() += s;
		match uids.get_mut(&name) {
			None => {
				uids.insert(name, uid);
			}
			Some(known) if *known != uid => *known = None,
			Some(_) => {}
		}
	}
	(secs, uids.into_iter().filter_map(|(n, u)| Some((n, u?))).collect())
}

#[derive(Debug, Clone)]
pub struct Track {
	pub id: u64,
	pub info: TrackInfo,
	pub requested_by: String,
	/// TeamSpeak identity of the requester (`None`: password session, blind test), for the
	/// statistics.
	pub requested_uid: Option<String>,
	/// TeamSpeak client to notify privately if playback fails (public messages disabled).
	pub notify: Option<Notify>,
	/// Saved playlist (library id) this track was queued from.
	pub playlist: Option<String>,
}

impl Track {
	/// Title formatted for the chat (with a link when available).
	pub fn display(&self) -> String {
		let title = escape(&self.info.title);
		let title = match &self.info.link {
			Some(l) => format!("[URL={}]{}[/URL]", crate::text::escape_url(l), title),
			None => title,
		};
		match self.info.duration {
			Some(d) => format!("{} ({})", title, fmt_duration(d)),
			None => title,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
	Off,
	Track,
	Queue,
}

/// Messages for the channel chat.
#[derive(Debug)]
pub enum Announcement {
	NowPlaying(String),
	/// Error: in the channel, or privately to `notify` if public messages are disabled.
	Error {
		msg: String,
		notify: Option<Notify>,
	},
}

/// Messages sent by the decoding tasks.
#[derive(Debug)]
pub enum Notice {
	/// The whole track has been decoded (there may still be audio left in the buffer).
	DecoderDone { stream_id: u64 },
	/// The track could not be played.
	DecoderFailed { stream_id: u64, title: String, reason: String, notify: Option<Notify> },
	/// Link actually played for a track searched at playback time.
	Resolved { stream_id: u64, url: String },
	/// Enough frames of an excerpt are decoded to play the round without a gap.
	ExcerptReady { stream_id: u64 },
}

/// Cut applied by ffmpeg to the decoded stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cut {
	/// Excerpt: cut + duration + fade-in.
	Excerpt { start: u64, secs: u64 },
	/// Short resume: cut without duration or fade.
	Resume { start: u64 },
	/// Long resume from a direct link: HTTP seeking (`-ss` before `-i <direct url>`).
	Seek { start: u64, direct_url: String },
}

/// Playback options for a link.
#[derive(Debug, Clone, Default)]
struct PlayOpts {
	cut: Option<Cut>,
	/// yt-dlp info file already extracted (`--load-info-json`).
	info_json: Option<PathBuf>,
	/// Logs at `debug` level only (excerpts: nothing may reveal the title).
	quiet: bool,
	/// `(stream, frames)`: notify the player as soon as this many frames have been decoded.
	ready: Option<(u64, u64)>,
}

/// Blind test excerpt to decode ahead of time.
#[derive(Debug, Clone)]
pub struct ExcerptSpec {
	pub slot: u64,
	pub url: String,
	pub info_json: Option<PathBuf>,
	/// Start of the excerpt within the song (s).
	pub start: u64,
	/// Length of the excerpt (s).
	pub secs: u64,
	/// Number of decoded frames from which the excerpt is ready.
	pub ready_frames: u64,
	/// Below this total number of frames, the excerpt is a failure.
	pub min_frames: u64,
}

/// Excerpt events, collected by the blind test engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcerptEvent {
	Ready,
	Failed,
	/// The excerpt being played has run out of sound.
	Ended,
}

struct Stream {
	id: u64,
	track_id: u64,
	rx: mpsc::Receiver<Frame>,
	task: JoinHandle<()>,
	decoder_done: bool,
	frames_played: u64,
	/// Frames already counted when the stream started (resume at a position).
	start_frames: u64,
	/// Link actually played (tracks searched at playback time).
	resolved_url: Option<String>,
	/// Stream started by seeking within the track ("go to").
	sought: bool,
}

impl Stream {
	fn new(id: u64, track_id: u64, rx: mpsc::Receiver<Frame>, task: JoinHandle<()>) -> Self {
		Self { id, track_id, rx, task, decoder_done: false, frames_played: 0, start_frames: 0, resolved_url: None, sought: false }
	}

	/// Playback position in milliseconds.
	fn position_ms(&self) -> u64 {
		self.frames_played * FRAME_SAMPLES as u64 * 1000 / 48_000
	}
}

impl Drop for Stream {
	fn drop(&mut self) {
		// Stop the task; `kill_on_drop` kills yt-dlp and ffmpeg.
		self.task.abort();
	}
}

/// Preparation of the next track (`decode::prepare`), stopped when dropped.
struct PrepTask(JoinHandle<()>);

impl PrepTask {
	/// Waits for the preparation to finish (the decoding of the same track starts after it).
	async fn finish(mut self) {
		let _ = (&mut self.0).await;
	}
}

impl Drop for PrepTask {
	fn drop(&mut self) {
		self.0.abort();
	}
}

/// Next track prepared ahead of its turn (the task is kept once finished, so that the same track
/// is not prepared twice).
struct Prepared {
	track_id: u64,
	task: PrepTask,
}

enum EndReason {
	Finished,
	Skipped,
	/// Skipped and taken out of its playlist: never put back by the repeat modes.
	Removed,
	Failed,
}

/// Refusal to seek within the current track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekError {
	/// Blind test in progress.
	Blind,
	/// Nothing is playing.
	Idle,
	/// The current track is no longer the one the request was about.
	Changed,
	/// Live stream, radio or unknown duration: no reliable resume at a position.
	Live,
}

pub enum Enqueued {
	/// Playback started immediately.
	Playing,
	/// Position in the queue (1 = next track).
	Queued(usize),
	/// Blind test in progress: added to the set-aside queue (position), played after the game.
	Stashed(usize),
}

/// Excerpt decoded (or being decoded) in memory.
struct Excerpt {
	slot: u64,
	stream: Stream,
	ready: bool,
}

/// Excerpt fading out.
struct Fading {
	stream: Stream,
	left: u32,
}

/// Playback set aside during a blind test.
pub struct Stash {
	pub queue: VecDeque<Track>,
	pub current: Option<Track>,
	/// Position of the interrupted track (s).
	pub resume_at: u64,
	frames_played: u64,
	pub paused: bool,
	pub loop_mode: LoopMode,
	heard: HashMap<String, (String, u64)>,
	heard_frames: u64,
	current_started: u64,
	skip_by: Option<Who>,
	last_listeners: Vec<Who>,
	/// Link actually played for a `Search` track (avoids a new search that could land on another video).
	resolved_url: Option<String>,
	/// Unknown duration (live stream, radio): no resume at a position.
	live: bool,
	seek_skew: i64,
}

/// Track interrupted by a blind test, to be put back.
struct Interrupted {
	track: Track,
	resume_at: u64,
	frames_played: u64,
	resolved_url: Option<String>,
	live: bool,
}

pub struct Player {
	pub queue: VecDeque<Track>,
	pub current: Option<Track>,
	stream: Option<Stream>,
	preload: Option<Stream>,
	/// Next track being prepared before its decoding starts.
	prepared: Option<Prepared>,
	/// Prepare the next track ahead of its turn (needs `info_cache`, see `set_prepare_ahead`).
	prepare_ahead: bool,
	pub paused: bool,
	volume: u8,
	gain: f32,
	pub loop_mode: LoopMode,
	encoder: Encoder,
	opus_buf: Vec<u8>,
	sending: bool,
	preload_failed: Option<u64>,
	/// Consecutive playback failures (so a whole playlist is not drained in errors).
	failures: u32,
	next_id: u64,
	notice_tx: mpsc::UnboundedSender<Notice>,
	tools: ToolsConfig,
	audio: AudioConfig,
	/// Bot language, for the announcements and the playback errors (`set_lang`).
	lang: Lang,
	/// Messages to show in the channel chat.
	pub announcements: Vec<Announcement>,
	/// Finished plays, to be recorded in the history (statistics).
	pub finished: Vec<crate::stats::Entry>,
	/// Start of playback of the current track (Unix seconds).
	current_started: u64,
	/// Frames of the current track heard by each listener (`heard_key` → latest nickname, frames):
	/// someone who changes nickname during the track stays one listener.
	heard: HashMap<String, (String, u64)>,
	/// Frames of the current track already credited to listeners.
	heard_frames: u64,
	/// Listeners present at the last measurement: they get the remainder at the end of the track.
	last_listeners: Vec<Who>,
	/// Who asked to skip the current track.
	skip_by: Option<Who>,
	/// Gap (frames) between the time actually played of the current track and its position,
	/// accumulated over its seeks ("go to"): positive after seeking backwards.
	seek_skew: i64,
	/// Streams replaced by a seek: a failure they might still report is ignored.
	sought_away: VecDeque<u64>,
	/// Blind test in progress: normal playback is set aside in `stash`.
	blind: bool,
	stash: Option<Stash>,
	excerpts: Vec<Excerpt>,
	/// Excerpt being played (slot number).
	active_excerpt: Option<u64>,
	fading: Option<Fading>,
	excerpt_events: Vec<(u64, ExcerptEvent)>,
	/// Excerpt decoding streams (recognises their notices, even after they have been removed).
	excerpt_streams: HashSet<u64>,
}

impl Player {
	pub fn new(audio: AudioConfig, tools: ToolsConfig, notice_tx: mpsc::UnboundedSender<Notice>) -> anyhow::Result<Self> {
		let mut encoder = Encoder::new(SampleRate::Hz48000, Channels::Stereo, Application::Audio)
			.map_err(|e| anyhow::anyhow!("Could not create the Opus encoder: {}", e))?;
		encoder
			.set_bitrate(Bitrate::BitsPerSecond(audio.bitrate_kbps as i32 * 1000))
			.map_err(|e| anyhow::anyhow!("Invalid Opus bitrate: {}", e))?;
		let _ = encoder.set_signal(Signal::Music);
		let mut p = Self {
			queue: VecDeque::new(),
			current: None,
			stream: None,
			preload: None,
			prepared: None,
			prepare_ahead: false,
			paused: false,
			volume: 0,
			gain: 0.0,
			loop_mode: LoopMode::Off,
			encoder,
			opus_buf: vec![0; 4000],
			sending: false,
			preload_failed: None,
			failures: 0,
			next_id: 1,
			notice_tx,
			tools,
			audio: audio.clone(),
			lang: Lang::default(),
			announcements: Vec::new(),
			finished: Vec::new(),
			current_started: 0,
			heard: HashMap::new(),
			heard_frames: 0,
			last_listeners: Vec::new(),
			skip_by: None,
			seek_skew: 0,
			sought_away: VecDeque::new(),
			blind: false,
			stash: None,
			excerpts: Vec::new(),
			active_excerpt: None,
			fading: None,
			excerpt_events: Vec::new(),
			excerpt_streams: HashSet::new(),
		};
		p.set_volume(audio.volume);
		Ok(p)
	}

	pub fn volume(&self) -> u8 {
		self.volume
	}

	/// New audio / tools settings (applied to the next tracks; bitrate and volume right away).
	pub fn set_config(&mut self, audio: AudioConfig, tools: ToolsConfig) {
		if audio.bitrate_kbps != self.audio.bitrate_kbps {
			if let Err(e) = self.encoder.set_bitrate(Bitrate::BitsPerSecond(audio.bitrate_kbps as i32 * 1000)) {
				tracing::warn!("Opus bitrate rejected: {}", e);
			}
		}
		self.audio = audio;
		let extraction_changed = !info_cache::same_extraction(&self.tools, &tools);
		self.tools = tools;
		let v = self.volume;
		self.set_volume(v);
		if extraction_changed {
			// yt-dlp's proxy, cookies or arguments changed: the info extracted so far, or still
			// being extracted for the next track, is not used; that track is prepared again.
			info_cache::set_tools(&self.tools);
			self.prepared = None;
			self.sync_prepared();
		}
	}

	/// Prepares the next track while the current one plays, keeping what it finds in
	/// `info_cache` (which must be initialised).
	pub fn set_prepare_ahead(&mut self, on: bool) {
		self.prepare_ahead = on;
		self.sync_prepared();
	}

	/// Bot language (at startup and whenever the settings change).
	pub fn set_lang(&mut self, l: Lang) {
		self.lang = l;
	}

	pub fn max_volume(&self) -> u8 {
		self.audio.max_volume
	}

	/// Volume 0-100, quadratic curve (sounds more natural than a linear one).
	pub fn set_volume(&mut self, v: u8) -> u8 {
		self.volume = v.min(self.audio.max_volume);
		let x = f32::from(self.volume) / 100.0;
		self.gain = x * x;
		self.volume
	}

	/// Nothing to play (during a blind test: no interrupted track to resume).
	pub fn is_idle(&self) -> bool {
		match &self.stash {
			Some(s) => s.current.is_none(),
			None => self.current.is_none(),
		}
	}

	/// Total number of tracks (current + queue; during a blind test, those of the set-aside queue).
	pub fn len(&self) -> usize {
		match &self.stash {
			Some(s) => s.queue.len() + usize::from(s.current.is_some()),
			None => self.queue.len() + usize::from(self.current.is_some()),
		}
	}

	/// The bot is playing something (a track or a blind test).
	pub fn is_active(&self) -> bool {
		self.current.is_some() || self.blind
	}

	/// A blind test is in progress (normal playback set aside).
	pub fn is_blind(&self) -> bool {
		self.blind
	}

	/// Playback set aside during the blind test.
	pub fn stash(&self) -> Option<&Stash> {
		self.stash.as_ref()
	}

	fn new_id(&mut self) -> u64 {
		let id = self.next_id;
		self.next_id += 1;
		id
	}

	/// Adds a track (`playlist`: the saved playlist it comes from).
	pub fn enqueue(
		&mut self,
		info: TrackInfo,
		by: impl Into<Who>,
		notify: Option<Notify>,
		playlist: Option<&str>,
		front: bool,
	) -> Enqueued {
		let playlist = playlist.map(str::to_string);
		let Who { name, uid } = by.into();
		let track = Track { id: self.new_id(), info, requested_by: name, requested_uid: uid, notify, playlist };
		if let Some(stash) = self.stash.as_mut() {
			// Blind test: nothing is started, the track waits for the end of the game.
			let pos = if front {
				stash.queue.push_front(track);
				1
			} else {
				stash.queue.push_back(track);
				stash.queue.len()
			};
			return Enqueued::Stashed(pos);
		}
		if front {
			self.queue.push_front(track);
		} else {
			self.queue.push_back(track);
		}
		if self.current.is_none() {
			self.start_next();
			Enqueued::Playing
		} else {
			self.sync_preload();
			Enqueued::Queued(if front { 1 } else { self.queue.len() })
		}
	}

	/// Playback position of the current track (seconds).
	pub fn position(&self) -> u64 {
		self.stream.as_ref().map_or(0, |s| s.frames_played * FRAME_SAMPLES as u64 / 48_000)
	}

	/// The current track is waiting for sound at the position targeted by a seek ("go to"): the
	/// published position is already the new one, but it does not advance yet.
	pub fn seeking(&self) -> bool {
		self.stream.as_ref().is_some_and(|s| s.sought && s.frames_played == s.start_frames && !s.decoder_done && s.rx.is_empty())
	}

	/// Frames of the current track actually played (position corrected for its seeks).
	fn played_frames(&self) -> u64 {
		let pos = self.stream.as_ref().map_or(0, |s| s.frames_played);
		u64::try_from((pos as i64).saturating_add(self.seek_skew)).unwrap_or(0)
	}

	/// Resumes the track with id `track_id` at `secs` seconds (capped at the duration minus one
	/// second), using the same mechanism as resuming after a blind test. Pause is kept; no history
	/// entry and no announcement. Returns the position used.
	pub fn seek(&mut self, track_id: u64, secs: u64) -> Result<u64, SeekError> {
		if self.blind {
			return Err(SeekError::Blind);
		}
		let Some(track) = self.current.clone() else { return Err(SeekError::Idle) };
		if track.id != track_id {
			return Err(SeekError::Changed);
		}
		let duration = match track.info.duration {
			Some(d) if d > 0 => d,
			_ => return Err(SeekError::Live),
		};
		let target = secs.min(duration - 1);
		// Listening so far is credited to the last people present, at the old position.
		let last = std::mem::take(&mut self.last_listeners);
		self.credit_heard(&last);
		self.last_listeners = last;
		let (old_frames, resolved, old_id) =
			self.stream.as_ref().map_or((0, None, None), |s| (s.frames_played, s.resolved_url.clone(), Some(s.id)));
		let mut stream = self.spawn_from(&track, target, resolved);
		stream.frames_played = target * FRAMES_PER_SEC;
		stream.start_frames = stream.frames_played;
		stream.sought = true;
		self.seek_skew = self.seek_skew.saturating_add(old_frames as i64 - stream.frames_played as i64);
		self.heard_frames = stream.frames_played;
		if let Some(id) = old_id {
			if self.sought_away.len() >= 8 {
				self.sought_away.pop_front();
			}
			self.sought_away.push_back(id);
		}
		// The old stream (and its yt-dlp / ffmpeg) stops here; preloading will wait until the new one
		// has finished decoding.
		self.stream = Some(stream);
		self.sync_preload();
		Ok(target)
	}

	/// Pauses or resumes (no effect during a blind test).
	pub fn set_paused(&mut self, paused: bool) {
		if !self.blind {
			self.paused = paused;
		}
	}

	/// Skips the current track; `by` is recorded in the history (who skipped it).
	pub fn skip(&mut self, by: impl Into<Who>) -> Option<Track> {
		if self.blind {
			return None;
		}
		let skipped = self.current.clone();
		if skipped.is_some() {
			self.skip_by = Some(by.into());
			self.end_current(EndReason::Skipped);
		}
		skipped
	}

	/// Skips the current track because `by` took it out of its saved playlist: the repeat modes do not
	/// play it again, and its later copies from the same playlist leave the queue (those added by
	/// hand or from another playlist stay). Returns the track and the number of copies removed.
	pub fn drop_current(&mut self, by: impl Into<Who>) -> Option<(Track, usize)> {
		if self.blind {
			return None;
		}
		let track = self.current.clone()?;
		let before = self.queue.len();
		if let Some(from) = &track.playlist {
			let key = crate::library::track_key(&track.info);
			self.queue.retain(|t| t.playlist.as_ref() != Some(from) || crate::library::track_key(&t.info) != key);
		}
		let copies = before - self.queue.len();
		self.skip_by = Some(by.into());
		self.end_current(EndReason::Removed);
		Some((track, copies))
	}

	/// Periodic measurement (every second) of the people present in the bot's channel: the audio
	/// sent since the previous measurement is credited to them. The time counted is that of the
	/// frames actually played, so pauses, buffering and dropouts are excluded.
	pub fn note_listeners(&mut self, mut people: Vec<Who>) {
		people.sort_unstable_by(|a, b| a.name.cmp(&b.name).then(a.uid.cmp(&b.uid)));
		people.dedup();
		self.credit_heard(&people);
		self.last_listeners = people;
	}

	fn credit_heard(&mut self, people: &[Who]) {
		let played = self.stream.as_ref().map_or(0, |s| s.frames_played);
		let delta = played.saturating_sub(self.heard_frames);
		self.heard_frames = played;
		if delta == 0 || self.current.is_none() {
			return;
		}
		// The same identity connected twice (a computer and a phone) is credited once.
		let mut credited = std::collections::HashSet::new();
		for w in people {
			let key = heard_key(w);
			if !credited.insert(key.clone()) {
				continue;
			}
			if let Some((name, v)) = self.heard.get_mut(&key) {
				*v += delta;
				if *name != w.name {
					name.clone_from(&w.name);
				}
			} else if self.heard.len() < MAX_HEARD {
				self.heard.insert(key, (w.name.clone(), delta));
			}
		}
	}

	/// Records the end of playback of the current track for the statistics.
	fn record(&mut self, end: &str) {
		// The remainder since the last measurement goes to the last known listeners.
		let last = std::mem::take(&mut self.last_listeners);
		self.credit_heard(&last);
		self.last_listeners = last;
		let heard_frames = std::mem::take(&mut self.heard);
		self.heard_frames = 0;
		let skipped_by = self.skip_by.take();
		let Some(t) = &self.current else { return };
		let frames = self.played_frames();
		let secs = frames * FRAME_SAMPLES as u64 / 48_000;
		// Track stopped or skipped before its first sound: nothing to count (only real failures are).
		if frames == 0 && end != "echec" {
			return;
		}
		let (heard, heard_uid) = heard_by_name(heard_frames);
		let skipped_by = skipped_by.filter(|_| end == "passe");
		self.finished.push(crate::stats::Entry {
			skipped_ms: 0,
			skipped_segments: 0,
			video: None,
			t: self.current_started,
			title: t.info.title.clone(),
			link: t.info.link.clone(),
			src: crate::library::source_of_track(&t.info).to_string(),
			by: t.requested_by.clone(),
			secs,
			dur: t.info.duration,
			end: end.to_string(),
			listeners: None,
			heard,
			skipped_uid: skipped_by.as_ref().and_then(|w| w.uid.clone()),
			skipped_by: skipped_by.map(|w| w.name),
			by_uid: t.requested_uid.clone(),
			heard_uid,
		});
	}

	pub fn stop(&mut self) {
		if self.blind {
			return;
		}
		self.record("arret");
		self.queue.clear();
		self.become_idle();
	}

	/// A new queue must not inherit a pause or a streak of failures from the previous one.
	fn become_idle(&mut self) {
		self.failures = 0;
		self.current = None;
		self.stream = None;
		self.preload = None;
		self.paused = false;
		self.sync_prepared();
	}

	pub fn clear_queue(&mut self) -> usize {
		if self.blind {
			return 0;
		}
		let n = self.queue.len();
		self.queue.clear();
		self.sync_preload();
		n
	}

	pub fn shuffle(&mut self) {
		if self.blind {
			return;
		}
		self.queue.make_contiguous().shuffle(&mut rand::rng());
		self.sync_preload();
	}

	/// Removes track number `pos` (1 = next).
	pub fn remove(&mut self, pos: usize) -> Option<Track> {
		if self.blind {
			return None;
		}
		let t = if pos >= 1 { self.queue.remove(pos - 1) } else { None };
		self.sync_preload();
		t
	}

	/// Removes the track with id `id` from the queue.
	pub fn remove_id(&mut self, id: u64) -> Option<Track> {
		if self.blind {
			return None;
		}
		let pos = self.queue.iter().position(|t| t.id == id)?;
		let t = self.queue.remove(pos);
		self.sync_preload();
		t
	}

	/// Moves the track with id `id` to position `to` (0 = next).
	pub fn move_id(&mut self, id: u64, to: usize) -> bool {
		if self.blind {
			return false;
		}
		let Some(pos) = self.queue.iter().position(|t| t.id == id) else { return false };
		let Some(t) = self.queue.remove(pos) else { return false };
		let to = to.min(self.queue.len());
		self.queue.insert(to, t);
		self.sync_preload();
		true
	}

	/// Removes the next `n` tracks from the queue (put back at the end when repeating the queue).
	pub fn drop_next(&mut self, n: usize) {
		if self.blind {
			return;
		}
		for _ in 0..n {
			let Some(t) = self.queue.pop_front() else { break };
			if self.loop_mode == LoopMode::Queue {
				self.queue.push_back(t);
			}
		}
		self.sync_preload();
	}

	pub fn set_loop(&mut self, mode: LoopMode) {
		if self.blind {
			return;
		}
		self.loop_mode = mode;
		self.sync_preload();
	}

	/// To be called every 20 ms: returns the next audio packet to send.
	pub fn tick(&mut self) -> Option<OutPacket> {
		// An excerpt fading out finishes its ramp before anything else.
		if let Some(packet) = self.tick_fading() {
			return Some(packet);
		}
		if self.blind {
			return self.tick_excerpt();
		}
		if self.paused {
			return self.end_transmission();
		}
		// Several attempts: when a track ends, the next (preloaded) one follows within the same
		// frame, without a gap.
		for _ in 0..4 {
			let Some(stream) = self.stream.as_mut() else { break };
			match stream.rx.try_recv() {
				Ok(frame) => {
					stream.frames_played += 1;
					let played = stream.frames_played - stream.start_frames;
					if played % PREPARE_CHECK_FRAMES == PREPARE_AFTER_FRAMES {
						self.prepare_next();
					}
					return self.encode(frame, 1.0);
				}
				// Buffering (start of the track or slow network).
				Err(mpsc::error::TryRecvError::Empty) => return None,
				Err(mpsc::error::TryRecvError::Disconnected) => {
					// A resume that produces no sound is a failure, not a normal end.
					let reason = if stream.frames_played > stream.start_frames { EndReason::Finished } else { EndReason::Failed };
					self.end_current(reason);
				}
			}
		}
		self.end_transmission()
	}

	/// Fade-out: one frame of the fading excerpt, or the end of transmission once the ramp is
	/// over. `None`: no fade in progress, normal playback continues.
	fn tick_fading(&mut self) -> Option<OutPacket> {
		let fading = self.fading.as_mut()?;
		if fading.left > 0 {
			if let Ok(frame) = fading.stream.rx.try_recv() {
				fading.left -= 1;
				fading.stream.frames_played += 1;
				let gain = fade_gain(fading.left);
				return self.encode(frame, gain);
			}
		}
		self.fading = None;
		self.end_transmission()
	}

	/// Playback in blind test mode: only the active excerpt (the normal pause is ignored).
	fn tick_excerpt(&mut self) -> Option<OutPacket> {
		let Some(slot) = self.active_excerpt else { return self.end_transmission() };
		let Some(i) = self.excerpts.iter().position(|e| e.slot == slot) else {
			self.active_excerpt = None;
			return self.end_transmission();
		};
		let stream = &mut self.excerpts[i].stream;
		match stream.rx.try_recv() {
			Ok(frame) => {
				stream.frames_played += 1;
				self.encode(frame, 1.0)
			}
			Err(mpsc::error::TryRecvError::Empty) => None,
			Err(mpsc::error::TryRecvError::Disconnected) => {
				self.excerpts.remove(i);
				self.active_excerpt = None;
				self.excerpt_events.push((slot, ExcerptEvent::Ended));
				self.end_transmission()
			}
		}
	}

	fn encode(&mut self, mut frame: Frame, fade: f32) -> Option<OutPacket> {
		apply_gain(&mut frame, self.gain * fade);
		match self.encoder.encode(&frame, &mut self.opus_buf) {
			Ok(len) => {
				self.sending = true;
				Some(OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusMusic, data: &self.opus_buf[..len] }))
			}
			Err(e) => {
				tracing::error!("Opus encoding error: {}", e);
				None
			}
		}
	}

	/// Empty packet = end of transmission for TeamSpeak clients.
	pub(crate) fn end_transmission(&mut self) -> Option<OutPacket> {
		if self.sending {
			self.sending = false;
			Some(OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusMusic, data: &[] }))
		} else {
			None
		}
	}

	pub fn on_notice(&mut self, notice: Notice) {
		match notice {
			Notice::DecoderDone { stream_id } => {
				if self.excerpt_streams.remove(&stream_id) {
					if let Some(e) = self.excerpts.iter_mut().find(|e| e.stream.id == stream_id) {
						e.stream.decoder_done = true;
						if !e.ready {
							e.ready = true;
							self.excerpt_events.push((e.slot, ExcerptEvent::Ready));
						}
					}
					return;
				}
				for s in [self.stream.as_mut(), self.preload.as_mut()].into_iter().flatten() {
					if s.id == stream_id {
						s.decoder_done = true;
					}
				}
				self.sync_preload();
			}
			Notice::Resolved { stream_id, url } => {
				for s in [self.stream.as_mut(), self.preload.as_mut()].into_iter().flatten() {
					if s.id == stream_id {
						s.resolved_url = Some(url.clone());
					}
				}
			}
			Notice::ExcerptReady { stream_id } => {
				if let Some(e) = self.excerpts.iter_mut().find(|e| e.stream.id == stream_id) {
					if !e.ready {
						e.ready = true;
						self.excerpt_events.push((e.slot, ExcerptEvent::Ready));
					}
				}
			}
			Notice::DecoderFailed { stream_id, reason, .. } if self.excerpt_streams.remove(&stream_id) => {
				// Never announce an excerpt: it would reveal the title.
				tracing::debug!("Unplayable excerpt: {}", reason);
				if let Some(i) = self.excerpts.iter().position(|e| e.stream.id == stream_id) {
					let slot = self.excerpts[i].slot;
					// An excerpt already playing plays what it received, then ends with `Ended`.
					if self.active_excerpt != Some(slot) {
						self.excerpts.remove(i);
						self.excerpt_events.push((slot, ExcerptEvent::Failed));
					}
				}
			}
			Notice::DecoderFailed { stream_id, title, reason, .. } if self.sought_away.contains(&stream_id) => {
				// Stream already replaced by a seek within the track: nothing to announce.
				tracing::debug!("Old stream of \"{}\" failed after a seek: {}", title, reason);
			}
			Notice::DecoderFailed { stream_id, title, reason, notify } => {
				if self.preload.as_ref().is_some_and(|p| p.id == stream_id) {
					// Preload failed: try again when its turn comes.
					tracing::warn!("Could not preload \"{}\": {}", title, reason);
					self.preload_failed = self.preload.take().map(|p| p.track_id);
				} else {
					tracing::warn!("Could not play \"{}\": {}", title, reason);
					let msg = could_not_play(&title, &reason, self.lang);
					self.announcements.push(Announcement::Error { msg, notify });
				}
			}
		}
	}

	fn end_current(&mut self, reason: EndReason) {
		self.record(match &reason {
			EndReason::Finished => "fini",
			EndReason::Skipped | EndReason::Removed => "passe",
			EndReason::Failed => "echec",
		});
		let finished = self.current.take();
		self.stream = None;
		if matches!(reason, EndReason::Failed) {
			self.failures += 1;
			if self.failures >= MAX_FAILURES && !self.queue.is_empty() {
				let n = self.queue.len();
				self.stop();
				let msg = too_many_failures(n, self.lang);
				self.announcements.push(Announcement::Error { msg, notify: None });
				return;
			}
		} else {
			self.failures = 0;
		}
		if let Some(track) = finished {
			match (reason, self.loop_mode) {
				(EndReason::Finished, LoopMode::Track) => self.queue.push_front(track),
				(EndReason::Finished | EndReason::Skipped, LoopMode::Queue) => self.queue.push_back(track),
				_ => {}
			}
		}
		self.start_next();
	}

	fn start_next(&mut self) {
		let Some(next) = self.queue.pop_front() else {
			self.become_idle();
			return;
		};
		let stream = match self.preload.take() {
			Some(p) if p.track_id == next.id => p,
			_ => self.spawn(&next),
		};
		if self.preload_failed == Some(next.id) {
			self.preload_failed = None;
		}
		let title = next.display();
		let msg = tr!(self.lang, en: format!("[b]▶ Now playing:[/b] {}", title), fr: format!("[b]▶ Lecture :[/b] {}", title));
		self.announcements.push(Announcement::NowPlaying(msg));
		self.current = Some(next);
		self.current_started = crate::library::now();
		self.heard.clear();
		self.heard_frames = 0;
		self.skip_by = None;
		self.seek_skew = 0;
		self.sought_away.clear();
		self.stream = Some(stream);
		self.sync_preload();
	}

	/// Track played after the current one.
	fn next_track(&self) -> Option<&Track> {
		match self.loop_mode {
			LoopMode::Track => self.current.as_ref(),
			LoopMode::Queue => self.queue.front().or(self.current.as_ref()),
			LoopMode::Off => self.queue.front(),
		}
	}

	/// The next track is preloaded as soon as the current one is fully decoded, so that playback
	/// continues without silence.
	fn sync_preload(&mut self) {
		let current_done = self.stream.as_ref().is_some_and(|s| s.decoder_done);
		let wanted = if current_done { self.next_track().cloned() } else { None };
		match wanted {
			None => self.preload = None,
			Some(t) if Some(t.id) == self.preload_failed => self.preload = None,
			Some(t) => {
				if self.preload.as_ref().map(|p| p.track_id) != Some(t.id) {
					self.preload = Some(self.spawn(&t));
				}
			}
		}
		self.sync_prepared();
	}

	/// The queue or the current track changed: drops the saved stream info of the tracks no
	/// longer queued, and prepares the next track (`prepare_next`).
	fn sync_prepared(&mut self) {
		self.sweep_info();
		self.prepare_next();
	}

	/// Prepares the next track while the current one plays (`decode::prepare`): its link is chosen
	/// and its stream info extracted well before its decoding starts, which then only has to
	/// download.
	fn prepare_next(&mut self) {
		if !self.prepare_ahead || self.blind {
			self.prepared = None;
			return;
		}
		let current_id = self.current.as_ref().map(|t| t.id);
		let preload_id = self.preload.as_ref().map(|p| p.track_id);
		let next = self.next_track().filter(|t| Some(t.id) != current_id && Some(t.id) != preload_id).cloned();
		let Some(next) = next else {
			self.prepared = None;
			return;
		};
		if self.prepared.as_ref().is_some_and(|p| p.track_id == next.id) {
			return;
		}
		if !self.may_prepare() {
			self.prepared = None;
			return;
		}
		let (info, tools, lang) = (next.info.clone(), self.tools.clone(), self.lang);
		let task = PrepTask(tokio::spawn(prepare(info, tools, lang)));
		self.prepared = Some(Prepared { track_id: next.id, task });
	}

	/// The current track has started (its first second is out) and ends within
	/// `PREPARE_AHEAD_SECS`: the next one can be prepared.
	fn may_prepare(&self) -> bool {
		let Some(s) = &self.stream else { return false };
		let started = s.decoder_done || s.frames_played >= s.start_frames + PREPARE_AFTER_FRAMES;
		let left = self.current.as_ref().and_then(|t| t.info.duration).map(|d| d.saturating_sub(self.position()));
		started && left.is_some_and(|l| l <= PREPARE_AHEAD_SECS)
	}

	/// Deletes the stream info saved for tracks that are neither playing nor queued any more
	/// (played, skipped, removed, queue cleared, or never queued), and the stale info. Called when
	/// the queue changes, and regularly by the bot (about once a minute, idle or not).
	pub fn sweep_info(&self) {
		if info_cache::is_empty() {
			return;
		}
		let stash = self.stash.as_ref();
		let tracks = self.queue.iter().chain(self.current.as_ref());
		let tracks = tracks.chain(stash.into_iter().flat_map(|s| s.queue.iter().chain(s.current.as_ref())));
		let mut keep: HashSet<Cow<str>> = tracks.map(|t| info_cache::track_key(&t.info.source)).collect();
		let played =
			[self.stream.as_ref(), self.preload.as_ref()].into_iter().flatten().filter_map(|s| s.resolved_url.as_deref());
		keep.extend(played.chain(stash.and_then(|s| s.resolved_url.as_deref())).map(Cow::Borrowed));
		info_cache::retain(&keep);
	}

	fn spawn(&mut self, track: &Track) -> Stream {
		self.spawn_from(track, 0, None)
	}

	/// Starts decoding a track, from `start` seconds (0 = start, no cut) and from the already
	/// played link `resolved` if known.
	fn spawn_from(&mut self, track: &Track, start: u64, resolved: Option<String>) -> Stream {
		let id = self.new_id();
		let cap = (self.audio.buffer_seconds as usize * 50).max(50);
		let (tx, rx) = mpsc::channel(cap);
		let info = track.info.clone();
		let tools = self.tools.clone();
		let normalize = self.audio.normalize;
		let notice_tx = self.notice_tx.clone();
		let notify = track.notify.clone();
		let plain = start == 0 && resolved.is_none();
		let task_resolved = resolved.clone();
		let lang = self.lang;
		// A preparation of this track still running: the decoding waits for it, then uses its result.
		let prep = if plain { self.prepared.take_if(|p| p.track_id == track.id).map(|p| p.task) } else { None };
		let task = tokio::spawn(async move {
			if let Some(prep) = prep {
				prep.finish().await;
			}
			let title = info.title.clone();
			let result = if plain {
				decode(info, &tools, normalize, tx, None, &notice_tx, id, lang).await
			} else {
				decode_resume(info, task_resolved, start, &tools, normalize, tx, &notice_tx, id, lang).await
			};
			let notice = match result {
				Ok(_) => Notice::DecoderDone { stream_id: id },
				Err(reason) => Notice::DecoderFailed { stream_id: id, title, reason, notify },
			};
			let _ = notice_tx.send(notice);
		});
		let mut stream = Stream::new(id, track.id, rx, task);
		stream.resolved_url = resolved;
		stream
	}

	// --- Blind test ---------------------------------------------------------------------------

	/// Sets aside the current playback (queue, interrupted track and its position, repeat, pause,
	/// listening counters) without recording anything in the history.
	pub fn begin_blind(&mut self) {
		if self.blind {
			return;
		}
		// Listening so far is credited to the last people present.
		let last = std::mem::take(&mut self.last_listeners);
		self.credit_heard(&last);
		let resume_at = self.position();
		let (frames_played, resolved_url) = self.stream.as_ref().map_or((0, None), |s| (s.frames_played, s.resolved_url.clone()));
		let current = self.current.take();
		let live = current.as_ref().is_some_and(|t| t.info.duration.is_none());
		self.stash = Some(Stash {
			queue: std::mem::take(&mut self.queue),
			current,
			resume_at,
			frames_played,
			paused: self.paused,
			loop_mode: self.loop_mode,
			heard: std::mem::take(&mut self.heard),
			heard_frames: self.heard_frames,
			current_started: self.current_started,
			skip_by: self.skip_by.take(),
			last_listeners: last,
			resolved_url,
			live,
			seek_skew: std::mem::take(&mut self.seek_skew),
		});
		// yt-dlp and ffmpeg are killed along with their streams.
		self.stream = None;
		self.preload = None;
		self.prepared = None;
		self.preload_failed = None;
		self.paused = false;
		self.loop_mode = LoopMode::Off;
		self.heard_frames = 0;
		self.excerpts.clear();
		self.active_excerpt = None;
		self.excerpt_events.clear();
		self.excerpt_streams.clear();
		self.blind = true;
	}

	/// End of the blind test: removes the excerpts (except the one fading out, which finishes its
	/// ramp) and resumes the set-aside playback where it stopped.
	pub fn end_blind(&mut self) {
		let Some(left) = self.leave_blind() else { return };
		let Some(interrupted) = left else {
			// No interrupted track: the queue (tracks added during the game) starts.
			if self.current.is_none() && !self.queue.is_empty() {
				self.start_next();
			}
			return;
		};
		let Interrupted { track, resume_at, frames_played, resolved_url, live } = interrupted;
		let start = resume_start(live, resume_at);
		let mut stream = self.spawn_from(&track, start, resolved_url);
		let title = track.display();
		let mut msg = tr!(self.lang, en: format!("[b]▶ Resuming:[/b] {}", title), fr: format!("[b]▶ Reprise :[/b] {}", title));
		if live {
			// Live stream: restarted at the present, the time already listened stays counted.
			stream.frames_played = frames_played;
			stream.start_frames = frames_played;
		} else if start == 0 {
			// Interrupted right at the start: restarted from the beginning. After a seek within the track,
			// the listening already counted is kept (and the time played too).
			if self.seek_skew == 0 {
				self.heard.clear();
			} else {
				self.seek_skew = self.seek_skew.saturating_add(frames_played as i64);
			}
			self.heard_frames = 0;
		} else {
			stream.frames_played = start * FRAMES_PER_SEC;
			stream.start_frames = stream.frames_played;
			let at = fmt_duration(start);
			msg.push_str(&tr!(self.lang, en: format!(" (at {})", at), fr: format!(" (à {})", at)));
		}
		self.announcements.push(Announcement::NowPlaying(msg));
		self.current = Some(track);
		self.stream = Some(stream);
		self.sync_preload();
	}

	/// Bot shutting down during a game: puts the interrupted track back (dummy stream, nothing is
	/// started) so that `stop()` records it with the right number of seconds.
	pub fn abandon_blind(&mut self) {
		self.fading = None;
		let Some(Some(Interrupted { track, frames_played, .. })) = self.leave_blind() else { return };
		let (_, rx) = mpsc::channel(1);
		let id = self.new_id();
		let mut stream = Stream::new(id, track.id, rx, tokio::spawn(async {}));
		stream.frames_played = frames_played;
		stream.start_frames = frames_played;
		self.current = Some(track);
		self.stream = Some(stream);
	}

	/// Leaves blind test mode and restores everything except the interrupted track, returned
	/// separately (`None`: no blind test in progress).
	fn leave_blind(&mut self) -> Option<Option<Interrupted>> {
		if !self.blind {
			return None;
		}
		self.blind = false;
		self.excerpts.clear();
		self.active_excerpt = None;
		self.excerpt_events.clear();
		let s = self.stash.take()?;
		self.queue = s.queue;
		self.paused = s.paused;
		self.loop_mode = s.loop_mode;
		self.heard = s.heard;
		self.heard_frames = s.heard_frames;
		self.current_started = s.current_started;
		self.skip_by = s.skip_by;
		self.last_listeners = s.last_listeners;
		self.seek_skew = s.seek_skew;
		Some(s.current.map(|track| Interrupted {
			track,
			resume_at: s.resume_at,
			frames_played: s.frames_played,
			resolved_url: s.resolved_url,
			live: s.live,
		}))
	}

	/// Starts decoding an excerpt ahead of time (its channel holds the whole excerpt).
	pub fn spawn_excerpt(&mut self, plan: ExcerptSpec) {
		if !self.blind {
			return;
		}
		self.drop_excerpt(plan.slot);
		let id = self.new_id();
		let (tx, rx) = mpsc::channel(((plan.secs + 1) * FRAMES_PER_SEC) as usize);
		let tools = self.tools.clone();
		let normalize = self.audio.normalize;
		let notice_tx = self.notice_tx.clone();
		let lang = self.lang;
		let ExcerptSpec { slot, url, info_json, start, secs, ready_frames, min_frames } = plan;
		let task = tokio::spawn(async move {
			let opts =
				PlayOpts { cut: Some(Cut::Excerpt { start, secs }), info_json, quiet: true, ready: Some((id, ready_frames)) };
			// Only shown in the logs (an excerpt is never announced: it would reveal the title).
			let label = format!("excerpt {}", slot);
			let notice = match play_url(&url, &label, &tools, normalize, &tx, &opts, &notice_tx, lang).await {
				Ok(frames) if frames >= min_frames => {
					if frames < ready_frames {
						let _ = notice_tx.send(Notice::ExcerptReady { stream_id: id });
					}
					Notice::DecoderDone { stream_id: id }
				}
				Ok(frames) => Notice::DecoderFailed {
					stream_id: id,
					title: label,
					reason: format!("excerpt too short ({} frames)", frames),
					notify: None,
				},
				Err(reason) => Notice::DecoderFailed { stream_id: id, title: label, reason, notify: None },
			};
			let _ = notice_tx.send(notice);
		});
		self.excerpt_streams.insert(id);
		self.excerpts.push(Excerpt { slot, stream: Stream::new(id, 0, rx, task), ready: false });
	}

	/// Starts playing an excerpt. `false` if the excerpt is unknown or failed.
	pub fn play_excerpt(&mut self, slot: u64) -> bool {
		if !self.blind || !self.excerpts.iter().any(|e| e.slot == slot) {
			return false;
		}
		if let Some(previous) = self.active_excerpt.filter(|s| *s != slot) {
			self.excerpts.retain(|e| e.slot != previous);
		}
		self.active_excerpt = Some(slot);
		true
	}

	/// Linear gain ramp over 40 frames (0.8 s) applied to the current excerpt, then the stream is
	/// removed and transmission ends.
	pub fn fade_out(&mut self) {
		let Some(slot) = self.active_excerpt.take() else { return };
		let Some(i) = self.excerpts.iter().position(|e| e.slot == slot) else { return };
		let excerpt = self.excerpts.remove(i);
		self.fading = Some(Fading { stream: excerpt.stream, left: FADE_FRAMES });
	}

	/// Removes an excerpt (decoding stopped). An excerpt already fading out finishes its ramp.
	pub fn drop_excerpt(&mut self, slot: u64) {
		self.excerpts.retain(|e| e.slot != slot);
		if self.active_excerpt == Some(slot) {
			self.active_excerpt = None;
		}
	}

	/// Excerpt events since the last collection.
	pub fn take_excerpt_events(&mut self) -> Vec<(u64, ExcerptEvent)> {
		std::mem::take(&mut self.excerpt_events)
	}

	/// Position within the current (or fading) excerpt, in milliseconds.
	pub fn excerpt_position_ms(&self) -> Option<u64> {
		let active = self.active_excerpt.and_then(|slot| self.excerpts.iter().find(|e| e.slot == slot));
		active.map(|e| &e.stream).or(self.fading.as_ref().map(|f| &f.stream)).map(Stream::position_ms)
	}

	/// Reply to `!queue`, in the bot language: current track, then at most `max_lines` queued
	/// tracks and the repeat mode.
	pub fn queue_text(&self, max_lines: usize) -> String {
		let l = self.lang;
		let mut out = String::new();
		match &self.current {
			Some(t) => {
				let state = state_label(self.paused, l);
				let (title, by) = (t.display(), escape(crate::i18n::shown_name(&t.requested_by, l)));
				out.push_str(&tr!(l,
					en: format!("[b]{}:[/b] {} — requested by {}\n", state, title, by),
					fr: format!("[b]{} :[/b] {} — demandé par {}\n", state, title, by),
				));
			}
			None => out.push_str(tr!(l, en: "Nothing is playing.\n", fr: "Rien en cours de lecture.\n")),
		}
		if self.queue.is_empty() {
			out.push_str(tr!(l, en: "The queue is empty.", fr: "La file d'attente est vide."));
		} else {
			let total: u64 = self.queue.iter().filter_map(|t| t.info.duration).sum();
			let total = if total > 0 { format!(", {}", fmt_duration(total)) } else { String::new() };
			let n = self.queue.len();
			out.push_str(&tr!(l,
				en: format!("[b]Queue:[/b] {} {}{}\n", n, l.plural(n as u64, "track", "tracks"), total),
				fr: format!("[b]File d'attente :[/b] {} titre(s){}\n", n, total),
			));
			for (i, t) in self.queue.iter().take(max_lines).enumerate() {
				out.push_str(&format!("{}. {}\n", i + 1, t.display()));
			}
			if n > max_lines {
				out.push_str(&tr!(l,
					en: format!("… and {} more.", n - max_lines),
					fr: format!("… et {} autre(s).", n - max_lines),
				));
			}
		}
		match (self.loop_mode, l) {
			(LoopMode::Off, _) => {}
			(LoopMode::Track, Lang::En) => out.push_str("\n🔂 Repeat track on."),
			(LoopMode::Track, Lang::Fr) => out.push_str("\n🔂 Répétition du titre activée."),
			(LoopMode::Queue, Lang::En) => out.push_str("\n🔁 Repeat queue on."),
			(LoopMode::Queue, Lang::Fr) => out.push_str("\n🔁 Répétition de la file activée."),
		}
		out.trim_end().to_string()
	}
}

/// A track could not be played (`reason`: already in `l`).
fn could_not_play(title: &str, reason: &str, l: Lang) -> String {
	let title = escape(title);
	tr!(l,
		en: format!("[color=red]Could not play[/color] \"{}\": {}", title, reason),
		fr: format!("[color=red]Impossible de lire[/color] « {} » : {}", title, reason),
	)
}

/// Playback stopped after `MAX_FAILURES` failures in a row (`removed`: tracks dropped from the
/// queue).
fn too_many_failures(removed: usize, l: Lang) -> String {
	tr!(l,
		en: format!(
			"[color=red]{} playback failures in a row: playback stopped[/color] ({} {} removed from the queue). \
			 YouTube may be blocking the server: see \"YouTube blocks the bot\" in the documentation.",
			MAX_FAILURES,
			removed,
			l.plural(removed as u64, "track", "tracks")
		),
		fr: format!(
			"[color=red]{} échecs de lecture d'affilée : lecture arrêtée[/color] ({} titre(s) retiré(s) de \
			 la file). YouTube bloque peut-être le serveur : voir « YouTube refuse ce serveur » dans le README.",
			MAX_FAILURES, removed
		),
	)
}

/// Playback state shown before the current track: "▶ Playing" or "⏸ Paused".
pub fn state_label(paused: bool, l: Lang) -> &'static str {
	match (paused, l) {
		(false, Lang::En) => "▶ Playing",
		(false, Lang::Fr) => "▶ En cours",
		(true, Lang::En) => "⏸ Paused",
		(true, Lang::Fr) => "⏸ En pause",
	}
}

/// Fade-out gain factor with `left` frames remaining (strictly decreasing, 0 at the end).
fn fade_gain(left: u32) -> f32 {
	left as f32 / FADE_FRAMES as f32
}

fn apply_gain(frame: &mut [i16], gain: f32) {
	if gain < 0.999 {
		for s in frame.iter_mut() {
			*s = (f32::from(*s) * gain) as i16;
		}
	}
}

/// Resume position of an interrupted track (0 = no cut: live stream restarted at the present,
/// or track interrupted within its first seconds).
fn resume_start(live: bool, resume_at: u64) -> u64 {
	if live || resume_at < RESUME_MIN_SECS {
		0
	} else {
		resume_at
	}
}

/// Link to replay for a resume: the one actually played, otherwise the original link.
fn resume_target(resolved: Option<&str>, source: &Source) -> Option<String> {
	resolved.map(str::to_string).or_else(|| match source {
		Source::Url(u) => Some(u.clone()),
		Source::Search { .. } => None,
	})
}

/// Resuming far into a YouTube track: HTTP seeking on the direct link rather than downloading
/// everything and throwing the beginning away.
fn wants_seek(start: u64, url: &str) -> bool {
	start > SEEK_MIN_SECS && resolve::is_youtube_url(url)
}

#[cfg(test)]
mod tests;
