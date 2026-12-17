//! Resolve only canonical platform links. Never send chat input directly to FFmpeg.
use std::process::Stdio;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use reqwest::Url;
use tokio::{net::UdpSocket, process::Command, sync::broadcast, time::timeout};

use super::peer::Frame;
use crate::config::ToolsConfig;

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
}

// A single muxed HLS/HTTP input for broadcasts, or separate video and audio for YouTube VOD.
// Do not log the resolved URLs: these can contain signed access tokens.
pub(super) async fn resolve(tools: &ToolsConfig, source: Source) -> Result<(Command, Input)> {
	let format = "b[height<=720]/bv[height<=720][protocol=https]+ba[protocol=https]/b/bv[protocol=https]+ba[protocol=https]";
	let out = timeout(
		Duration::from_secs(40),
		Command::new(&tools.ytdlp)
			.args(crate::resolve::base_args(tools))
			.args(["--no-playlist", "--no-warnings", "--quiet", "--get-url", "-f", format, "--", &source.url])
			.stdin(Stdio::null())
			.stderr(Stdio::null())
			.kill_on_drop(true)
			.output(),
	)
	.await??;
	ensure!(out.status.success(), "yt-dlp could not resolve {}", source.name);
	let urls = String::from_utf8(out.stdout)?.lines().map(str::to_owned).collect::<Vec<_>>();
	ensure!(
		(1..=2).contains(&urls.len()) && urls.iter().all(|u| Url::parse(u).is_ok_and(|u| u.scheme() == "https")),
		"unexpected media inputs"
	);
	let input = if urls.len() == 2 {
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
		if !tools.proxy.is_empty() && tools.proxy.starts_with("http://") {
			cmd.args(["-http_proxy", &tools.proxy]);
		}
		if input == Input::TwitchLive {
			cmd.args(["-reinit_filter", "0"]);
		} else {
			cmd.arg("-re");
		}
		cmd.args(["-rw_timeout", "15000000", "-protocol_whitelist", "https,tls,tcp,crypto,http", "-i", url]);
	}
	cmd
}

pub(super) async fn stream(mut cmd: Command, input: Input, packets: broadcast::Sender<Frame>) -> Result<()> {
	let video = UdpSocket::bind("127.0.0.1:0").await?;
	let audio = UdpSocket::bind("127.0.0.1:0").await?;
	let endpoint = |s: &UdpSocket| -> std::io::Result<String> { Ok(format!("rtp://{}?pkt_size=1150", s.local_addr()?)) };
	// Twitch HLS transitions can jump by hours, or switch from 30 to 60 fps. Pace
	// after decoding, keeping ordinary frame intervals and replacing only jumps.
	let timing = if input == Input::TwitchLive {
		"setpts='if(isnan(PREV_INPTS),0,PREV_OUTPTS+if(between(PTS-PREV_INPTS,1,0.2/TB),PTS-PREV_INPTS,1/30/TB))',realtime,"
	} else {
		""
	};
	let filter = format!("{timing}fps=30,scale=1280:720:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1");
	// One encode for the whole channel. Periodic keyframes let a viewer join mid-stream.
	cmd.args([
		"-map",
		"0:v:0",
		"-an",
		"-vf",
		&filter,
		"-pix_fmt",
		"yuv420p",
		"-c:v",
		"libvpx",
		"-deadline",
		"realtime",
		"-cpu-used",
		"6",
		"-threads",
		"4",
		"-lag-in-frames",
		"0",
		"-g",
		"30",
		"-b:v",
		"2200k",
		"-maxrate",
		"2500k",
		"-bufsize",
		"2500k",
		"-f",
		"rtp",
		"-payload_type",
		"96",
		&endpoint(&video)?,
	]);
	if input == Input::TwitchLive {
		cmd.args(["-af", "asetpts=N/SR/TB,arealtime"]);
	}
	let mut child = cmd
		.args([
			"-map",
			if input == Input::Split { "1:a:0" } else { "0:a:0" },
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
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.kill_on_drop(true)
		.spawn()
		.context("starting FFmpeg")?;
	let mut v = [0; 1500];
	let mut a = [0; 1500];
	let mut seen = [false; 2];
	let mut last = [tokio::time::Instant::now(); 2];
	loop {
		let (index, data) = tokio::select! {
			n = video.recv(&mut v) => (0, &v[..n?]),
			n = audio.recv(&mut a) => (1, &a[..n?]),
			status = child.wait() => {
				ensure!(status?.success() && seen == [true, true], "FFmpeg ended without a complete stream");
				return Ok(());
			}
			_ = tokio::time::sleep(Duration::from_secs(25)) => anyhow::bail!("media stalled"),
		};
		if data.len() < 12 || data[1] & 127 != [96, 111][index] {
			continue;
		}
		last[index] = tokio::time::Instant::now();
		ensure!(last[1 - index].elapsed() < Duration::from_secs(25), "{} stalled for 25s", ["audio", "video"][index]);
		seen[index] = true;
		let _ = packets.send(Frame { audio: index == 1, bytes: data.into() });
	}
}

#[cfg(test)]
mod tests {
	use super::*;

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
