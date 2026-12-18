//! One decoder feeds at most one encoder per negotiated codec. Replace only
//! that encoder at a frame boundary so changing rate never seeks the source.
use super::{cadence::Fps, VideoConfig};
use anyhow::{ensure, Context, Result};
use parking_lot::Mutex;
use std::{process::Stdio, sync::Arc, time::Duration};
use tokio::{
	io::{AsyncReadExt, AsyncWriteExt},
	process::{Child, ChildStdout, Command},
	time::timeout,
};

pub(super) const PAYLOADS: [u8; 2] = [96, 102];

#[derive(Clone, Copy)]
pub(super) struct Rate {
	pub current: u32,
	ceiling: u32,
	clean: u8,
}
impl Rate {
	pub fn new(ceiling: u32) -> Self {
		Self { current: ceiling, ceiling, clean: 0 }
	}
	// RTCP fraction lost is measured in units of 1/256. Never increase on silence.
	pub fn observe(&mut self, loss: Option<u16>) {
		match loss {
			Some(13..) => {
				self.current = (self.current * 3 / 4).max(500);
				self.clean = 0;
			}
			Some(0..=2) => {
				self.clean += 1;
				if self.clean == 3 {
					self.current = (self.current + self.ceiling / 10).min(self.ceiling);
					self.clean = 0;
				}
			}
			_ => self.clean = 0,
		}
	}
}

#[derive(Default)]
struct State {
	playback: Option<crate::web::VideoPlayback>,
	filters: crate::web::FilterStatus,
	cuts: Vec<super::sponsor::Cut>,
	size: Option<(u16, u16)>,
	source_fps: Option<Fps>,
	target: [u32; 2],
	running: [Option<(&'static str, u32)>; 2],
}

#[derive(Clone)]
pub(super) struct Control {
	pub cfg: VideoConfig,
	state: Arc<Mutex<State>>,
	changed: Arc<tokio::sync::Notify>,
}
impl Control {
	pub fn enable_playback(&self, duration_ms: u64) {
		self.state.lock().playback = Some(crate::web::VideoPlayback { duration_ms, ..Default::default() });
	}
	pub fn playback(&self) -> Option<crate::web::VideoPlayback> {
		self.state.lock().playback
	}
	pub fn position(&self, revision: u64, ms: u64) {
		if let Some(p) = self.state.lock().playback.as_mut().filter(|p| p.revision == revision && !p.paused) {
			p.position_ms = ms.min(p.duration_ms);
			p.seeking = false;
		}
	}
	pub async fn changed(&self, revision: u64, paused: bool) {
		// One worker. notify_one retains a permit if the request races this check.
		while self.playback().is_some_and(|p| p.revision == revision && p.paused == paused) {
			self.changed.notified().await;
		}
	}
	pub fn change(&self, action: crate::web::VideoAction) -> bool {
		use crate::web::VideoAction::*;
		let mut state = self.state.lock();
		let Some(mut p) = state.playback else { return false };
		match action {
			Pause | Resume => {
				let pause = action == Pause;
				if p.paused == pause {
					return true;
				}
				p.paused = pause;
			}
			Seek(_) | Jump(_) => {
				let target = match action {
					Seek(ms) => ms,
					Jump(delta) => super::sponsor::jump(p.position_ms, delta, &state.cuts),
					_ => unreachable!(),
				};
				// Leave enough material for the first frame. A final skipped
				// outro is not a valid place to restart the readers.
				let end = state.cuts.last().filter(|c| c.end >= p.duration_ms).map_or(p.duration_ms, |c| c.start);
				let mut at = target.min(end.saturating_sub(500));
				if let Some(c) = state.cuts.iter().find(|c| c.start <= at && at < c.end) {
					at = c.end;
				}
				if p.position_ms == at {
					return true;
				}
				p.position_ms = at;
				p.revision += 1;
			}
			Stop => return false,
		}
		p.seeking = !p.paused;
		state.playback = Some(p);
		self.changed.notify_one();
		true
	}
	pub fn clear_encoders(&self) {
		self.state.lock().running = [None; 2];
	}
	pub fn filters(&self) -> crate::web::FilterStatus {
		self.state.lock().filters
	}
	pub fn twitch_status(&self, status: &'static str) {
		self.state.lock().filters.twitch = Some(status);
	}
	pub fn set_cuts(&self, cuts: Vec<super::sponsor::Cut>, status: &'static str) {
		let mut state = self.state.lock();
		state.filters.sponsor = Some(status);
		state.cuts = cuts;
	}
	pub fn cuts(&self) -> Vec<super::sponsor::Cut> {
		self.state.lock().cuts.clone()
	}
	pub fn skipped(&self, ms: u64) {
		let mut state = self.state.lock();
		state.filters.skipped_ms += ms;
		state.filters.skipped_segments += 1;
	}
	pub fn new(cfg: VideoConfig, target: [u32; 2]) -> Self {
		Self { cfg, changed: Default::default(), state: Arc::new(Mutex::new(State { target, ..Default::default() })) }
	}
	pub fn status(&self) -> Vec<(&'static str, u32)> {
		self.state.lock().running.iter().flatten().copied().collect()
	}
	pub fn set(&self, target: [u32; 2]) {
		self.state.lock().target = target;
	}
	pub fn targets(&self) -> [u32; 2] {
		self.state.lock().target
	}
	pub fn copied(&self) {
		self.state.lock().running[1] = Some(("H.264 copy", 0));
	}
	// Keep smaller sources at native resolution and avoid spending CPU on an upscale.
	pub fn configure(&self, meta: &str, fps: Option<Fps>) {
		self.state.lock().source_fps = fps;
		let mut fields = meta.split_whitespace();
		let mut dimension = || fields.next()?.parse::<u16>().ok().map(|v| v & !1);
		if let (Some(w), Some(h)) = (dimension(), dimension()) {
			let (max_w, max_h) = self.size();
			if w >= 16 && h >= 16 && w <= max_w && h <= max_h {
				self.state.lock().size = Some((w, h));
			}
		}
	}
	pub fn source_fps(&self) -> Option<Fps> {
		self.state.lock().source_fps
	}
	pub fn fps(&self) -> Fps {
		self.source_fps().unwrap_or_default().capped(self.cfg.fps)
	}
	pub fn target(&self) -> u32 {
		self.fps().bitrate(self.size().1, &self.cfg)
	}
	pub fn level(&self) -> u32 {
		self.fps().level(self.size())
	}
	pub fn size(&self) -> (u16, u16) {
		self.state.lock().size.unwrap_or((
			match self.cfg.height {
				1080 => 1920,
				720 => 1280,
				_ => 854,
			},
			self.cfg.height,
		))
	}
}

struct Encoder {
	child: Child,
	kbps: u32,
}
impl Encoder {
	fn open(tool: &str, c: &Control, i: usize, kbps: u32, hw: bool, url: &str) -> Result<Self> {
		let mut cmd = Command::new(tool);
		let (w, h) = c.size();
		cmd.args(["-nostdin", "-loglevel", "error"]);
		if hw {
			cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
		}
		let fps = c.fps();
		cmd.args([
			"-f",
			"rawvideo",
			"-pixel_format",
			"yuv420p",
			"-video_size",
			&format!("{w}x{h}"),
			"-framerate",
			&fps.to_string(),
			"-i",
			"pipe:0",
			"-an",
		]);
		let name = match (i, hw) {
			(0, false) => {
				cmd.args(["-c:v", "libvpx", "-deadline", "realtime", "-cpu-used", "6", "-threads", "4", "-lag-in-frames", "0"]);
				"VP8"
			}
			(0, true) => {
				cmd.args(["-vf", "format=nv12,hwupload", "-c:v", "vp8_vaapi"]);
				"VP8 VAAPI"
			}
			(_, false) => {
				cmd.args([
					"-c:v",
					"libx264",
					"-profile:v",
					"baseline",
					"-preset",
					"veryfast",
					"-tune",
					"zerolatency",
					"-threads",
					"4",
					"-x264-params",
					"repeat-headers=1:scenecut=0",
				]);
				"H.264"
			}
			(_, true) => {
				cmd.args([
					"-vf",
					"format=nv12,hwupload",
					"-c:v",
					"h264_vaapi",
					"-profile:v",
					"constrained_baseline",
					"-bf",
					"0",
					"-bsf:v",
					"dump_extra=freq=keyframe",
				]);
				"H.264 VAAPI"
			}
		};
		let rate = format!("{kbps}k");
		let child = cmd
			.args([
				"-g",
				&fps.key_interval().to_string(),
				"-b:v",
				&rate,
				"-maxrate",
				&rate,
				"-bufsize",
				&rate,
				"-f",
				"rtp",
				"-payload_type",
				&PAYLOADS[i].to_string(),
				url,
			])
			.stdin(Stdio::piped())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.kill_on_drop(true)
			.spawn()
			.context("video encoder")?;
		c.state.lock().running[i] = Some((name, kbps));
		Ok(Self { child, kbps })
	}

	async fn finish(mut self) -> Result<()> {
		drop(self.child.stdin.take());
		ensure!(timeout(Duration::from_secs(3), self.child.wait()).await??.success(), "encoder stopped unexpectedly");
		Ok(())
	}
}

pub(super) async fn encode(mut input: ChildStdout, c: &Control, tool: &str, url: &str) -> Result<()> {
	let (w, h) = c.size();
	let mut buffer = vec![0; usize::from(w) * usize::from(h) * 3 / 2];
	let mut encoders = Encoders::new(c, tool, url);
	loop {
		match input.read_exact(&mut buffer).await {
			Ok(_) => {}
			Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
			Err(e) => return Err(e.into()),
		}
		encoders.write(&buffer, c.targets()).await?;
	}
	encoders.finish().await
}

pub(super) struct Encoders<'a> {
	c: &'a Control,
	tool: &'a str,
	url: &'a str,
	slots: [Option<Encoder>; 2],
	hw: [bool; 2],
}

impl<'a> Encoders<'a> {
	pub(super) fn new(c: &'a Control, tool: &'a str, url: &'a str) -> Self {
		let hw = [c.cfg.hardware && std::path::Path::new("/dev/dri/renderD128").exists(); 2];
		Self { c, tool, url, slots: [None, None], hw }
	}
	pub(super) async fn write(&mut self, buffer: &[u8], targets: [u32; 2]) -> Result<()> {
		let c = self.c;
		for (i, kbps) in targets.into_iter().enumerate() {
			let slot = &mut self.slots[i];
			if slot.as_ref().is_some_and(|e| e.kbps != kbps) {
				slot.take().unwrap().finish().await?;
				c.state.lock().running[i] = None;
			}
			if kbps == 0 {
				continue;
			}
			loop {
				if slot.is_none() {
					*slot = Some(Encoder::open(self.tool, c, i, kbps, self.hw[i], self.url)?);
				}
				let child = &mut slot.as_mut().unwrap().child;
				let written = timeout(Duration::from_secs(3), child.stdin.as_mut().unwrap().write_all(buffer)).await;
				if matches!(written, Ok(Ok(()))) {
					break;
				}
				ensure!(self.hw[i], "software video encoder stalled or stopped");
				tracing::warn!("VAAPI unavailable for video payload {}, retrying in software", PAYLOADS[i]);
				self.hw[i] = false;
				let _ = child.kill().await;
				*slot = None;
			}
		}
		Ok(())
	}
	pub(super) async fn finish(self) -> Result<()> {
		for encoder in self.slots.into_iter().flatten() {
			encoder.finish().await?;
		}
		Ok(())
	}
}

// Every new FFmpeg process chooses random RTP sequence and timestamp bases.
// Map these back onto the same timeline before WebRTC applies its own SSRC.
#[derive(Default)]
pub(super) struct Timeline {
	source: Option<[u8; 4]>,
	seq: u16,
	timestamp: u32,
	offset: u32,
}
impl Timeline {
	pub fn map(&mut self, packet: &mut [u8], fps: Fps) {
		self.remap(packet, fps.ticks());
	}
	pub fn remap(&mut self, packet: &mut [u8], step: u32) {
		let source = packet[8..12].try_into().unwrap();
		let ts = u32::from_be_bytes(packet[4..8].try_into().unwrap());
		if self.source.is_some_and(|s| s != source) {
			self.offset = self.timestamp.wrapping_add(step).wrapping_sub(ts);
		}
		self.source = Some(source);
		self.timestamp = ts.wrapping_add(self.offset);
		self.seq = self.seq.wrapping_add(1);
		packet[2..4].copy_from_slice(&self.seq.to_be_bytes());
		packet[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn rtcp_reduces_then_recovers_without_exceeding_target() {
		let mut rate = Rate::new(5000);
		rate.observe(Some(20));
		assert_eq!(rate.current, 3750);
		for _ in 0..6 {
			rate.observe(None);
		}
		assert_eq!(rate.current, 3750);
		for _ in 0..12 {
			rate.observe(Some(0));
		}
		assert_eq!(rate.current, 5000);
		for _ in 0..20 {
			rate.observe(Some(200));
		}
		assert_eq!(rate.current, 500);
	}
	#[test]
	fn new_encoder_keeps_rtp_continuous() {
		let mut t = Timeline::default();
		let mut p = [0; 12];
		p[4..8].copy_from_slice(&200_u32.to_be_bytes());
		t.map(&mut p, Fps::default());
		p[11] = 1;
		p[4] = 128;
		t.map(&mut p, Fps::default());
		assert_eq!(t.timestamp, 3200);
		assert_eq!(t.seq, 2);
		t.map(&mut [0, 0, 0, 0, 128, 0, 0, 200, 0, 0, 0, 1], Fps::default());
		assert_eq!(t.timestamp, 3200);
	}
}
