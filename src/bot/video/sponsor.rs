//! SponsorBlock lookups are optional, anonymous and bounded. Only VODs have a stable clock.
use super::{encoder::Control, VideoConfig};
use crate::config::SkipCategory;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
	sync::LazyLock,
	time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cut {
	pub start: u64,
	pub end: u64,
}

#[derive(Deserialize, Clone)]
struct Segment {
	category: String,
	#[serde(rename = "actionType")]
	action: String,
	segment: [f64; 2],
	#[serde(default, rename = "videoDuration")]
	duration: f64,
}
#[derive(Deserialize)]
struct Video {
	#[serde(rename = "videoID")]
	id: String,
	segments: Vec<serde_json::Value>,
}

struct Cached {
	hash: [u8; 32],
	at: Instant,
	segments: Vec<Segment>,
}

static CACHE: LazyLock<parking_lot::Mutex<std::collections::VecDeque<Cached>>> = LazyLock::new(Default::default);

async fn lookup(id: &str) -> Option<Vec<Segment>> {
	let hash: [u8; 32] = Sha256::digest(id.as_bytes()).into();
	if let Some(found) = CACHE.lock().iter().find(|c| c.hash == hash && c.at.elapsed() < Duration::from_secs(600)) {
		return Some(found.segments.clone());
	}
	let url = format!("https://sponsor.ajay.app/api/skipSegments/{:02x}{:02x}", hash[0], hash[1]);
	let mut response = reqwest::Client::builder()
		.timeout(Duration::from_secs(3))
		.redirect(reqwest::redirect::Policy::none())
		.build()
		.ok()?
		.get(url)
		.query(&[("categories", r#"["sponsor","selfpromo","interaction","intro","outro"]"#)])
		.send()
		.await
		.ok()?;
	let segments = match response.status().as_u16() {
		404 => Vec::new(),
		200 => {
			let mut data = Vec::new();
			while let Some(chunk) = response.chunk().await.ok()? {
				if data.len() + chunk.len() > 1024 * 1024 {
					return None;
				}
				data.extend_from_slice(&chunk);
			}
			let videos: Vec<Video> = serde_json::from_slice(&data).ok()?;
			videos
				.into_iter()
				.find(|v| v.id == id)
				.into_iter()
				.flat_map(|v| v.segments)
				.filter_map(|v| serde_json::from_value(v).ok())
				.take(128)
				.collect()
		}
		_ => return None,
	};
	let mut cache = CACHE.lock();
	if cache.len() >= 128 {
		cache.pop_front();
	}
	cache.push_back(Cached { hash, at: Instant::now(), segments: segments.clone() });
	Some(segments)
}

fn plan(segments: Vec<Segment>, cfg: &VideoConfig, duration: f64) -> Vec<Cut> {
	if !duration.is_finite() || !(1.0..=86400.0).contains(&duration) {
		return Vec::new();
	}
	let mut ranges = Vec::new();
	for s in segments {
		let Ok(category) = serde_json::from_value::<SkipCategory>(s.category.into()) else { continue };
		let [a, b] = s.segment;
		if s.action != "skip"
			|| !cfg.skip_categories.contains(&category)
			|| !a.is_finite()
			|| !b.is_finite()
			|| a < 0.0
			|| b - a < 0.1
			|| b > duration + 2.0
			|| (s.duration > 0.0 && (duration - s.duration).abs() > 2.0)
		{
			continue;
		}
		// Quantize both tracks to the same 10 ms boundaries.
		let ms = |n: f64| (n * 100.).round() as u64 * 10;
		if ms(a) < ms(b.min(duration)) {
			ranges.push(Cut { start: ms(a), end: ms(b.min(duration)) });
		}
	}
	ranges.sort_by_key(|r| r.start);
	let mut merged: Vec<Cut> = Vec::new();
	for r in ranges {
		if let Some(last) = merged.last_mut().filter(|c| c.end >= r.start) {
			last.end = last.end.max(r.end);
		} else {
			merged.push(r);
		}
	}
	if merged.len() > 32 || merged.iter().map(|r| r.end - r.start).sum::<u64>() + 500 >= (duration * 1000.) as u64 {
		return Vec::new();
	}
	merged
}

pub(super) async fn prepare(id: &str, duration: f64, control: &Control) {
	let Some(segments) = lookup(id).await else {
		control.set_cuts(vec![], "unavailable");
		return;
	};
	let cuts = plan(segments, &control.cfg, duration);
	let status = if cuts.is_empty() { "empty" } else { "ready" };
	control.set_cuts(cuts, status);
}

// Removing the input rate limit lets FFmpeg traverse a cut faster than real time.
// Both outputs are paced *after* removing the same intervals, on a continuous clock.
pub(super) fn filters(cuts: &[Cut]) -> (String, String) {
	if cuts.is_empty() {
		return Default::default();
	}
	let mut select = String::new();
	let mut shift = String::new();
	for c in cuts {
		let (a, b) = (c.start as f64 / 1000., c.end as f64 / 1000.);
		select.push_str(&format!("*not(gte(t,{a})*lt(t,{b}))"));
		shift.push_str(&format!("-({b}-{a})*gte(T,{b})/TB"));
	}
	// FFmpeg 8.0.1 can pass every frame through aselect. Trim in samples, then
	// concatenate the retained spans and pace only the resulting audio.
	let mut spans = Vec::new();
	let mut from = 0;
	for c in cuts {
		if c.start > from {
			spans.push(format!("start_sample={}:end_sample={}", from * 48, c.start * 48));
		}
		from = c.end;
	}
	spans.push(format!("start_sample={}", from * 48));
	let n = spans.len();
	let mut audio = format!("aresample=48000,asplit={n}");
	for i in 0..n {
		audio.push_str(&format!("[a{i}]"));
	}
	for (i, range) in spans.iter().enumerate() {
		audio.push_str(&format!(";[a{i}]atrim={range},asetpts=N/SR/TB[b{i}]"));
	}
	audio.push(';');
	for i in 0..n {
		audio.push_str(&format!("[b{i}]"));
	}
	audio.push_str(&format!("concat=n={n}:v=0:a=1,asetpts=N/SR/TB,arealtime"));
	(format!("setpts=PTS-STARTPTS,select='1{select}',setpts='PTS{shift}',realtime,"), audio)
}

#[derive(Default)]
pub(super) struct Progress {
	start: Option<u32>,
	next: usize,
	removed: u64,
	elapsed: u64,
}
impl Progress {
	// Opus RTP uses a 48 kHz clock even when the original audio has another sample rate.
	pub fn observe(&mut self, ts: u32, cuts: &[Cut], control: &Control) {
		let elapsed = u64::from(ts.wrapping_sub(*self.start.get_or_insert(ts))) / 48;
		self.elapsed = elapsed;
		while let Some(c) = cuts.get(self.next).filter(|c| c.start <= elapsed + self.removed) {
			control.skipped(c.end - c.start);
			self.removed += c.end - c.start;
			self.next += 1;
		}
	}
	pub fn finish(&self, cuts: &[Cut], control: &Control) {
		if let Some(c) = cuts.get(self.next).filter(|c| c.start <= self.elapsed + self.removed + 50) {
			control.skipped(c.end - c.start);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn legacy_settings_and_invalid_categories() {
		let mut cfg: VideoConfig = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
		assert!(cfg.valid() && !cfg.sponsorblock && !cfg.twitch_ad_filter);
		assert_eq!(cfg.skip_categories, [SkipCategory::Sponsor]);
		cfg.sponsorblock = true;
		cfg.skip_categories.clear();
		assert!(!cfg.valid());
		cfg.skip_categories = vec![SkipCategory::Intro, SkipCategory::Intro];
		assert!(!cfg.valid());
		assert!(serde_json::from_str::<VideoConfig>(r#"{"skip_categories":["unknown"]}"#).is_err());
	}
	#[test]
	fn categories_overlap_and_playback_progress() {
		let seg =
			|category: &str, a, b| Segment { category: category.into(), action: "skip".into(), segment: [a, b], duration: 12. };
		let cfg = VideoConfig::default();
		let cuts = plan(
			vec![
				seg("sponsor", 3., 5.),
				seg("sponsor", 2., 4.),
				seg("intro", 0., 2.),
				seg("sponsor", 9., 10.),
				seg("sponsor", -1., 3.),
				seg("sponsor", 5., 15.),
				seg("sponsor", 7., 6.),
			],
			&cfg,
			12.,
		);
		assert_eq!(cuts, [Cut { start: 2000, end: 5000 }, Cut { start: 9000, end: 10000 }]);
		assert!(plan(vec![seg("sponsor", 0., 12.)], &cfg, 12.).is_empty());
		let c = Control::new(cfg, [0, 0]);
		let mut p = Progress::default();
		for i in [0_u32, 1, 2, 3, 5] {
			p.observe(u32::MAX.wrapping_add(48000 * i), &cuts, &c);
		}
		assert_eq!(c.filters().skipped_ms, 3000);
		p.observe(u32::MAX.wrapping_add(48000 * 6), &cuts, &c);
		assert_eq!(c.filters().skipped_segments, 2);
	}
}
