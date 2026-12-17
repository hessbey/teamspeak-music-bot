//! Resolve only canonical platform links. Never send chat input directly to FFmpeg.
use std::process::Stdio;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use reqwest::Url;
use tokio::{net::UdpSocket, process::Command, sync::broadcast, time::timeout};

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
	twitch_live: bool,
}

pub(super) fn source(input: &str) -> Option<Source> {
	let url = Url::parse(input).ok()?;
	if !matches!(url.scheme(), "https" | "http") || !url.username().is_empty() || url.password().is_some() || url.port().is_some()
	{
		return None;
	}
	let path = url.path().trim_matches('/');
	let valid = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
	let id = match url.host_str()? {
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
		"twitch.tv" | "www.twitch.tv" | "m.twitch.tv" => {
			let video = path
				.strip_prefix("videos/")
				.is_some_and(|v| !v.is_empty() && v.len() <= 20 && v.bytes().all(|b| b.is_ascii_digit()));
			let channel = path.len() <= 25 && valid(path) && !path.contains('-');
			return (video || channel).then(|| Source {
				name: "Twitch",
				url: format!("https://www.twitch.tv/{path}"),
				twitch_live: channel,
			});
		}
		_ => return None,
	};
	(id.len() == 11 && valid(&id)).then(|| Source {
		name: "YouTube",
		url: format!("https://www.youtube.com/watch?v={id}"),
		twitch_live: false,
	})
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Input {
	Muxed,
	Split,
	TwitchLive,
	Copy(bool),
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
async fn probe_rate(tools: &ToolsConfig, url: &str) -> Option<Fps> {
	let exe = std::path::Path::new(&tools.ffmpeg).with_file_name(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" });
	let mut cmd = Command::new(exe);
	cmd.args([
		"-v",
		"error",
		"-select_streams",
		"v:0",
		"-show_entries",
		"stream=avg_frame_rate,r_frame_rate",
		"-of",
		"json",
		"-analyzeduration",
		"1500000",
		"-probesize",
		"1500000",
	]);
	input_options(&mut cmd, tools);
	let out = timeout(
		Duration::from_secs(4),
		cmd.args(["-i", url]).stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).output(),
	)
	.await
	.ok()?
	.ok()?;
	if !out.status.success() {
		return None;
	}
	let info: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
	let video = &info["streams"][0];
	["avg_frame_rate", "r_frame_rate"].into_iter().find_map(|key| Fps::parse(video[key].as_str()?))
}

fn input_options(cmd: &mut Command, tools: &ToolsConfig) {
	if tools.proxy.starts_with("http://") {
		cmd.args(["-http_proxy", &tools.proxy]);
	}
	cmd.args(["-rw_timeout", "15000000", "-protocol_whitelist", "https,tls,tcp,crypto,http"]);
}

// A single muxed HLS/HTTP input for broadcasts, or separate video and audio for YouTube VOD.
// Do not log the resolved URLs: these can contain signed access tokens.
pub(super) async fn resolve(tools: &ToolsConfig, source: Source, control: &Control) -> Result<(Command, Input)> {
	let cfg = &control.cfg;
	let h = cfg.height;
	let format =
		format!("bv[height<={h}][protocol=https]+ba[protocol=https]/b[height<={h}]/b/bv[protocol=https]+ba[protocol=https]");
	let out = timeout(
		Duration::from_secs(40),
		Command::new(&tools.ytdlp)
			.args(crate::resolve::base_args(tools))
			.args([
				"--no-playlist",
				"--no-warnings",
				"--quiet",
				"--print",
				"%(width)s %(height)s %(fps)s %(tbr)s %(vcodec)s %(is_live)s",
				"--print",
				"%(urls)s",
				"-f",
				&format,
				"--",
				&source.url,
			])
			.stdin(Stdio::null())
			.stderr(Stdio::null())
			.kill_on_drop(true)
			.output(),
	)
	.await??;
	ensure!(out.status.success(), "yt-dlp could not resolve {}", source.name);
	let output = String::from_utf8(out.stdout)?;
	let mut lines = output.lines();
	let meta = lines.next().unwrap_or_default();

	let urls = lines.map(str::to_owned).collect::<Vec<_>>();
	ensure!(
		(1..=2).contains(&urls.len()) && urls.iter().all(|u| Url::parse(u).is_ok_and(|u| u.scheme() == "https")),
		"unexpected media inputs"
	);
	let advertised = meta.split_whitespace().nth(2).and_then(Fps::parse);
	// A live preroll may have a different rate than the actual channel.
	let live = source.twitch_live || meta.ends_with(" True");
	let detected = if advertised.is_none() || (!live && advertised.is_some_and(|f| f.value().fract() == 0.0)) {
		probe_rate(tools, &urls[0]).await.or(advertised)
	} else {
		advertised
	};
	control.configure(meta, detected);
	if detected.is_none() {
		tracing::warn!("Unknown source frame rate, using a 30 fps fallback");
	}
	let input = if !live && can_copy(meta, control) {
		Input::Copy(urls.len() == 2)
	} else if urls.len() == 2 {
		Input::Split
	} else if source.twitch_live {
		Input::TwitchLive
	} else {
		Input::Muxed
	};
	Ok((command(tools, &urls, input), input))
}

fn command(tools: &ToolsConfig, urls: &[String], input: Input) -> Command {
	let mut cmd = Command::new(&tools.ffmpeg);
	cmd.args(["-nostdin", "-loglevel", "error"]);
	for url in urls {
		input_options(&mut cmd, tools);
		if input == Input::TwitchLive {
			cmd.args(["-reinit_filter", "0"]);
		} else {
			cmd.arg("-re");
		}
		cmd.args(["-i", url]);
	}
	cmd
}

pub(super) async fn stream(
	mut cmd: Command,
	input: Input,
	packets: broadcast::Sender<Frame>,
	control: Control,
	tool: &str,
) -> Result<()> {
	let video = UdpSocket::bind("127.0.0.1:0").await?;
	// A 1080p keyframe can arrive as hundreds of RTP fragments in one burst,
	// especially when both encoders emit keyframes at the same time.
	if let Err(e) = socket2::SockRef::from(&video).set_recv_buffer_size(4 * 1024 * 1024) {
		tracing::warn!("Could not increase the local video receive buffer: {e}");
	}
	let audio = UdpSocket::bind("127.0.0.1:0").await?;
	let endpoint = |s: &UdpSocket| -> std::io::Result<String> { Ok(format!("rtp://{}?pkt_size=1150", s.local_addr()?)) };
	// Twitch HLS transitions can jump by hours, or switch from 30 to 60 fps. Pace
	// after decoding, keeping ordinary frame intervals and replacing only jumps.
	let fps = control.fps();
	let timing = if input == Input::TwitchLive {
		format!("setpts='if(isnan(PREV_INPTS),0,PREV_OUTPTS+if(between(PTS-PREV_INPTS,1,0.2/TB),PTS-PREV_INPTS,1/({fps})/TB))',realtime,")
	} else {
		String::new()
	};
	let url = endpoint(&video)?;
	let (w, h) = control.size();

	let copy = matches!(input, Input::Copy(_));
	cmd.args(["-map", "0:v:0", "-an"]);
	if copy {
		control.copied();
		cmd.args(["-c:v", "copy", "-bsf:v", "h264_mp4toannexb", "-f", "rtp", "-payload_type", "102", &url]);
	} else {
		let filter=format!("{timing}fps={fps},scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1");
		cmd.args(["-vf", &filter, "-pix_fmt", "yuv420p", "-threads", "2", "-f", "rawvideo", "pipe:1"]);
	}
	if input == Input::TwitchLive {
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
			&endpoint(&audio)?,
		])
		.stdin(Stdio::null())
		.stdout(if copy { Stdio::null() } else { Stdio::piped() })
		.stderr(Stdio::null())
		.kill_on_drop(true)
		.spawn()
		.context("starting FFmpeg")?;
	let mut v = [0; 1500];
	let mut a = [0; 1500];
	let mut timelines = [Timeline::default(), Timeline::default()];
	let mut last = [tokio::time::Instant::now(); 3];
	let mut seen = [false; 3];
	let stdout = child.stdout.take();
	let pipeline = async {
		if let Some(pipe) = stdout {
			encoder::encode(pipe, &control, tool, &url).await?;
		}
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
		timelines[i].map(&mut v[..n],fps);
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
		let _ = packets.send(Frame { audio: i == 2, bytes: data.into() });
	}
}
#[cfg(test)]
mod tests {
	use super::*;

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
		assert!(source("https://www.twitch.tv/someone_tv/").unwrap().twitch_live);
		assert!(!source("https://www.twitch.tv/videos/1234").unwrap().twitch_live);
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
			"-f best",
		] {
			assert!(source(url).is_none(), "{url}");
		}
	}
}
