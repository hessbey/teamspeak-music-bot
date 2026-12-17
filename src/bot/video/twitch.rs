//! Native HLS adaptation of the backup-player strategy in ryanbr/TwitchAdSolutions (VAFT).
//! Only playlists pass through the loopback listener. FFmpeg fetches the media from Twitch.
use super::encoder::Control;
use axum::{
	response::{IntoResponse, Redirect, Response},
	routing::get,
	Router,
};
use reqwest::{Client, Url};
use std::{
	collections::BTreeMap,
	sync::Arc,
	time::{Duration, Instant},
};
use tokio::{sync::Mutex, task::JoinHandle, time::timeout};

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

fn rendition(master: &str, height: u16) -> Option<String> {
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
			(h <= height).then_some((h, w[1]))
		})
		.max_by_key(|v| v.0)
		.map(|v| v.1.to_owned())
}

async fn alternative(client: &Client, channel: &str, player: &str, height: u16) -> Option<String> {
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
	rendition(&master, height)
}

#[derive(Clone)]
struct Part {
	at: i64,
	duration: i64,
	ad: bool,
	url: String,
	line: usize,
}

fn parts(list: &str) -> Option<Vec<Part>> {
	if !list.starts_with("#EXTM3U")
		|| list.contains("#EXT-X-KEY:")
		|| list.contains("#EXT-X-MAP:")
		|| list.contains("#EXT-X-BYTERANGE:")
	{
		return None;
	}
	let mut parts = Vec::new();
	let mut at = None;
	let mut info = None;
	let marked = list.contains("twitch-stitched-ad");
	for (line, s) in list.lines().enumerate() {
		if let Some(date) = s.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
			at = Some(chrono::DateTime::parse_from_rfc3339(date).ok()?.timestamp_millis());
		} else if let Some(i) = s.strip_prefix("#EXTINF:") {
			let (secs, name) = i.split_once(',')?;
			let duration = (secs.parse::<f64>().ok()? * 1000.).round() as i64;
			if !(100..=10000).contains(&duration) {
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
			parts.push(Part { at: at.take()?, duration, ad, url: s.to_owned(), line });
		}
	}
	(!parts.is_empty() && parts.windows(2).all(|p| p[0].at < p[1].at)).then_some(parts)
}

#[derive(Default)]
struct Backup {
	playlist: Option<String>,
	retry: Option<Instant>,
	// Keep previously chosen segments stable when the two sliding windows move.
	choices: BTreeMap<i64, Part>,
}

impl Backup {
	async fn load(&mut self, c: &Client, channel: &str, h: u16) -> Option<Vec<Part>> {
		if let Some(url) = self.playlist.as_ref() {
			if let Some(list) = read(c.get(url)).await.and_then(|l| clean(&l)) {
				return Some(list);
			}
			self.playlist = None;
		}
		if self.retry.is_some_and(|t| Instant::now() < t) {
			return None;
		}
		self.retry = Some(Instant::now() + Duration::from_secs(20));
		for player in ["channel_home_live", "popout"] {
			if let Some(url) = alternative(c, channel, player, h).await {
				if let Some(list) = read(c.get(&url)).await.and_then(|l| clean(&l)) {
					self.playlist = Some(url);
					return Some(list);
				}
			}
		}
		None
	}

	fn replace(&mut self, original: &str, primary: &[Part], backup: &[Part]) -> (String, bool) {
		self.choices.retain(|at, _| primary.iter().any(|p| p.ad && p.at == *at));
		let mut lines: Vec<_> = original.lines().collect();
		let mut last = None;
		for p in primary.iter().filter(|p| p.ad) {
			if !self.choices.contains_key(&p.at) {
				let next = self.choices.range(p.at..).next().map(|(_, part)| part.at);
				if let Some(b) = backup
					.iter()
					.filter(|b| {
						!b.ad
							&& last.is_none_or(|ts| b.at > ts)
							&& next.is_none_or(|ts| b.at < ts)
							&& (b.duration - p.duration).abs() <= 150
							&& (b.at - p.at).abs() <= 1100
					})
					.min_by_key(|b| (b.at - p.at).abs())
				{
					self.choices.insert(p.at, b.clone());
				}
			}
			if let Some(b) = self.choices.get(&p.at) {
				last = Some(b.at);
			}
		}
		let mut complete = true;
		for p in primary.iter().filter(|p| p.ad) {
			if let Some(b) = self.choices.get(&p.at) {
				lines[p.line] = &b.url;
			} else {
				complete = false;
			}
		}
		(lines.join("\n") + "\n", complete)
	}
}
fn clean(list: &str) -> Option<Vec<Part>> {
	if list.contains("twitch-stitched-ad") {
		return None;
	}
	parts(list).filter(|l| l.iter().all(|p| !p.ad))
}

struct Session {
	client: Client,
	channel: String,
	primary: String,
	backup: Mutex<Backup>,
	control: Control,
}

impl Session {
	async fn playlist(&self) -> Response {
		let Some(original) = read(self.client.get(&self.primary)).await else {
			self.control.twitch_status("fallback");
			return Redirect::temporary(&self.primary).into_response();
		};
		let mut output = original;
		let status = if let Some(primary) = parts(&output) {
			if primary.iter().any(|p| p.ad) {
				let mut state = self.backup.lock().await;
				let alt = timeout(Duration::from_secs(3), state.load(&self.client, &self.channel, self.control.size().1))
					.await
					.ok()
					.flatten()
					.unwrap_or_default();
				let (text, complete) = state.replace(&output, &primary, &alt);
				output = text;
				if complete {
					"backup"
				} else {
					"fallback"
				}
			} else {
				"watching"
			}
		} else {
			self.control.twitch_status("fallback");
			return Redirect::temporary(&self.primary).into_response();
		};
		self.control.twitch_status(status);
		([("content-type", "application/vnd.apple.mpegurl"), ("cache-control", "no-store")], output).into_response()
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
	let state =
		Arc::new(Session { client, channel: channel.to_owned(), primary: primary.to_owned(), backup: Mutex::default(), control });
	let app = Router::new().route(&route, get(move || async move { state.playlist().await }));
	Some((
		url,
		Relay(tokio::spawn(async move {
			let _ = axum::serve(listener, app).await;
		})),
	))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn align_only_clean_segments_and_keep_original_on_miss() {
		let original="#EXTM3U\n#EXT-X-DATERANGE:CLASS=\"twitch-stitched-ad\"\n#EXT-X-PROGRAM-DATE-TIME:2026-01-01T10:00:02Z\n#EXTINF:2.000,Amazon|1\nhttps://a.ttvnw.net/ad.ts\n#EXT-X-PROGRAM-DATE-TIME:2026-01-01T10:00:04Z\n#EXTINF:2.000,live\nhttps://a.ttvnw.net/live.ts\n";
		let other = original.replace("Amazon|1", "live").replace("ad.ts", "alt.ts").replace("twitch-stitched-ad", "source");
		assert!(clean(original).is_none());
		let base = parts(original).unwrap();
		let mut b = Backup::default();
		let alt = clean(&other).unwrap();
		assert_eq!(b.replace(original, &base, &alt[1..]), (original.to_owned(), false));
		let expected = (original.replace("ad.ts", "alt.ts"), true);
		assert_eq!(b.replace(original, &base, &alt), expected);
		assert_eq!(b.replace(original, &base, &[]), expected);
		assert!(parts(&original.replace("a.ttvnw.net", "localhost")).is_none());
		assert!(!allowed("https://a.ttvnw.net.evil.org/test"));
		assert_eq!(
			rendition("#EXT-X-STREAM-INF:RESOLUTION=1280x720,CODECS=\"avc1.42\"\nhttps://a.ttvnw.net/720.m3u8", 720).as_deref(),
			Some("https://a.ttvnw.net/720.m3u8")
		);
	}
}
