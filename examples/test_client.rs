//! Test client: connects to the TeamSpeak server, writes to the bot (channel chat or private
//! message), moves around, and analyses the received audio (packets, RMS volume, dominant
//! frequency).
//!
//! Usage: cargo run --example test_client -- [options] <address> "<wait_s>|<step>" ...
//!
//! Options:
//!   --name <nickname>      client nickname (default: Testeur)
//!   --identity <file>      TeamSpeak identity to load, or to create and save (fixed UID)
//!   --print-uid            prints the identity's UID (base64) and exits without connecting;
//!                          computed with the TeamSpeak 3 formula: a TeamSpeak 6 server assigns
//!                          a different one (the one `!uid` returns)
//!   --channel <name>       channel joined on connect (sub-channel: Parent/Child)
//!   --code-file <file>     writes there the 6-digit dashboard login code received in private
//!   --log <file>           received messages, one JSON line per message
//!   --bot-name <nickname>  bot nickname (default: first client that is neither us nor ServerQuery)
//!
//! Steps, each run "wait" seconds after the previous one:
//!   <text>           message in the channel chat
//!   PM <text>        private message to the bot
//!   MOVE <channel>   joins this channel (sub-channel: Parent/Child)
//!   MKCHAN <name>    creates a temporary channel and moves into it
//!   MUTE / UNMUTE    mutes / unmutes its own sound (speakers, client_output_muted)
//!   NOOUTPUT / OUTPUT  disables / enables its audio output (client_output_hardware)
//!   MICMUTE / MICUNMUTE  mutes / unmutes its microphone (client_input_muted)
//!   AWAY [message]   marks itself away; BACK: back again
//!   NICK <nickname>  changes its nickname (same identity)
//!   MUTEBOT / UNMUTEBOT  mutes / unmutes the bot for this client only (clientmute /
//!                    clientunmute): the server stops sending us its voice, without telling the bot
//!   SPEAK <s>        talks for <s> seconds (330 Hz tone, 50 voice packets per second)
//!   WAITPM <regex>   waits at most 15 s for a matching private message from the bot (messages
//!                    received since the previous step count); otherwise exits with code 2
//!   QUIT             disconnects cleanly
//! A "-" step makes the client read the following steps from standard input, one per line, as
//! they arrive (driven by a script). With no step left, the client disconnects 3 s later.
//!
//! The audio is summarised second by second during the session ("[audio]" lines), then in full
//! at the end.

#[path = "../src/identity.rs"]
mod identity;

/// Writes a file readable only by its owner (same rule as the bot, for the identity).
mod settings {
	pub fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
		#[cfg(unix)]
		{
			use std::io::Write;
			use std::os::unix::fs::OpenOptionsExt;
			let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
			f.write_all(data)
		}
		#[cfg(not(unix))]
		{
			std::fs::write(path, data)
		}
	}
}

use std::collections::{BTreeMap, VecDeque};
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use audiopus::coder::Decoder;
use audiopus::{Channels, SampleRate};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use futures::prelude::*;
use regex::Regex;
use tokio::io::AsyncBufReadExt;
use tokio::sync::mpsc;
use tsclientlib::data::ChannelOptions;
use tsclientlib::events::Event;
use tsclientlib::prelude::*;
use tsclientlib::{ChannelId, ClientId, Connection, DisconnectOptions, MessageTarget, StreamItem};
use tsproto_packets::packets::{AudioData, CodecType, OutAudio};

/// Identity security level (TeamSpeak servers' default, same as the bot).
const IDENTITY_LEVEL: u8 = 8;
/// How long to wait for a private message from the bot (WAITPM step).
const WAITPM_TIMEOUT: Duration = Duration::from_secs(15);
/// Exit code when WAITPM received nothing.
const EXIT_WAITPM: i32 = 2;
/// Duration of a sent voice packet (SPEAK step) and number of samples at 48 kHz.
const FRAME: Duration = Duration::from_millis(20);
const FRAME_SAMPLES: usize = 960;

#[derive(Debug, Clone)]
enum Action {
	Channel(String),
	Pm(String),
	Move(String),
	MkChan(String),
	WaitPm(Regex),
	Status(Status),
	/// Mute the bot for this client only (true), or unmute it.
	MuteBot(bool),
	/// Talk for this many seconds.
	Speak(f64),
	Quit,
}

/// Change of this client's own state, visible to other clients.
#[derive(Debug, Clone, PartialEq)]
enum Status {
	/// Sound muted (true) or restored.
	OutputMuted(bool),
	/// Audio output enabled (true) or disabled.
	Output(bool),
	/// Microphone muted (true) or restored.
	InputMuted(bool),
	/// Away with this message, or back (None).
	Away(Option<String>),
	/// New nickname.
	Nick(String),
}

#[derive(Debug, Clone)]
struct Step {
	wait: f64,
	action: Action,
}

#[derive(Debug, Default)]
struct Opts {
	address: String,
	name: String,
	identity: Option<PathBuf>,
	print_uid: bool,
	channel: Option<String>,
	code_file: Option<PathBuf>,
	log: Option<PathBuf>,
	bot_name: Option<String>,
	steps: Vec<Step>,
	/// Following steps are read from standard input.
	stdin: bool,
}

/// Parses a "wait|action" step.
fn parse_step(s: &str) -> Result<Step, String> {
	let (wait, msg) = s.split_once('|').ok_or_else(|| format!("step \"{}\": expected wait|message", s))?;
	let wait: f64 = wait.trim().parse().map_err(|_| format!("step \"{}\": invalid wait", s))?;
	if !wait.is_finite() || wait < 0.0 {
		return Err(format!("step \"{}\": invalid wait", s));
	}
	let arg = |p: &str| msg.strip_prefix(p).map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
	let status = match msg.trim() {
		"MUTE" => Some(Status::OutputMuted(true)),
		"UNMUTE" => Some(Status::OutputMuted(false)),
		"NOOUTPUT" => Some(Status::Output(false)),
		"OUTPUT" => Some(Status::Output(true)),
		"MICMUTE" => Some(Status::InputMuted(true)),
		"MICUNMUTE" => Some(Status::InputMuted(false)),
		"AWAY" => Some(Status::Away(Some(String::new()))),
		"BACK" => Some(Status::Away(None)),
		_ => arg("AWAY ").map(|m| Status::Away(Some(m))).or_else(|| arg("NICK ").map(Status::Nick)),
	};
	let action = if let Some(n) = arg("SPEAK ") {
		let secs: f64 = n.parse().map_err(|_| format!("step \"{}\": invalid duration", s))?;
		if !secs.is_finite() || secs <= 0.0 {
			return Err(format!("step \"{}\": invalid duration", s));
		}
		Action::Speak(secs)
	} else if msg.trim() == "QUIT" {
		Action::Quit
	} else if msg.trim() == "MUTEBOT" {
		Action::MuteBot(true)
	} else if msg.trim() == "UNMUTEBOT" {
		Action::MuteBot(false)
	} else if let Some(st) = status {
		Action::Status(st)
	} else if let Some(t) = msg.strip_prefix("PM ") {
		Action::Pm(t.to_string())
	} else if let Some(c) = arg("MOVE ") {
		Action::Move(c)
	} else if let Some(c) = arg("MKCHAN ") {
		Action::MkChan(c)
	} else if let Some(r) = arg("WAITPM ") {
		Action::WaitPm(Regex::new(&r).map_err(|e| format!("step \"{}\": invalid regex ({})", s, e))?)
	} else {
		Action::Channel(msg.to_string())
	};
	Ok(Step { wait, action })
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Opts, String> {
	let mut o = Opts { name: "Testeur".into(), ..Opts::default() };
	let mut address = None;
	let mut it = args.into_iter();
	while let Some(a) = it.next() {
		let mut value = |opt: &str| it.next().ok_or_else(|| format!("{} needs a value", opt));
		match a.as_str() {
			"--name" => o.name = value("--name")?,
			"--identity" => o.identity = Some(value("--identity")?.into()),
			"--print-uid" => o.print_uid = true,
			"--channel" => o.channel = Some(value("--channel")?),
			"--code-file" => o.code_file = Some(value("--code-file")?.into()),
			"--log" => o.log = Some(value("--log")?.into()),
			"--bot-name" => o.bot_name = Some(value("--bot-name")?),
			"-" if address.is_some() => o.stdin = true,
			_ if a.starts_with("--") => return Err(format!("unknown option: {}", a)),
			_ if address.is_none() => address = Some(a),
			_ if o.stdin => return Err("no step is accepted after \"-\"".into()),
			_ => o.steps.push(parse_step(&a)?),
		}
	}
	if o.name.trim().is_empty() {
		return Err("--name: empty nickname".into());
	}
	if o.print_uid && o.identity.is_none() {
		return Err("--print-uid needs --identity <file>".into());
	}
	o.address = address.unwrap_or_else(|| "127.0.0.1".into());
	Ok(o)
}

/// Dashboard login code contained in a private message from the bot.
fn login_code(text: &str) -> Option<String> {
	static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
	// The bot writes in its language (English or French).
	let re = RE.get_or_init(|| Regex::new(r"(?:Code de connexion au tableau de bord : |Dashboard login code: )(\d{6})").unwrap());
	re.captures(text).map(|c| c[1].to_string())
}

/// TeamSpeak UID of an identity, encoded the way the bot does it.
fn uid_of(id: &tsclientlib::Identity) -> String {
	B64.encode(id.key().to_pub().get_uid_no_base64())
}

/// Approximate frequency of a signal from its zero crossings.
fn frequency(zero_crossings: u64, samples: u64) -> f64 {
	if samples == 0 {
		return 0.0;
	}
	zero_crossings as f64 / 2.0 / (samples as f64 / 48000.0)
}

/// Channel given by its name or by a "Parent/Child" path.
fn find_channel(state: &tsclientlib::data::Connection, path: &str) -> Option<ChannelId> {
	if !path.contains('/') {
		return state.channels.values().find(|c| c.name == path.trim()).map(|c| c.id);
	}
	let mut parent = ChannelId(0);
	for part in path.split('/').map(str::trim).filter(|p| !p.is_empty()) {
		parent = state.channels.values().find(|c| c.parent == parent && c.name == part)?.id;
	}
	Some(parent).filter(|id| id.0 != 0)
}

/// Client that represents the bot.
fn bot_client(state: &tsclientlib::data::Connection, bot_name: Option<&str>) -> Option<ClientId> {
	let mut others: Vec<_> = state
		.clients
		.values()
		.filter(|c| c.id != state.own_client && !matches!(c.client_type, tsclientlib::ClientType::Query { .. }))
		.collect();
	others.sort_by_key(|c| c.id.0);
	match bot_name {
		Some(n) => others.into_iter().find(|c| c.name == n).map(|c| c.id),
		None => others.first().map(|c| c.id),
	}
}

fn target_name(t: &MessageTarget) -> &'static str {
	match t {
		MessageTarget::Channel => "channel",
		MessageTarget::Server => "server",
		MessageTarget::Client(_) => "private",
		MessageTarget::Poke(_) => "poke",
	}
}

fn write_code(path: &std::path::Path, code: &str) -> std::io::Result<()> {
	let tmp = path.with_extension("tmp");
	std::fs::write(&tmp, code)?;
	std::fs::rename(&tmp, path)
}

/// Statistics for one second of audio.
#[derive(Debug, Default, Clone, Copy)]
struct Second {
	packets: u32,
	empty: u32,
	squares: f64,
	samples: u64,
	crossings: u64,
}

impl Second {
	fn line(&self, sec: u64) -> String {
		let rms = if self.samples > 0 { (self.squares / self.samples as f64).sqrt() } else { 0.0 };
		format!(
			"t={:3}s packets={:3} empty={} rms={:7.0} freq≈{:5.0} Hz",
			sec,
			self.packets,
			self.empty,
			rms,
			frequency(self.crossings, self.samples)
		)
	}
}

fn stdin_lines() -> mpsc::UnboundedReceiver<String> {
	let (tx, rx) = mpsc::unbounded_channel();
	tokio::spawn(async move {
		let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
		while let Ok(Some(l)) = lines.next_line().await {
			if tx.send(l).is_err() {
				break;
			}
		}
	});
	rx
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let opts = match parse_args(std::env::args().skip(1)) {
		Ok(o) => o,
		Err(e) => {
			eprintln!("[test] {}", e);
			std::process::exit(1);
		}
	};

	let identity = match &opts.identity {
		Some(path) => {
			let path = path.clone();
			Some(tokio::task::spawn_blocking(move || identity::load_or_create(&path, IDENTITY_LEVEL)).await??)
		}
		None => None,
	};
	if opts.print_uid {
		if let Some(id) = &identity {
			println!("{}", uid_of(id));
		}
		return Ok(());
	}
	let code = run(opts, identity).await?;
	std::process::exit(code);
}

async fn run(opts: Opts, identity: Option<tsclientlib::Identity>) -> anyhow::Result<i32> {
	let mut log = match &opts.log {
		Some(p) => Some(std::fs::OpenOptions::new().create(true).append(true).open(p)?),
		None => None,
	};
	let mut builder = Connection::build(opts.address.clone()).name(opts.name.clone());
	if let Some(id) = identity {
		println!("[test] UID (computed locally): {}", uid_of(&id));
		builder = builder.identity(id);
	}
	if let Some(ch) = &opts.channel {
		builder = builder.channel(ch.clone());
	}
	let mut con = builder.connect()?;
	loop {
		let item = con.events().next().await;
		match item {
			Some(Ok(StreamItem::BookEvents(_))) => break,
			Some(Ok(_)) => {}
			Some(Err(e)) => anyhow::bail!("connection: {}", e),
			None => anyhow::bail!("closed"),
		}
	}
	tsclientlib::messages::c2s::OutChannelSubscribeAllMessage::new().send(&mut con)?;
	// Let the channel and client lists arrive.
	let until = Instant::now() + Duration::from_secs(2);
	while Instant::now() < until {
		let mut events = con.events();
		tokio::select! { _ = events.next() => {}, _ = tokio::time::sleep(Duration::from_millis(50)) => {} }
	}
	{
		let s = con.get_state()?;
		let me = &s.clients[&s.own_client];
		println!("[test] connected as \"{}\", channel {:?}", me.name, s.channels.get(&me.channel).map(|c| &c.name));
		for c in s.clients.values() {
			println!("[test] client present: {} (channel {:?})", c.name, s.channels.get(&c.channel).map(|c| &c.name));
		}
		match bot_client(s, opts.bot_name.as_deref()) {
			Some(id) => println!("[test] bot: {}", s.clients[&id].name),
			None => println!("[test] bot not found"),
		}
	}

	let start = Instant::now();
	let mut decoder = Decoder::new(SampleRate::Hz48000, Channels::Stereo)?;
	let mut pcm = vec![0i16; 5760 * 2];
	let mut per_sec: BTreeMap<u64, Second> = BTreeMap::new();
	let mut printed_sec: Option<u64> = None;
	let mut last_audio: Option<Instant> = None;
	let mut max_gap = 0f64;

	let mut queue: VecDeque<Step> = opts.steps.iter().cloned().collect();
	let mut stdin = if opts.stdin { Some(stdin_lines()) } else { None };
	let mut last_step = Instant::now();
	// Private messages from the bot received since the previous step.
	let mut recent_pms: Vec<String> = Vec::new();
	let mut waiting: Option<(Regex, Instant)> = None;
	// Channel created by MKCHAN, to join if the server did not move the client into it.
	let mut joining: Option<(String, Instant)> = None;
	let mut exit_code = 0;
	// SPEAK step in progress: end, next packet, packets sent.
	let mut speaking: Option<(Instant, Instant, u64)> = None;
	let mut voice = Voice::new()?;

	loop {
		if let Some(rx) = stdin.as_mut() {
			loop {
				match rx.try_recv() {
					Ok(line) if line.trim().is_empty() => {}
					Ok(line) => match parse_step(line.trim_end_matches('\r')) {
						Ok(s) => queue.push_back(s),
						Err(e) => println!("[test] {}", e),
					},
					Err(mpsc::error::TryRecvError::Empty) => break,
					Err(mpsc::error::TryRecvError::Disconnected) => {
						stdin = None;
						break;
					}
				}
			}
		}

		let now = Instant::now();
		if let Some((re, deadline)) = &waiting {
			if now >= *deadline {
				println!("[test {:6.2}s] WAITPM: nothing received matching \"{}\"", start.elapsed().as_secs_f64(), re);
				exit_code = EXIT_WAITPM;
				break;
			}
		} else if let Some(step) = queue.front() {
			if now >= last_step + Duration::from_secs_f64(step.wait) {
				let step = queue.pop_front().unwrap();
				println!("[test {:6.2}s] >>> {}", start.elapsed().as_secs_f64(), describe(&step.action));
				last_step = now;
				match step.action {
					Action::WaitPm(re) => {
						if recent_pms.iter().any(|m| re.is_match(m)) {
							println!("[test {:6.2}s] WAITPM: received", start.elapsed().as_secs_f64());
						} else {
							waiting = Some((re, now + WAITPM_TIMEOUT));
						}
						recent_pms.clear();
					}
					Action::Quit => break,
					Action::Speak(secs) => speaking = Some((now + Duration::from_secs_f64(secs), now, 0)),
					action => {
						recent_pms.clear();
						if let Some(j) = execute(&mut con, &opts, action)? {
							joining = Some((j, now + Duration::from_secs(5)));
						}
					}
				}
			}
		} else if stdin.is_none() && now >= last_step + Duration::from_secs(3) {
			break;
		}

		if let Some((name, deadline)) = joining.clone() {
			let s = con.get_state()?;
			let own = s.clients[&s.own_client].channel;
			match find_channel(s, &name) {
				Some(id) if id == own => joining = None,
				// The server normally moves the creator into its channel; otherwise, after 1 s, move there.
				Some(id) if now + Duration::from_secs(4) >= deadline => {
					move_to(&mut con, id)?;
					joining = None;
				}
				Some(_) => {}
				None if now >= deadline => {
					println!("[test] channel \"{}\" not found after creating it", name);
					joining = None;
				}
				None => {}
			}
		}

		// Voice packets due (caught up if the loop fell behind), then end of transmission.
		if let Some((end, mut next, mut sent)) = speaking {
			let now = Instant::now();
			while next <= now && next < end {
				if con.send_audio(voice.packet()?).is_ok() {
					sent += 1;
				}
				next += FRAME;
			}
			if next >= end {
				let _ = con.send_audio(Voice::end());
				println!("[test {:6.2}s] SPEAK: {} packets sent", start.elapsed().as_secs_f64(), sent);
				speaking = None;
			} else {
				speaking = Some((end, next, sent));
			}
		}
		let ev = {
			let mut events = con.events();
			let wait = if speaking.is_some() { Duration::from_millis(5) } else { Duration::from_millis(50) };
			tokio::select! {
				e = events.next() => Some(e),
				_ = tokio::time::sleep(wait) => None,
			}
		};
		let sec = start.elapsed().as_secs();
		if let Some(prev) = sec.checked_sub(1) {
			// Live summary of every completed second.
			let from = printed_sec.map_or(0, |p| p + 1);
			for s in from..=prev {
				if let Some(st) = per_sec.get(&s) {
					println!("[audio] {}", st.line(s));
				}
			}
			printed_sec = Some(prev);
		}
		let Some(ev) = ev else { continue };
		match ev {
			Some(Ok(StreamItem::Audio(packet))) => {
				let t = start.elapsed().as_secs_f64();
				let entry = per_sec.entry(sec).or_default();
				if let AudioData::S2C { data, .. } = packet.data().data() {
					entry.packets += 1;
					if data.is_empty() {
						entry.empty += 1;
						continue;
					}
					let now = Instant::now();
					if let Some(l) = last_audio {
						let gap = now.duration_since(l).as_secs_f64();
						if gap > max_gap && t > 1.0 {
							max_gap = gap;
						}
					}
					last_audio = Some(now);
					match decoder.decode(Some(*data), &mut pcm[..], false) {
						Ok(n) => {
							let left: Vec<i16> = pcm[..n * 2].iter().step_by(2).copied().collect();
							for w in left.windows(2) {
								if (w[0] >= 0) != (w[1] >= 0) {
									entry.crossings += 1;
								}
							}
							for s in &left {
								entry.squares += f64::from(*s) * f64::from(*s);
							}
							entry.samples += left.len() as u64;
						}
						Err(e) => println!("[test] decoding error: {}", e),
					}
				}
			}
			Some(Ok(StreamItem::BookEvents(events))) => {
				let bot = con.get_state().ok().and_then(|s| bot_client(s, opts.bot_name.as_deref()));
				for e in events {
					let Event::Message { invoker, message, target } = e else { continue };
					let t = start.elapsed().as_secs_f64();
					let from_bot = Some(invoker.id) == bot;
					println!("[test {:6.2}s] <<< [{:?}] {}: {}", t, target, invoker.name, message);
					if let Some(f) = log.as_mut() {
						let line = serde_json::json!({
							"t": (t * 1000.0).round() / 1000.0,
							"target": target_name(&target),
							"from": invoker.name.to_string(),
							"bot": from_bot,
							"text": message,
						});
						writeln!(f, "{}", line)?;
						f.flush()?;
					}
					if !from_bot || !matches!(target, MessageTarget::Client(_)) {
						continue;
					}
					if let (Some(path), Some(code)) = (&opts.code_file, login_code(&message)) {
						write_code(path, &code)?;
						println!("[test {:6.2}s] login code written to {}", t, path.display());
					}
					if waiting.as_ref().is_some_and(|(re, _)| re.is_match(&message)) {
						println!("[test {:6.2}s] WAITPM: received", t);
						waiting = None;
						last_step = Instant::now();
					} else {
						recent_pms.push(message.to_string());
					}
				}
			}
			Some(Ok(StreamItem::MessageResult(_, Err(e)))) => {
				println!("[test {:6.2}s] command refused by the server: {}", start.elapsed().as_secs_f64(), e)
			}
			Some(Ok(_)) => {}
			Some(Err(e)) => anyhow::bail!("error: {}", e),
			None => anyhow::bail!("disconnected"),
		}
	}

	println!("[test] --- audio received per second ---");
	for (sec, st) in &per_sec {
		println!("[test] {}", st.line(*sec));
	}
	println!("[test] largest gap between two audio packets: {:.2}s", max_gap);
	con.disconnect(DisconnectOptions::new())?;
	let _ = tokio::time::timeout(Duration::from_secs(2), con.events().for_each(|_| future::ready(()))).await;
	println!("[test] disconnected");
	Ok(exit_code)
}

fn move_to(con: &mut Connection, id: ChannelId) -> anyhow::Result<()> {
	let cmd = {
		let s = con.get_state()?;
		s.clients[&s.own_client].client_move(id)
	};
	cmd.send(con)?;
	Ok(())
}

fn describe(a: &Action) -> String {
	match a {
		Action::Channel(t) => t.clone(),
		Action::Pm(t) => format!("PM {}", t),
		Action::Move(c) => format!("MOVE {}", c),
		Action::MkChan(c) => format!("MKCHAN {}", c),
		Action::WaitPm(r) => format!("WAITPM {}", r),
		Action::Status(Status::OutputMuted(true)) => "MUTE".into(),
		Action::Status(Status::OutputMuted(false)) => "UNMUTE".into(),
		Action::Status(Status::Output(false)) => "NOOUTPUT".into(),
		Action::Status(Status::Output(true)) => "OUTPUT".into(),
		Action::Status(Status::InputMuted(true)) => "MICMUTE".into(),
		Action::Status(Status::InputMuted(false)) => "MICUNMUTE".into(),
		Action::Status(Status::Away(Some(m))) if m.is_empty() => "AWAY".into(),
		Action::Status(Status::Away(Some(m))) => format!("AWAY {}", m),
		Action::Status(Status::Away(None)) => "BACK".into(),
		Action::Status(Status::Nick(n)) => format!("NICK {}", n),
		Action::MuteBot(true) => "MUTEBOT".into(),
		Action::MuteBot(false) => "UNMUTEBOT".into(),
		Action::Speak(secs) => format!("SPEAK {}", secs),
		Action::Quit => "QUIT".into(),
	}
}

/// Voice sent by the SPEAK step: a continuous tone, encoded as voice.
struct Voice {
	encoder: audiopus::coder::Encoder,
	buf: Vec<u8>,
	phase: f64,
}

impl Voice {
	fn new() -> anyhow::Result<Self> {
		let encoder = audiopus::coder::Encoder::new(SampleRate::Hz48000, Channels::Mono, audiopus::Application::Voip)?;
		Ok(Self { encoder, buf: vec![0; 1500], phase: 0.0 })
	}

	fn packet(&mut self) -> anyhow::Result<tsproto_packets::packets::OutPacket> {
		let step = 2.0 * std::f64::consts::PI * 330.0 / 48_000.0;
		let frame: Vec<i16> = (0..FRAME_SAMPLES)
			.map(|_| {
				self.phase = (self.phase + step) % (2.0 * std::f64::consts::PI);
				(self.phase.sin() * 8000.0) as i16
			})
			.collect();
		let len = self.encoder.encode(&frame, &mut self.buf)?;
		Ok(OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusVoice, data: &self.buf[..len] }))
	}

	/// Empty packet: end of transmission.
	fn end() -> tsproto_packets::packets::OutPacket {
		OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusVoice, data: &[] })
	}
}

/// Runs a send or move step. Returns the created channel to join (MKCHAN).
fn execute(con: &mut Connection, opts: &Opts, action: Action) -> anyhow::Result<Option<String>> {
	let cmd = {
		let s = con.get_state()?;
		match &action {
			Action::Speak(_) => return Ok(None),
			Action::Channel(text) => s.send_message(MessageTarget::Channel, text),
			Action::Pm(text) => match bot_client(s, opts.bot_name.as_deref()) {
				Some(id) => s.send_message(MessageTarget::Client(id), text),
				None => {
					println!("[test] bot not found: private message not sent");
					return Ok(None);
				}
			},
			Action::Move(name) => {
				match find_channel(s, name) {
					Some(id) => move_to(con, id)?,
					None => println!("[test] channel \"{}\" not found", name),
				}
				return Ok(None);
			}
			Action::MkChan(name) => s.server.add_channel(ChannelOptions::new(name)),
			Action::Status(st) => {
				let u = s.client_update();
				let u = match st {
					Status::OutputMuted(on) => u.set_output_muted(*on),
					Status::Output(on) => u.set_output_hardware_enabled(*on),
					Status::InputMuted(on) => u.set_input_muted(*on),
					Status::Away(m) => u.set_away(m.as_deref()),
					Status::Nick(n) => u.set_name(n),
				};
				u.to_packet()
			}
			Action::MuteBot(on) => {
				let Some(bot) = bot_client(s, opts.bot_name.as_deref()) else {
					println!("[test] bot not found: mute state unchanged");
					return Ok(None);
				};
				// Command missing from tsclientlib: built by hand.
				let mut out = tsproto_packets::packets::OutCommand::new(
					tsproto_packets::packets::Direction::C2S,
					tsproto_packets::packets::Flags::empty(),
					tsproto_packets::packets::PacketType::Command,
					if *on { "clientmute" } else { "clientunmute" },
				);
				out.write_arg("clid", &bot.0);
				// The server's answer is only printed when it is an error.
				out.send_with_result(con)?;
				return Ok(None);
			}
			Action::WaitPm(_) | Action::Quit => return Ok(None),
		}
	};
	cmd.send(con)?;
	Ok(match action {
		Action::MkChan(name) => Some(name),
		_ => None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	fn args(a: &[&str]) -> Result<Opts, String> {
		parse_args(a.iter().map(|s| s.to_string()))
	}

	#[test]
	fn steps() {
		assert!(matches!(parse_step("1|!np").unwrap().action, Action::Channel(ref t) if t == "!np"));
		assert!(matches!(parse_step("0.5|PM !play x").unwrap().action, Action::Pm(ref t) if t == "!play x"));
		assert!(matches!(parse_step("2|MOVE Salle 2").unwrap().action, Action::Move(ref c) if c == "Salle 2"));
		assert!(matches!(parse_step("2|MKCHAN Salle 2").unwrap().action, Action::MkChan(ref c) if c == "Salle 2"));
		assert!(matches!(parse_step("0|QUIT").unwrap().action, Action::Quit));
		let Action::WaitPm(re) = parse_step("0|WAITPM Tu dois être .*canal").unwrap().action else { panic!() };
		assert!(re.is_match("[color=red]Tu dois être dans mon canal « Taverne »"));
		assert_eq!(parse_step("1.5|x").unwrap().wait, 1.5);
		// A text containing | after the first separator is kept whole.
		assert!(matches!(parse_step("1|a|b").unwrap().action, Action::Channel(ref t) if t == "a|b"));
		assert!(parse_step("!np").is_err());
		assert!(parse_step("x|!np").is_err());
		assert!(parse_step("-1|!np").is_err());
		assert!(parse_step("0|WAITPM (").is_err());
		// Without an argument, MOVE is a plain message.
		assert!(matches!(parse_step("1|MOVE").unwrap().action, Action::Channel(_)));
		let status = |s: &str| match parse_step(s).unwrap().action {
			Action::Status(st) => Some(st),
			_ => None,
		};
		assert_eq!(status("0|MUTE"), Some(Status::OutputMuted(true)));
		assert_eq!(status("0|UNMUTE"), Some(Status::OutputMuted(false)));
		assert_eq!(status("0|NOOUTPUT"), Some(Status::Output(false)));
		assert_eq!(status("0|OUTPUT"), Some(Status::Output(true)));
		assert_eq!(status("0|MICMUTE"), Some(Status::InputMuted(true)));
		assert_eq!(status("0|MICUNMUTE"), Some(Status::InputMuted(false)));
		assert_eq!(status("0|AWAY"), Some(Status::Away(Some(String::new()))));
		assert_eq!(status("0|AWAY Parti manger"), Some(Status::Away(Some("Parti manger".into()))));
		assert_eq!(status("0|BACK"), Some(Status::Away(None)));
		assert_eq!(status("0|NICK Testeur 2"), Some(Status::Nick("Testeur 2".into())));
		assert_eq!(status("0|NICK"), None, "a plain message without a nickname");
		assert!(matches!(parse_step("0|MUTEBOT").unwrap().action, Action::MuteBot(true)));
		assert!(matches!(parse_step("0|UNMUTEBOT").unwrap().action, Action::MuteBot(false)));
		assert!(matches!(parse_step("0|SPEAK 6").unwrap().action, Action::Speak(s) if s == 6.0));
		assert!(parse_step("0|SPEAK 0").is_err() && parse_step("0|SPEAK x").is_err());
		// A message that starts with one of these words is still a message.
		assert_eq!(status("0|MUTE le bot"), None);
	}

	#[test]
	fn options() {
		let o = args(&["127.0.0.1", "1|!np"]).unwrap();
		assert_eq!(o.name, "Testeur");
		assert_eq!(o.address, "127.0.0.1");
		assert_eq!(o.steps.len(), 1);
		assert!(!o.stdin);

		let o = args(&[
			"--name",
			"Merlin",
			"--identity",
			"id.json",
			"--channel",
			"Taverne",
			"--code-file",
			"code",
			"--log",
			"log.jsonl",
			"--bot-name",
			"WEJDENE",
			"ts.local",
			"1|!np",
			"-",
		])
		.unwrap();
		assert_eq!(o.name, "Merlin");
		assert_eq!(o.identity.as_deref(), Some(std::path::Path::new("id.json")));
		assert_eq!(o.channel.as_deref(), Some("Taverne"));
		assert_eq!(o.code_file.as_deref(), Some(std::path::Path::new("code")));
		assert_eq!(o.log.as_deref(), Some(std::path::Path::new("log.jsonl")));
		assert_eq!(o.bot_name.as_deref(), Some("WEJDENE"));
		assert_eq!(o.address, "ts.local");
		assert_eq!(o.steps.len(), 1);
		assert!(o.stdin);

		assert_eq!(args(&[]).unwrap().address, "127.0.0.1");
		assert!(args(&["--print-uid"]).is_err(), "--print-uid without an identity");
		assert!(args(&["--identity", "id.json", "--print-uid"]).unwrap().print_uid);
		assert!(args(&["--name"]).is_err());
		assert!(args(&["--inconnue"]).is_err());
		assert!(args(&["h", "-", "1|x"]).is_err(), "nothing after \"-\"");
	}

	#[test]
	fn code_in_private_message() {
		let msg = "[b]Code de connexion au tableau de bord : 048291[/b]\nValable 5 minutes, pour une seule connexion.";
		assert_eq!(login_code(msg).as_deref(), Some("048291"));
		assert_eq!(login_code("Code de connexion au tableau de bord : 12345"), None);
		assert_eq!(login_code("Ajouté à la file."), None);
		assert_eq!(login_code("[b]Dashboard login code: 731904[/b]\nValid for 5 minutes.").as_deref(), Some("731904"));
		assert_eq!(login_code("Dashboard login code: 1234"), None);
	}

	#[test]
	fn frequency_from_crossings() {
		// 440 Hz for 1 s: 880 zero crossings.
		assert!((frequency(880, 48000) - 440.0).abs() < 1e-9);
		assert_eq!(frequency(10, 0), 0.0);
	}
}
