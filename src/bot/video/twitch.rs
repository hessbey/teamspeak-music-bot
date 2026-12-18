//! Native HLS adaptation of the backup-player strategy in ryanbr/TwitchAdSolutions (VAFT).
//! Only playlists pass through the loopback listener. FFmpeg fetches the media from Twitch.
use super::encoder::Control;
use axum::{
	response::{IntoResponse, Redirect},
	routing::get,
	Router,
};
use reqwest::{Client, Url};
use std::{
	collections::VecDeque,
	sync::Arc,
	time::{Duration, Instant},
};
use tokio::{
	sync::{watch, Notify},
	task::JoinHandle,
	time::timeout,
};

pub(super) struct Relay(JoinHandle<()>);
impl Drop for Relay {
	fn drop(&mut self) {
		self.0.abort();
	}
}

fn allowed(url: &str) -> bool {
	Url::parse(url).is_ok_and(|u| {
		u.scheme() == "https"
			&& u.port().is_none()
			&& u.username().is_empty()
			&& u.password().is_none()
			&& u.host_str()
				.is_some_and(|h| h.ends_with(".ttvnw.net") || h.ends_with(".twitchcdn.net") || h.ends_with(".live-video.net"))
	})
}

async fn read(request: reqwest::RequestBuilder) -> Option<String> {
	let mut response = request.send().await.ok()?;
	if !response.status().is_success() {
		return None;
	}
	let mut bytes = Vec::new();
	while let Some(chunk) = response.chunk().await.ok()? {
		if bytes.len() + chunk.len() > 512 * 1024 {
			return None;
		}
		bytes.extend_from_slice(&chunk);
	}
	String::from_utf8(bytes).ok()
}

fn rendition(master: &str, height: u16, fps: f64) -> Option<String> {
	let lines: Vec<_> = master.lines().collect();
	lines
		.windows(2)
		.filter_map(|w| {
			let info = w[0].strip_prefix("#EXT-X-STREAM-INF:")?;
			if !info.contains("avc1.") || !allowed(w[1]) {
				return None;
			}
			let (_, size) = info.split_once("RESOLUTION=")?;
			let h = size.split(',').next()?.split_once('x')?.1.parse::<u16>().ok()?;
			// Twitch may list 720p30 after 720p60. Avoid halving the motion rate on a switch.
			let rate = info.split(',').find_map(|s| s.strip_prefix("FRAME-RATE=")?.parse::<f64>().ok());
			let delta = rate.map_or(u32::MAX, |r| ((r - fps).abs() * 1000.).round() as u32);
			(h <= height).then_some(((h, std::cmp::Reverse(delta)), w[1]))
		})
		.max_by_key(|v| v.0)
		.map(|v| v.1.to_owned())
}

async fn alternative(client: &Client, channel: &str, player: &str, control: &Control) -> Option<String> {
	// Public web client, as in yt-dlp's Twitch extractor. No user cookies or account token.
	let payload = serde_json::json!({
	"query":r#"query($login:String!,$player:String!){streamPlaybackAccessToken(channelName:$login,params:{platform:"web",playerBackend:"mediaplayer",playerType:$player}){value signature}}"#,
	"variables":{"login":channel,"player":player}
	});
	let response =
		read(client.post("https://gql.twitch.tv/gql").header("Client-ID", "ue6666qo983tsx6so1t0vnawi233wa").json(&payload))
			.await?;
	let json: serde_json::Value = serde_json::from_str(&response).ok()?;
	let token = json.pointer("/data/streamPlaybackAccessToken")?;
	let master = read(client.get(format!("https://usher.ttvnw.net/api/channel/hls/{channel}.m3u8")).query(&[
		("sig", token["signature"].as_str()?),
		("token", token["value"].as_str()?),
		("allow_source", "true"),
		("playlist_include_framerate", "true"),
		("supported_codecs", "h264"),
	]))
	.await?;
	rendition(&master, control.size().1, control.fps().value())
}

struct Part {
	at: i64,
	duration: i64,
	ad: bool,
	url: String,
	discontinuity: bool,
}

struct Playlist {
	sequence: u64,
	parts: Vec<Part>,
	target: u64,
	ended: bool,
}

impl Playlist {
	fn parse(list: &str) -> Option<Self> {
		if !list.starts_with("#EXTM3U")
			|| ["KEY:", "MAP:", "BYTERANGE:", "GAP", "SKIP:"].iter().any(|tag| list.contains(&format!("#EXT-X-{tag}")))
		{
			return None;
		}
		let mut parts = Vec::new();
		let mut at = None;
		let mut info = None;
		let mut sequence = None;
		let mut target = None;
		let mut discontinuity = false;
		let marked = list.contains("twitch-stitched-ad");
		for s in list.lines() {
			if let Some(n) = s.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
				sequence = Some(n.parse::<u64>().ok()?);
			} else if let Some(n) = s.strip_prefix("#EXT-X-TARGETDURATION:") {
				target = Some(n.parse::<u64>().ok()?.clamp(1, 10));
			} else if s == "#EXT-X-DISCONTINUITY" {
				discontinuity = true;
			} else if let Some(date) = s.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
				at = Some(chrono::DateTime::parse_from_rfc3339(date).ok()?.timestamp_millis());
			} else if let Some(i) = s.strip_prefix("#EXTINF:") {
				let (secs, name) = i.split_once(',')?;
				let duration = (secs.parse::<f64>().ok()? * 1000.).round() as i64;
				if !(1..=10000).contains(&duration) {
					return None;
				}
				let ad = name.starts_with("Amazon|") || (marked && name != "live");
				if !ad && name != "live" {
					return None;
				}
				info = Some((duration, ad));
			} else if !s.starts_with('#') && !s.is_empty() {
				if !allowed(s) || parts.len() >= 64 {
					return None;
				}
				let (duration, ad) = info.take()?;
				parts.push(Part { at: at.take()?, duration, ad, url: s.to_owned(), discontinuity });
				discontinuity = false;
			}
		}
		let sequence = sequence?;
		sequence.checked_add(parts.len() as u64)?;
		if parts.is_empty() || info.is_some() {
			return None;
		}
		Some(Self { sequence, parts, target: target?, ended: list.contains("#EXT-X-ENDLIST") })
	}

	// Ad markers and old ad segments can linger in the window long after playback resumed.
	fn in_break(&self) -> bool {
		!self.ended && self.parts.last().is_some_and(|p| p.ad)
	}

	// Match the first unpublished instant, not each ad fragment. The final ad fragment
	// is often much shorter than a normal live segment.
	fn join_at(&self, last: Option<&Part>) -> Option<usize> {
		if self.ended || self.in_break() {
			return None;
		}
		let start = self.parts.iter().rposition(|p| p.ad).map_or(0, |i| i + 1);
		let Some(prev) = last else { return Some(start) };
		let end = prev.at + prev.duration;
		(start..self.parts.len())
			.filter(|&i| self.parts[i].at > prev.at && self.parts[i].at.abs_diff(end) <= 1100)
			.min_by_key(|&i| self.parts[i].at.abs_diff(end))
	}
}

// Each player has its own sequence numbers. Keep one short, immutable sliding window
// for FFmpeg so a reload never changes a segment it has already seen.
#[derive(Default)]
struct Window {
	parts: VecDeque<Part>,
	first: u64,
	discontinuities: u64,
	next_input: u64,
	advanced: Option<Instant>,
	target: u64,
	ended: bool,
}

impl Window {
	// A CDN can return HTTP 200 with the same stale playlist indefinitely.
	fn stalled(&self, list: &Playlist) -> bool {
		list.sequence + list.parts.len() as u64 <= self.next_input
			&& self.advanced.is_some_and(|at| at.elapsed() >= Duration::from_secs(8))
	}

	fn append(&mut self, list: Playlist, switch: Option<usize>) {
		let mut gap = switch.is_some() || list.sequence > self.next_input;
		let skip = switch.unwrap_or_else(|| self.next_input.saturating_sub(list.sequence) as usize);
		self.target = self.target.max(list.target);
		self.ended = list.ended;
		for (index, mut part) in list.parts.into_iter().enumerate().skip(skip) {
			if let Some(last) = self.parts.back() {
				part.discontinuity |= gap || part.ad != last.ad;
			}
			gap = false;
			self.next_input = list.sequence + index as u64 + 1;
			self.advanced = Some(Instant::now());
			self.parts.push_back(part);
			if self.parts.len() > 12 {
				self.first += 1;
				if self.parts.pop_front().is_some_and(|p| p.discontinuity) {
					self.discontinuities += 1;
				}
			}
		}
	}

	fn render(&self) -> String {
		let mut text = format!(
			"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:{}\n#EXT-X-DISCONTINUITY-SEQUENCE:{}\n",
			self.target, self.first, self.discontinuities
		);
		for p in &self.parts {
			if p.discontinuity {
				text.push_str("#EXT-X-DISCONTINUITY\n");
			}
			text.push_str(&format!("#EXTINF:{:.3},\n{}\n", p.duration as f64 / 1000., p.url));
		}
		if self.ended {
			text.push_str("#EXT-X-ENDLIST\n");
		}
		text
	}
}

#[derive(Default)]
struct Playback {
	window: Window,
	alternate: Option<String>,
	tried: bool,
	retry: Option<Instant>,
}

struct Session {
	client: Client,
	channel: String,
	primary: String,
	control: Control,
}

impl Session {
	async fn fetch(&self, url: &str) -> Option<Playlist> {
		Playlist::parse(&read(self.client.get(url)).await?)
	}

	async fn clean_feed(&self, state: &Playback) -> Option<(Option<String>, Playlist, usize)> {
		let last = state.window.parts.back();
		if state.alternate.is_some() {
			if let Some(list) = self.fetch(&self.primary).await {
				if let Some(i) = list.join_at(last) {
					return Some((None, list, i));
				}
			}
		}
		for player in ["channel_home_live", "popout"] {
			if let Some(url) = alternative(&self.client, &self.channel, player, &self.control).await {
				if let Some(list) = self.fetch(&url).await {
					if let Some(i) = list.join_at(last) {
						return Some((Some(url), list, i));
					}
				}
			}
		}
		None
	}

	async fn update(&self, state: &mut Playback) -> Option<&'static str> {
		let current = state.alternate.as_deref().unwrap_or(&self.primary);
		let mut list = self.fetch(current).await;
		let mut switch = None;
		if state.alternate.is_some() && list.as_ref().is_none_or(|l| l.ended || state.window.stalled(l)) {
			let original = self.fetch(&self.primary).await?;
			// Wait for the original to catch up instead of replaying already published media.
			let last = state.window.parts.back()?;
			switch = original.parts.iter().position(|p| p.at > last.at && p.at >= last.at + last.duration - 250);
			if switch.is_none() {
				state.window.ended = original.ended;
				return None;
			}
			state.alternate = None;
			list = Some(original);
		}
		let mut list = list?;
		if list.in_break() {
			if !state.tried && state.retry.is_none_or(|t| Instant::now() >= t) {
				let started = Instant::now();
				state.tried = true;
				state.retry = Some(started + Duration::from_secs(20));
				if let Ok(Some((url, clean, start))) = timeout(Duration::from_secs(3), self.clean_feed(state)).await {
					state.alternate = url;
					list = clean;
					switch = Some(start);
				} else if state.window.parts.is_empty() {
					// A new preroll often contains only three segments. Give Twitch one
					// segment of headroom before FFmpeg starts its clock. Never pause midroll.
					let reserve = Duration::from_secs(list.target.min(2));
					tokio::time::sleep(reserve.saturating_sub(started.elapsed())).await;
				}
			}
		} else {
			state.tried = false;
		}
		let status = if list.in_break() {
			"fallback"
		} else if state.alternate.is_some() {
			"backup"
		} else {
			"watching"
		};
		state.window.append(list, switch);
		Some(status)
	}

	// FFmpeg waits a segment duration after loading the playlist. Doing a remote
	// fetch on every reload adds the network round trip to every two seconds of media.
	// Refresh independently and publish only complete snapshots to the loopback reader.
	async fn refresh(self, tx: watch::Sender<Option<String>>) {
		let mut state = Playback::default();
		let mut tick = tokio::time::interval(Duration::from_millis(1500));
		tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
		loop {
			tick.tick().await;
			let status = self.update(&mut state).await;
			self.control.twitch_status(status.unwrap_or("fallback"));
			if state.window.parts.is_empty() || tx.send(Some(state.window.render())).is_err() || state.window.ended {
				break;
			}
		}
	}
}

pub(super) async fn open(channel: &str, primary: &str, control: Control) -> Option<(String, Relay)> {
	if !allowed(primary) {
		return None;
	}
	let client =
		Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(4)).build().ok()?;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.ok()?;
	let route = format!("/{:032x}/live.m3u8", rand::random::<u128>());
	let url = format!("http://{}{route}", listener.local_addr().ok()?);
	let state = Session { client, channel: channel.to_owned(), primary: primary.to_owned(), control };
	let fallback = primary.to_owned();
	let (tx, rx) = watch::channel(None::<String>);
	let start = Arc::new(Notify::new());
	let ready = start.clone();
	let app = Router::new().route(
		&route,
		get(move || async move {
			ready.notify_one();
			let mut rx = rx;
			let snapshot = rx.wait_for(Option::is_some).await.ok().and_then(|v| v.clone());
			match snapshot {
				Some(text) => {
					([("content-type", "application/vnd.apple.mpegurl"), ("cache-control", "no-store")], text).into_response()
				}
				None => Redirect::temporary(&fallback).into_response(),
			}
		}),
	);
	Some((
		url,
		Relay(tokio::spawn(async move {
			// The first viewer starts FFmpeg. Dropping the relay cancels both tasks.
			let _ = tokio::join!(async { axum::serve(listener, app).await }, async {
				start.notified().await;
				state.refresh(tx).await;
			});
		})),
	))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn playlist(seq: u64, data: &[(i64, &str)]) -> Playlist {
		let text =
			data.iter()
				.map(|&(time, name)| {
					let kind = if name.starts_with("ad") { "Amazon|1" } else { "live" };
					format!("#EXT-X-PROGRAM-DATE-TIME:2026-01-01T10:00:{time:02}Z\n#EXTINF:2.000,{kind}\nhttps://a.ttvnw.net/{name}.ts\n")
				})
				.collect::<String>();
		Playlist::parse(&format!("#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:{seq}\n{text}")).unwrap()
	}

	#[test]
	fn switches_once_across_independent_sequences_without_replaying_media() {
		let mut w = Window::default();
		w.append(playlist(103, &[(0, "a"), (2, "b")]), None);
		let alt = playlist(3, &[(2, "old"), (4, "c"), (6, "d")]);
		let join = alt.join_at(w.parts.back());
		assert_eq!(join, Some(1));
		w.append(alt, join);
		let output = w.render();
		assert!(!output.contains("old.ts"));
		assert_eq!(output.matches("#EXT-X-DISCONTINUITY\n").count(), 1);
		w.append(playlist(4, &[(4, "changed"), (6, "d")]), None);
		assert_eq!(w.render(), output);
		w.append(playlist(5, &[(6, "d"), (8, "e")]), None);
		assert_eq!(w.parts.len(), 5);
		assert!(w.render().ends_with("e.ts\n"));
		let original = playlist(109, &[(8, "e"), (10, "f")]);
		let join = original.join_at(w.parts.back());
		assert_eq!(join, Some(1));
		w.append(original, join);
		assert_eq!(w.render().matches("#EXT-X-DISCONTINUITY\n").count(), 2);
	}

	#[test]
	fn ad_tail_and_stale_ads_do_not_trigger_another_switch() {
		let mut list = playlist(0, &[(0, "ad1"), (2, "ad2")]);
		assert!(list.in_break());
		assert!(list.join_at(None).is_none());
		list.parts[1].duration = 235;
		let mut w = Window::default();
		w.append(list, None);
		w.append(playlist(1, &[(2, "ad2"), (3, "back")]), None);
		assert!(w.render().contains("#EXTINF:0.235,"));
		assert_eq!(w.render().matches("#EXT-X-DISCONTINUITY\n").count(), 1);
		let late = playlist(0, &[(20, "other")]);
		assert!(late.join_at(w.parts.back()).is_none());
		let stale = playlist(2, &[(3, "ad3"), (5, "live")]);
		assert!(!stale.in_break());
		assert_eq!(stale.join_at(None), Some(1));
		assert_eq!(stale.join_at(w.parts.back()), Some(1));
	}

	#[test]
	fn sliding_window_preserves_discontinuity_count_and_end() {
		let mut w = Window::default();
		for i in 0..15 {
			let mut list = playlist(i, &[(2 * i as i64, if i == 0 { "ad" } else { "s" })]);
			list.ended = i == 14;
			w.append(list, None);
		}
		let out = w.render();
		assert!(out.contains("#EXT-X-MEDIA-SEQUENCE:3\n"));
		assert!(out.contains("#EXT-X-DISCONTINUITY-SEQUENCE:1\n"));
		assert!(out.ends_with("#EXT-X-ENDLIST\n"));
	}

	#[test]
	fn unchanged_reload_is_normal_until_the_feed_stalls() {
		let mut window = Window::default();
		window.append(playlist(100, &[(0, "a"), (2, "b")]), None);
		let same = playlist(101, &[(2, "b")]);
		assert!(!window.stalled(&same));
		window.advanced = Some(Instant::now() - Duration::from_secs(9));
		assert!(window.stalled(&same));
		assert!(!window.stalled(&playlist(102, &[(4, "c")])));
	}

	#[test]
	fn only_supported_twitch_segments_and_renditions() {
		let base = "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PROGRAM-DATE-TIME:2026-01-01T10:00:02Z\n#EXTINF:2.000,live\nhttps://a.ttvnw.net/live.ts\n";
		assert!(Playlist::parse(&base.replace("a.ttvnw.net", "localhost")).is_none());
		assert!(Playlist::parse(&format!("{base}#EXT-X-KEY:METHOD=AES-128\n")).is_none());
		assert!(!allowed("https://a.ttvnw.net.evil.org/test"));
		let master = concat!(
			"#EXT-X-STREAM-INF:RESOLUTION=1280x720,FRAME-RATE=59.94,CODECS=\"avc1.42\"\nhttps://a.ttvnw.net/60.m3u8\n",
			"#EXT-X-STREAM-INF:RESOLUTION=1280x720,FRAME-RATE=30,CODECS=\"avc1.42\"\nhttps://a.ttvnw.net/30.m3u8\n",
		);
		assert_eq!(rendition(master, 720, 60.).as_deref(), Some("https://a.ttvnw.net/60.m3u8"));
		assert_eq!(rendition(master, 720, 30.).as_deref(), Some("https://a.ttvnw.net/30.m3u8"));
		assert!(rendition(master, 480, 30.).is_none());
	}
}
