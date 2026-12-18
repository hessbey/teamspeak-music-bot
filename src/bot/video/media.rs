//! Resolve only canonical platform links. Never send chat input directly to FFmpeg.
use std::process::Stdio;
use std::time::Duration;

use super::{seek, sponsor, twitch, Failure};
use anyhow::{ensure, Context, Result};
use reqwest::Url;
use tokio::{
	io::{AsyncReadExt, AsyncWriteExt},
	net::UdpSocket,
	process::{Child, Command},
	sync::broadcast,
	time::timeout,
};

use super::{
	cadence::Fps,
	encoder::{self, Control, Timeline, PAYLOADS},
	peer::Frame,
};
use crate::config::ToolsConfig;
use crate::config::VideoCodec;

pub(super) struct Source {
	pub name: &'static str,
	url: String,
	live: bool,
}

fn slug(text: &str) -> bool {
	!text.is_empty() && text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn kick(url: &Url, path: &str) -> Option<Source> {
	let (user, suffix) = path.split_once('/').unwrap_or((path, ""));
	if !slug(user) || user.len() > 64 || matches!(user.to_ascii_lowercase().as_str(), "video" | "categories" | "search" | "auth")
	{
		return None;
	}
	let mut canonical = format!("https://kick.com/{user}");
	let mut live = false;
	if let Some(id) = suffix.strip_prefix("videos/") {
		let mut groups = id.split('-');
		for len in [8, 4, 4, 4, 12] {
			let part = groups.next()?;
			if part.len() != len || !part.bytes().all(|c| c.is_ascii_hexdigit()) {
				return None;
			}
		}
		if groups.next().is_some() {
			return None;
		}
		canonical.push_str(&format!("/videos/{}", id.to_ascii_lowercase()));
	} else {
		let clip = if suffix.is_empty() {
			url.query_pairs().find(|(k, _)| k == "clip").map(|(_, v)| v.into_owned())
		} else {
			Some(suffix.strip_prefix("clips/")?.to_string())
		};
		if let Some(id) = clip {
			if id.len() > 128 || !slug(id.strip_prefix("clip_")?) {
				return None;
			}
			canonical.push_str(&format!("/clips/{id}"));
		} else {
			live = true;
		}
	}
	Some(Source { name: "Kick", url: canonical, live })
}

fn tiktok(host: &str, path: &str) -> Option<Source> {
	let short = |s: &str| slug(s) && s.len() <= 64 && !s.contains('-');
	let numeric = |s: &str| (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
	let mut live = false;
	let url = if matches!(host, "vm.tiktok.com" | "vt.tiktok.com") {
		if !short(path) {
			return None;
		}
		format!("https://{host}/{path}/")
	} else if let Some(code) = path.strip_prefix("t/") {
		if !short(code) {
			return None;
		}
		format!("https://www.tiktok.com/t/{code}/")
	} else if let Some(id) = path.strip_prefix("share/live/") {
		if !numeric(id) {
			return None;
		}
		live = true;
		format!("https://m.tiktok.com/share/live/{id}")
	} else {
		if let Some(id) = path.strip_prefix("share/video/").or_else(|| path.strip_prefix("embed/")) {
			if !numeric(id) {
				return None;
			}
		} else {
			let (user, rest) = path.strip_prefix('@')?.split_once('/')?;
			if user.is_empty() || user.len() > 128 || !user.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
				return None;
			}
			live = rest == "live";
			if !live && !numeric(rest.strip_prefix("video/")?) {
				return None;
			}
		}
		format!("https://www.tiktok.com/{path}")
	};
	Some(Source { name: "TikTok", url, live })
}

fn twitch_vod(id: &str) -> Option<Source> {
	(!id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())).then(|| Source {
		name: "Twitch",
		url: format!("https://www.twitch.tv/videos/{id}"),
		live: false,
	})
}

pub(super) fn source(input: &str) -> Option<Source> {
	let url = Url::parse(input).ok()?;
	if !matches!(url.scheme(), "https" | "http") || !url.username().is_empty() || url.password().is_some() || url.port().is_some()
	{
		return None;
	}
	let path = url.path().trim_matches('/');
	let id = match url.host_str()? {
		"kick.com" | "www.kick.com" => return kick(&url, path),
		host @ ("www.tiktok.com" | "tiktok.com" | "m.tiktok.com" | "vm.tiktok.com" | "vt.tiktok.com") => {
			return tiktok(host, path)
		}
		"youtu.be" => path.to_owned(),
		"youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
			if path == "watch" {
				url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned()
			} else {
				let (kind, id) = path.split_once('/')?;
				if !matches!(kind, "live" | "shorts" | "embed") {
					return None;
				}
				id.to_owned()
			}
		}
		"player.twitch.tv" if path.is_empty() => {
			let (_, id) = url.query_pairs().find(|(k, _)| k == "video")?;
			return twitch_vod(id.strip_prefix('v').unwrap_or(&id));
		}
		"twitch.tv" | "www.twitch.tv" | "m.twitch.tv" => {
			let channel = |s: &str| s.len() <= 25 && slug(s) && !s.contains('-');
			return match path.split('/').collect::<Vec<_>>().as_slice() {
				["videos" | "v", id] => twitch_vod(id),
				[user, "videos" | "v", id] if channel(user) => twitch_vod(id),
				[user] if channel(user) && *user != "videos" => {
					Some(Source { name: "Twitch", url: format!("https://www.twitch.tv/{user}"), live: true })
				}
				_ => None,
			};
		}
		_ => return None,
	};
	(id.len() == 11 && slug(&id)).then(|| Source {
		name: "YouTube",
		url: format!("https://www.youtube.com/watch?v={id}"),
		live: false,
	})
}

pub(super) enum Input {
	Vod(Box<seek::Source>, bool),
	Muxed,
	Split,
	Live,
	Twitch(twitch::Relay),
	TikTok(Box<VideoPipe>),
	Copy(bool),
}

pub(super) struct VideoPipe {
	download: Child,
	prefix: Vec<u8>,
}

// Only copy bounded on-demand constrained-baseline AVC. Live playlists need
// timestamp repair, and a copy cannot honour dynamic bitrate changes.
fn can_copy(meta: &str, control: &Control) -> bool {
	let cfg = &control.cfg;
	if cfg.adaptive || cfg.codec != VideoCodec::H264 {
		return false;
	}
	let fields = meta.split_whitespace().collect::<Vec<_>>();
	let [width, height, _, rate, codec, "False"] = fields.as_slice() else {
		return false;
	};
	let Some(avc) = codec.strip_prefix("avc1.").and_then(|s| u32::from_str_radix(s, 16).ok()) else {
		return false;
	};
	let max_width = match cfg.height {
		1080 => 1920,
		720 => 1280,
		_ => 854,
	};
	avc >> 16 == 0x42
		&& avc & 0x4000 != 0
		&& avc & 255 <= control.level()
		&& width.parse::<u16>().is_ok_and(|w| w > 0 && w <= max_width)
		&& height.parse::<u16>().is_ok_and(|h| h > 0 && h <= cfg.height)
		&& control.source_fps() == Some(control.fps())
		&& rate.parse::<f64>().is_ok_and(|r| r > 0.0 && r <= f64::from(control.target()))
}

// Platforms sometimes round 60000/1001 to 60. Probe the selected video only,
// using the same input policy and proxy as playback, without logging signed URLs.
async fn probe(tools: &ToolsConfig, url: Option<&str>, prefix: &[u8]) -> Option<(String, Option<Fps>)> {
	let exe = std::path::Path::new(&tools.ffmpeg).with_file_name(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" });
	let mut cmd = Command::new(exe);
	cmd.args([
		"-v",
		"error",
		"-select_streams",
		"v:0",
		"-show_entries",
		"stream=width,height,avg_frame_rate,r_frame_rate",
		"-of",
		"json",
		"-analyzeduration",
		"1500000",
		"-probesize",
		"1500000",
	]);
	if let Some(url) = url {
		input_options(&mut cmd, tools);
		cmd.args(["-i", url]).stdin(Stdio::null());
	} else {
		cmd.args(["-protocol_whitelist", "pipe", "-i", "pipe:0"]).stdin(Stdio::piped());
	}
	let out = timeout(Duration::from_secs(4), async {
		let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
		if let Some(mut stdin) = child.stdin.take() {
			// The probe can finish before consuming all the supplied bytes.
			let _ = stdin.write_all(prefix).await;
		}
		child.wait_with_output().await.ok()
	})
	.await
	.ok()??;
	if !out.status.success() {
		return None;
	}
	let info: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
	let video = &info["streams"][0];
	let rate = ["avg_frame_rate", "r_frame_rate"].into_iter().find_map(|key| Fps::parse(video[key].as_str()?));
	Some((format!("{} {}", video["width"], video["height"]), rate))
}

pub(super) fn input_options(cmd: &mut Command, tools: &ToolsConfig) {
	if tools.proxy.starts_with("http://") {
		cmd.args(["-http_proxy", &tools.proxy]);
	}
	cmd.args(["-rw_timeout", "15000000", "-protocol_whitelist", "https,tls,tcp,crypto,http"]);
}

// TikTok posts can require the cookies and request headers created during extraction.
// Let yt-dlp keep them private. Probe a bounded prefix, then replay it into the same pipe.
async fn tiktok_post(tools: &ToolsConfig, url: &str, control: &Control) -> Result<(Command, Input)> {
	let format = format!("b[height<={}][protocol=https]/b[protocol=https]", control.cfg.height);
	let mut download = Command::new(&tools.ytdlp)
		.args(crate::resolve::base_args(tools))
		.args([
			"--ignore-config",
			"--no-playlist",
			"--no-warnings",
			"--quiet",
			"--use-extractors",
			"TikTok,vm.tiktok",
			"--downloader",
			"native",
			"-f",
			&format,
			"-o",
			"-",
			"--",
			url,
		])
		.stdin(Stdio::null())
		.stderr(Stdio::null())
		.stdout(Stdio::piped())
		.kill_on_drop(true)
		.spawn()?;
	let mut prefix = Vec::new();
	download.stdout.as_mut().context("missing TikTok pipe")?.take(256 * 1024).read_to_end(&mut prefix).await?;
	ensure!(!prefix.is_empty(), "TikTok returned no video");
	let (meta, rate) = probe(tools, None, &prefix).await.unwrap_or_default();
	control.configure(&meta, rate);
	let mut cmd = Command::new(&tools.ffmpeg);
	cmd.args(["-nostdin", "-loglevel", "error", "-protocol_whitelist", "pipe", "-re", "-i", "pipe:0"]);
	Ok((cmd, Input::TikTok(Box::new(VideoPipe { download, prefix }))))
}

// Only return a fixed diagnosis. Extractor output can include private URLs and headers.
fn twitch_vod_error(stderr: &[u8]) -> Failure {
	let message = String::from_utf8_lossy(stderr).to_ascii_lowercase();
	if ["subscriber-only", "subscribers only", "vod_manifest_restricted", "unauthorized_entitlements"]
		.iter()
		.any(|s| message.contains(s))
	{
		Failure::TwitchSubscribers
	} else {
		Failure::TwitchVod
	}
}

// A single muxed HLS/HTTP input for broadcasts, or separate video and audio for YouTube VOD.
// Do not log the resolved URLs: these can contain signed access tokens.
pub(super) async fn resolve(tools: &ToolsConfig, source: Source, control: &Control) -> Result<(Command, Input)> {
	if source.name == "TikTok" && !source.live {
		return timeout(Duration::from_secs(40), tiktok_post(tools, &source.url, control)).await?;
	}
	let cfg = &control.cfg;
	let h = cfg.height;
	let vod = source.name == "Twitch" && !source.live;
	let format = if source.name == "TikTok" {
		// Some TikTok live playlists advertise stale HLS renditions. Prefer HTTPS FLV.
		format!("b[format_id^=flv-][height<=?{h}][protocol=https]/b[protocol=https]/b[protocol=m3u8_native]")
	} else {
		format!("bv[height<={h}][protocol=https]+ba[protocol=https]/b[height<={h}]/b/bv[protocol=https]+ba[protocol=https]")
	};
	let out = timeout(
		Duration::from_secs(40),
		Command::new(&tools.ytdlp)
			.args(crate::resolve::base_args(tools))
			// YouTube can advertise signed formats that already return HTTP 403.
			// Validate both tracks before announcing a stream to TeamSpeak.
			.args((source.name == "YouTube").then_some("--check-formats"))
			.args([
				"--no-playlist",
				"--no-warnings",
				"--quiet",
				"--print",
				"%(width)s %(height)s %(fps)s %(tbr)s %(vcodec)s %(is_live)s",
				"--print",
				"%(duration)s",
				"--print",
				"%(urls)s",
				"-f",
				&format,
				"--",
				&source.url,
			])
			.stdin(Stdio::null())
			.stderr(if vod { Stdio::piped() } else { Stdio::null() })
			.kill_on_drop(true)
			.output(),
	)
	.await??;
	if vod && !out.status.success() {
		return Err(twitch_vod_error(&out.stderr).into());
	}
	ensure!(out.status.success(), "yt-dlp could not resolve {}", source.name);
	let output = String::from_utf8(out.stdout)?;
	let mut lines = output.lines();
	let meta = lines.next().unwrap_or_default();
	let duration = lines.next().and_then(|s| s.parse::<f64>().ok()).unwrap_or_default();

	let mut urls = lines.map(str::to_owned).collect::<Vec<_>>();
	ensure!(
		(1..=2).contains(&urls.len()) && urls.iter().all(|u| Url::parse(u).is_ok_and(|u| u.scheme() == "https")),
		"unexpected media inputs"
	);
	let advertised = meta.split_whitespace().nth(2).and_then(Fps::parse);
	// A live preroll may have a different rate than the actual channel.
	let live = source.live || meta.ends_with(" True");
	let probed = if advertised.is_none() || (!live && advertised.is_some_and(|f| f.value().fract() == 0.0)) {
		probe(tools, Some(&urls[0]), &[]).await
	} else {
		None
	};
	let detected = probed.as_ref().and_then(|(_, r)| *r).or(advertised);
	let dimensions = probed.as_ref().filter(|_| meta.starts_with("NA ")).map_or(meta, |(size, _)| size);
	control.configure(dimensions, detected);
	if detected.is_none() {
		tracing::warn!("Unknown source frame rate, using a 30 fps fallback");
	}
	if !live && cfg.sponsorblock && duration > 0.0 {
		if let Some(id) = source.url.strip_prefix("https://www.youtube.com/watch?v=") {
			sponsor::prepare(id, duration, control).await;
		}
	}
	if !live && duration.is_finite() && duration >= 1.0 {
		control.enable_playback((duration * 1000.).round() as u64);
		let copy = can_copy(meta, control);
		return Ok((Command::new(&tools.ffmpeg), Input::Vod(Box::new(seek::Source { tools: tools.clone(), urls }), copy)));
	}
	let mut input = if !live && can_copy(meta, control) {
		Input::Copy(urls.len() == 2)
	} else if urls.len() == 2 {
		Input::Split
	} else if source.live {
		Input::Live
	} else {
		Input::Muxed
	};
	if cfg.twitch_ad_filter && source.name == "Twitch" && source.live && urls.len() == 1 {
		control.twitch_status("fallback");
		if tools.proxy.is_empty() {
			let channel = source.url.rsplit('/').next().unwrap_or_default();
			if let Some((url, relay)) = twitch::open(channel, &urls[0], control.clone()).await {
				urls[0] = url;
				input = Input::Twitch(relay);
			}
		}
	}
	Ok((command(tools, &urls, &input, 0), input))
}

fn command(tools: &ToolsConfig, urls: &[String], input: &Input, start: u64) -> Command {
	let mut cmd = Command::new(&tools.ffmpeg);
	cmd.args(["-nostdin", "-loglevel", "error"]);
	for url in urls {
		input_options(&mut cmd, tools);
		if matches!(input, Input::Twitch(_)) {
			// Let the HLS reader fetch ahead while the realtime filters pace playback.
			// A break can end in a tiny segment just before the next playlist reload.
			cmd.args(["-thread_queue_size", "768", "-live_start_index", "-4"]);
		}
		if matches!(input, Input::Live | Input::Twitch(_)) {
			cmd.args(["-reinit_filter", "0"]);
		} else {
			cmd.arg("-re");
		}
		if start > 0 {
			cmd.args(["-ss", &format!("{start}ms")]);
		}
		cmd.args(["-i", url]);
	}
	cmd
}

pub(super) fn scale_filter(control: &Control) -> String {
	let fps = control.fps();
	let (w, h) = control.size();
	format!("fps={fps},scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1")
}

// A seek replaces readers and their UDP sockets, never the WebRTC tracks.
// Map only published packets, so discarded prebuffered frames leave no RTP gaps.
pub(super) struct Publisher {
	packets: broadcast::Sender<Frame>,
	clocks: [Timeline; 3],
	progress: sponsor::Progress,
	cuts: Vec<sponsor::Cut>,
	start: u64,
}
impl Publisher {
	pub fn send(&mut self, i: usize, mut frame: Frame, control: &Control) {
		let data = std::sync::Arc::make_mut(&mut frame.bytes);
		if i == 2 {
			self.clocks[i].remap(data, 960);
			self.progress.observe(u32::from_be_bytes(data[4..8].try_into().unwrap()), &self.cuts, control);
		} else {
			self.clocks[i].map(data, control.fps());
		}
		let _ = self.packets.send(frame);
	}
	pub fn start(&self) -> u64 {
		self.start
	}
	pub fn finish(&self, control: &Control) {
		self.progress.finish(&self.cuts, control);
	}
}

pub(super) async fn stream(
	cmd: Command,
	input: Input,
	packets: broadcast::Sender<Frame>,
	control: Control,
	tool: &str,
) -> Result<()> {
	let mut output =
		Publisher { packets, clocks: Default::default(), progress: Default::default(), cuts: control.cuts(), start: 0 };
	let Input::Vod(source, copy) = input else {
		return pump(cmd, input, &mut output, &control, tool).await;
	};
	loop {
		control.clear_encoders();
		let p = control.playback().context("missing video clock")?;
		if p.paused {
			control.changed(p.revision, true).await;
			continue;
		}
		output.start = p.position_ms;
		output.progress = sponsor::Progress::at(output.start, p.revision, &output.cuts);
		let split = source.urls.len() == 2;
		// Copy can only begin on a keyframe. Decode on manual seeks.
		if !output.cuts.is_empty() || (split && (!copy || output.start > 0)) {
			let (socket, url) = video_socket().await?;
			match seek::play(&source, &control, &mut output, socket, &url, p.revision).await? {
				seek::Outcome::End => return Ok(()),
				seek::Outcome::Restart => continue,
			}
		}
		let input = if copy && output.start == 0 { Input::Copy(split) } else { Input::Muxed };
		let cmd = command(&source.tools, &source.urls, &input, output.start);
		tokio::select! {
			biased;
			_ = control.changed(p.revision,false) => {},
			result = pump(cmd,input,&mut output,&control,tool) => return result,
		}
	}
}

async fn video_socket() -> Result<(UdpSocket, String)> {
	let video = UdpSocket::bind("127.0.0.1:0").await?;
	// A 1080p keyframe can arrive as hundreds of RTP fragments in one burst,
	// especially when both encoders emit keyframes at the same time.
	if let Err(e) = socket2::SockRef::from(&video).set_recv_buffer_size(4 * 1024 * 1024) {
		tracing::warn!("Could not increase the local video receive buffer: {e}");
	}
	let url = format!("rtp://{}?pkt_size=1150", video.local_addr()?);
	Ok((video, url))
}

async fn pump(mut cmd: Command, input: Input, output: &mut Publisher, control: &Control, tool: &str) -> Result<()> {
	let (video, url) = video_socket().await?;
	let audio = UdpSocket::bind("127.0.0.1:0").await?;
	// Twitch HLS transitions can jump by hours, or switch from 30 to 60 fps. Pace
	// after decoding, keeping ordinary frame intervals and replacing only jumps.
	let fps = control.fps();
	let timing = if matches!(input, Input::Live | Input::Twitch(_)) {
		format!("setpts='if(isnan(PREV_INPTS),0,PREV_OUTPTS+if(between(PTS-PREV_INPTS,1,0.2/TB),PTS-PREV_INPTS,1/({fps})/TB))',realtime,")
	} else {
		String::new()
	};

	let copy = matches!(input, Input::Copy(_));
	cmd.args(["-map", "0:v:0", "-an"]);
	if copy {
		control.copied();
		cmd.args(["-c:v", "copy", "-bsf:v", "h264_mp4toannexb", "-f", "rtp", "-payload_type", "102", &url]);
	} else {
		let filter = format!("{timing}{}", scale_filter(control));
		cmd.args(["-vf", &filter, "-pix_fmt", "yuv420p", "-threads", "2", "-f", "rawvideo", "pipe:1"]);
	}
	if matches!(input, Input::Live | Input::Twitch(_)) {
		cmd.args(["-af", "asetpts=N/SR/TB,arealtime"]);
	}
	let mut child = cmd
		.args([
			"-map",
			if matches!(input, Input::Split | Input::Copy(true)) { "1:a:0" } else { "0:a:0" },
			"-vn",
			"-c:a",
			"libopus",
			"-ar",
			"48000",
			"-ac",
			"2",
			"-b:a",
			"112k",
			"-f",
			"rtp",
			"-payload_type",
			"111",
			&format!("rtp://{}?pkt_size=1150", audio.local_addr()?),
		])
		.stdin(if matches!(input, Input::TikTok(_)) { Stdio::piped() } else { Stdio::null() })
		.stdout(if copy { Stdio::null() } else { Stdio::piped() })
		.stderr(Stdio::null())
		.kill_on_drop(true)
		.spawn()
		.context("starting FFmpeg")?;
	let mut v = [0; 1500];
	let mut a = [0; 1500];

	let mut last = [tokio::time::Instant::now(); 3];
	let mut seen = [false; 3];
	let stdout = child.stdout.take();
	let sink = child.stdin.take();
	let (_relay, pipe) = match input {
		Input::Twitch(r) => (Some(r), None),
		Input::TikTok(p) => (None, Some(p)),
		_ => (None, None),
	};
	let feed = async move {
		if let Some(pipe) = pipe {
			let VideoPipe { mut download, prefix } = *pipe;
			let mut sink = sink.context("missing FFmpeg input")?;
			sink.write_all(&prefix).await?;
			let mut rest = download.stdout.take().context("missing TikTok output")?;
			tokio::io::copy(&mut rest, &mut sink).await?;
			drop(sink);
			ensure!(download.wait().await?.success(), "TikTok transfer interrupted");
		}
		Ok::<_, anyhow::Error>(())
	};
	let pipeline = async {
		tokio::try_join!(feed, async {
			if let Some(pipe) = stdout {
				encoder::encode(pipe, control, tool, &url).await?;
			}
			Ok::<_, anyhow::Error>(())
		})?;
		ensure!(child.wait().await?.success(), "FFmpeg stopped unexpectedly");
		Ok::<_, anyhow::Error>(())
	};
	tokio::pin!(pipeline);
	let mut watchdog = tokio::time::interval(Duration::from_secs(1));
	loop {
		let (i, data) = tokio::select! {
		n=audio.recv(&mut a)=>{let n=n?;if n<12||a[1]&127!=111{continue;} (2,&a[..n])}
		n=video.recv(&mut v)=>{
		let n=n?;
		if n<12{continue;}
		let Some(i)=PAYLOADS.iter().position(|pt|*pt==v[1]&127)else{continue;};

		(i,&v[..n])
		}
		done=&mut pipeline=>{
		done?;
		ensure!(seen[2] && (seen[0]||seen[1]),"FFmpeg ended without a complete stream");
		return Ok(());
		}
		_=watchdog.tick()=>{
		for (i,kbps) in control.targets().into_iter().enumerate(){if kbps==0{last[i]=tokio::time::Instant::now();}}
		for (i,t) in last.iter().enumerate(){ensure!(t.elapsed()<Duration::from_secs(25),"{} stalled for 25s",["VP8","H.264","audio"][i]);}
		continue;
		}
		};
		last[i] = tokio::time::Instant::now();
		seen[i] = true;
		output.send(i, Frame { audio: i == 2, bytes: data.into() }, control);
	}
}
#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn kick_and_tiktok_single_video_links() {
		for (url, name, live, canonical) in [
			("https://www.kick.com/test-name?ref=1", "Kick", true, "https://kick.com/test-name"),
			(
				"https://kick.com/test/videos/01a0251f-ef48-702d-9289-d66922da0e84",
				"Kick",
				false,
				"https://kick.com/test/videos/01a0251f-ef48-702d-9289-d66922da0e84",
			),
			("https://kick.com/test?clip=clip_1234&ref=1", "Kick", false, "https://kick.com/test/clips/clip_1234"),
			("https://kick.com/test/clips/clip_1234", "Kick", false, "https://kick.com/test/clips/clip_1234"),
			(
				"https://www.tiktok.com/@a.b/video/1234567?is_from_webapp=1",
				"TikTok",
				false,
				"https://www.tiktok.com/@a.b/video/1234567",
			),
			("https://tiktok.com/@a_b/live?ref=abc", "TikTok", true, "https://www.tiktok.com/@a_b/live"),
			("https://m.tiktok.com/share/live/1234", "TikTok", true, "https://m.tiktok.com/share/live/1234"),
			("https://vm.tiktok.com/ZTa1/", "TikTok", false, "https://vm.tiktok.com/ZTa1/"),
			("https://vt.tiktok.com/ZTa1?x=42", "TikTok", false, "https://vt.tiktok.com/ZTa1/"),
			("https://www.tiktok.com/t/ZTaaa", "TikTok", false, "https://www.tiktok.com/t/ZTaaa/"),
		] {
			let s = source(url).unwrap();
			assert_eq!((s.name, s.live, s.url.as_str()), (name, live, canonical));
		}
		for invalid in [
			"https://kick.com/test/videos",
			"https://kick.com/test/videos/1234",
			"https://kick.com/test/clips",
			"https://kick.com/test?clip=bad",
			"https://kick.com/test?clip=clip_a%2Fb",
			"https://kick.com/categories",
			"https://kick.com.example.org/me",
			"https://tiktok.com/@user",
			"https://tiktok.com/@user/video/no",
			"https://vm.tiktok.com/a/b",
			"https://tiktok.com/@user/photo/123",
			"https://tiktok.com@localhost/@user/live",
			"https://www.tiktok.com:8000/@user/live",
		] {
			assert!(source(invalid).is_none(), "{invalid}");
		}
	}

	#[test]
	fn passthrough_requires_matching_limits_and_codec() {
		let mut c =
			Control::new(crate::config::VideoConfig { codec: VideoCodec::H264, adaptive: false, ..Default::default() }, [0, 0]);
		let ok = "1920 1080 30 4000 avc1.42E028 False";
		c.configure(ok, Fps::parse("30"));
		assert!(can_copy(ok, &c));
		let fast = "1920 1080 60 7000 avc1.42E02A False";
		c.configure(fast, Fps::parse("60"));
		assert!(can_copy(fast, &c));
		c.cfg.fps = 30;
		assert!(!can_copy(fast, &c));
		c.cfg.fps = 0;
		c.configure(ok, Fps::parse("30"));
		for bad in ["avc1.640028", "avc1.4d4028", "avc1.420028", "avc1.42E033", "unknown"] {
			assert!(!can_copy(&ok.replace("avc1.42E028", bad), &c));
		}
		assert!(!can_copy(&ok.replace("4000", "6000"), &c));
		assert!(!can_copy(&ok.replace("False", "True"), &c));
		c.cfg.adaptive = true;
		assert!(!can_copy(ok, &c));
	}
	#[test]
	fn platform_links() {
		assert!(source("https://www.twitch.tv/someone_tv/").unwrap().live);
		for link in [
			"https://www.twitch.tv/videos/2961415778",
			"https://m.twitch.tv/videos/2961415778/?ref=abc",
			"https://twitch.tv/streamer/v/2961415778",
			"https://player.twitch.tv/?parent=example.org&video=v2961415778",
		] {
			let replay = source(link).unwrap();
			assert!(!replay.live);
			assert_eq!(replay.url, "https://www.twitch.tv/videos/2961415778");
		}
		for url in [
			"https://youtu.be/abcdefgh123?t=45",
			"https://www.youtube.com/watch?v=abcdefgh123&list=PL123",
			"https://youtube.com/live/abcdefgh123",
			"https://m.youtube.com/shorts/abcdefgh123",
		] {
			assert_eq!(source(url).unwrap().url, "https://www.youtube.com/watch?v=abcdefgh123");
		}
		for path in ["someone_tv", "videos/1234"] {
			assert_eq!(
				source(&format!("https://twitch.tv/{path}?ref=abc")).unwrap().url,
				format!("https://www.twitch.tv/{path}")
			);
		}
		for url in [
			"file:///etc/passwd",
			"https://twitch.tv.example.org/user",
			"https://youtube.com@127.0.0.1/watch?v=abcdefgh123",
			"https://twitch.tv:8000/x",
			"https://youtube.com/redirect?q=test",
			"https://youtube.com/watch?v=hello",
			"https://twitch.tv/videos/abc",
			"https://twitch.tv/videos/",
			"https://player.twitch.tv/?video=v1%2F2",
			"https://twitch.tv/user/v/123/extra",
			"-f best",
		] {
			assert!(source(url).is_none(), "{url}");
		}
	}

	#[test]
	fn twitch_access_errors_are_sanitized() {
		for msg in [
			"You must be logged into an account that has access to this subscriber-only content",
			"Your account does not have access to this subscriber-only content",
		] {
			assert_eq!(twitch_vod_error(msg.as_bytes()), Failure::TwitchSubscribers);
		}
		let err = twitch_vod_error(b"HTTP 404 https://example.org/?token=private");
		assert_eq!(err, Failure::TwitchVod);
		assert!(!err.to_string().contains("private"));
	}
}
