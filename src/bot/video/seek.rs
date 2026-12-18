//! YouTube VOD playback with SponsorBlock. Seek both tracks to the next kept
//! span before the current one ends. The output encoders live across all seeks.
use super::{
	encoder::{self, Control, PAYLOADS},
	media::{input_options, Publisher},
	peer::Frame,
};
use crate::config::ToolsConfig;
use anyhow::{ensure, Context, Result};
use audiopus::{coder::Encoder, Application, Bitrate, Channels, SampleRate};
use std::{collections::VecDeque, process::Stdio, time::Duration};
use tokio::{
	io::AsyncReadExt,
	net::UdpSocket,
	process::{Child, Command},
	sync::mpsc,
	time::Instant,
};

pub(super) struct Source {
	pub tools: ToolsConfig,
	pub urls: Vec<String>,
}

struct Readers {
	video: Child,
	audio: Child,
}

impl Source {
	fn open(&self, start: u64, control: &Control) -> Result<Readers> {
		let input = |url: &str| {
			let mut cmd = Command::new(&self.tools.ffmpeg);
			cmd.args(["-nostdin", "-loglevel", "error"]);
			input_options(&mut cmd, &self.tools);
			if start > 0 {
				cmd.args(["-ss", &format!("{start}ms")]);
			}
			cmd.args(["-i", url]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
			cmd
		};
		let video = input(&self.urls[0])
			.args([
				"-map",
				"0:v:0",
				"-an",
				"-vf",
				&super::media::scale_filter(control),
				"-pix_fmt",
				"yuv420p",
				"-threads",
				"2",
				"-f",
				"rawvideo",
				"pipe:1",
			])
			.spawn()
			.context("starting YouTube video reader")?;
		let audio = input(self.urls.last().unwrap())
			.args(["-map", "0:a:0", "-vn", "-ar", "48000", "-ac", "2", "-f", "s16le", "pipe:1"])
			.spawn()
			.context("starting YouTube audio reader")?;
		Ok(Readers { video, audio })
	}
}

struct Tick {
	pcm: Vec<u8>,
	codecs: [bool; 2],
}

// Bound the lookahead to one pair of decoder pipes. When the pipes fill, FFmpeg
// blocks on stdout instead of reading the remainder of a long video into memory.
async fn feed(source: &Source, mut start: u64, control: &Control, url: &str, audio: mpsc::Sender<Tick>) -> Result<()> {
	let mut video = encoder::Encoders::new(control, &source.tools.ffmpeg, url);
	let cuts = control.cuts();
	let fps = control.fps().value();
	let (w, h) = control.size();
	let mut frame = vec![0; usize::from(w) * usize::from(h) * 3 / 2];
	let mut next = None;
	let offset = start;
	let mut frames = 0u64;
	let mut samples = 0u64;
	for cut in cuts.iter().filter(|c| c.end > offset).map(Some).chain(std::iter::once(None)) {
		if let Some(c) = cut.filter(|c| c.start <= start) {
			start = c.end;
			continue;
		}
		let mut current = match next.take() {
			Some(pair) => pair,
			None => source.open(start, control)?,
		};
		let span = cut.map(|c| c.start - start);
		let end_samples = span.map(|ms| samples + ms * 48);
		let end_frame = end_samples.map(|n| (n as f64 * fps / 48000.).round() as u64);
		loop {
			if let Some(c) = cut {
				if next.is_none() && end_samples.unwrap().saturating_sub(samples) <= 48000 * 6 {
					next = Some(source.open(c.end, control)?);
				}
			}
			let last = end_frame.is_some_and(|n| frames + 1 >= n);
			let target = if last { end_samples.unwrap() } else { ((frames + 1) as f64 * 48000. / fps).round() as u64 };
			let mut pcm = vec![0; target.saturating_sub(samples) as usize * 4];
			let (v, a) = tokio::join!(
				current.video.stdout.as_mut().unwrap().read_exact(&mut frame),
				current.audio.stdout.as_mut().unwrap().read_exact(&mut pcm)
			);
			if v.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::UnexpectedEof) {
				ensure!(cut.is_none() && current.video.wait().await?.success(), "YouTube video ended before the next cut");
				break;
			}
			v?;
			if let Err(e) = a {
				ensure!(
					cut.is_none() && e.kind() == std::io::ErrorKind::UnexpectedEof && current.audio.wait().await?.success(),
					"YouTube audio reader stopped"
				);
				pcm.fill(0);
			}
			let permit = audio.reserve().await.context("audio sink closed")?;
			let targets = control.targets();
			permit.send(Tick { pcm, codecs: targets.map(|rate| rate > 0) });
			video.write(&frame, targets).await?;
			samples = target;
			frames += 1;
			if last {
				break;
			}
		}
		if let Some(c) = cut {
			start = c.end;
		}
	}
	video.finish().await
}

// A frame's audio becomes eligible only when its encoded video reaches the
// publisher. This includes the initial FFmpeg startup and encoder rate changes.
struct Audio {
	encoder: Encoder,
	buffer: Vec<i16>,
	sequence: u16,
	timestamp: u32,
	ssrc: u32,
}

impl Audio {
	fn new() -> Result<Self> {
		let mut encoder = Encoder::new(SampleRate::Hz48000, Channels::Stereo, Application::Audio)?;
		encoder.set_bitrate(Bitrate::BitsPerSecond(112000))?;
		Ok(Self { encoder, buffer: Vec::new(), sequence: 0, timestamp: rand::random(), ssrc: rand::random() })
	}

	fn send(&mut self, pcm: &[u8], output: &mut Publisher, control: &Control) -> Result<()> {
		self.buffer.extend(pcm.as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes));
		let mut data = [0u8; 1150];
		data[..2].copy_from_slice(&[0x80, 111]);
		data[8..12].copy_from_slice(&self.ssrc.to_be_bytes());
		for block in self.buffer.as_chunks::<1920>().0 {
			let n = self.encoder.encode(block, &mut data[12..])?;
			data[2..4].copy_from_slice(&self.sequence.to_be_bytes());
			data[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
			output.send(2, Frame { audio: true, bytes: data[..12 + n].into() }, control);
			self.sequence = self.sequence.wrapping_add(1);
			self.timestamp = self.timestamp.wrapping_add(960);
		}
		self.buffer.drain(..self.buffer.len() / 1920 * 1920);
		Ok(())
	}
}

pub(super) enum Outcome {
	End,
	Restart,
}

// Keep a few seconds of *encoded* media ahead of the viewer. The bounded
// PCM queue also throttles the raw-video producer, so a long VOD cannot grow
// the buffer. Each RTP marker completes one picture for the corresponding codec.
pub(super) async fn play(
	source: &Source,
	control: &Control,
	output: &mut Publisher,
	socket: UdpSocket,
	url: &str,
	revision: u64,
) -> Result<Outcome> {
	let fps = control.fps();
	let reserve = (fps.value() * 3.).ceil() as usize;
	// After a manual jump, start as soon as a short lead is available.
	// The producer continues filling the same bounded three-second queue.
	let lead = if revision == 0 && output.start() == 0 { reserve } else { (fps.value() * 0.35).ceil() as usize };
	let (tx, mut rx) = mpsc::channel(reserve + 6);
	let pipeline = feed(source, output.start(), control, url, tx);
	tokio::pin!(pipeline);

	let mut audio = Audio::new()?;
	let mut data = [0u8; 1500];
	let mut partial = [Vec::new(), Vec::new()];
	let mut pictures = [VecDeque::new(), VecDeque::new()];
	let mut done = false;
	let mut started = false;
	let mut front: Option<Tick> = None;
	let mut due = Instant::now();
	let mut last = due;
	let mut paused = false;
	let period = Duration::from_secs_f64(1.0 / fps.value());
	loop {
		if done && front.is_none() && rx.is_empty() {
			ensure!(started, "YouTube ended before playback");
			output.finish(control);
			return Ok(Outcome::End);
		}
		let ready = front.as_ref().is_some_and(|f| f.codecs.iter().zip(&pictures).all(|(needed, q)| !needed || !q.is_empty()));
		if !started && ready && (rx.len() >= lead || done) {
			started = true;
			due = Instant::now();
		}
		tokio::select! {
			biased;
			_ = control.changed(revision, paused) => {
				let Some(p)=control.playback().filter(|p|p.revision==revision) else {return Ok(Outcome::Restart)};
				paused=p.paused;
				last=Instant::now();
				due=last;
			},
			// Keep short pauses instant. Release network readers and encoders
			// on longer pauses, then reopen at the saved position on resume.
			_ = tokio::time::sleep_until(last+Duration::from_secs(15)), if paused => return Ok(Outcome::Restart),
			Some(tick) = rx.recv(), if front.is_none() => front=Some(tick),
			n = socket.recv(&mut data) => {
				let n = n?;
				if n < 12 { continue; }
				let Some(i) = PAYLOADS.iter().position(|pt| *pt==data[1]&127) else {continue};

				partial[i].push(Frame { audio:false, bytes:data[..n].into() });
				if data[1]&128!=0 {
					pictures[i].push_back(std::mem::take(&mut partial[i]));
				}
			},
			_ = tokio::time::sleep_until(due), if !paused && started && ready => {
				// Both encoders receive the same source frame, so advance audio once.
				let tick = front.take().unwrap();
				for (i,(needed,queue)) in tick.codecs.into_iter().zip(&mut pictures).enumerate() {
					if needed {
						for frame in queue.pop_front().unwrap() {
							output.send(i,frame,control);
						}
					}
				}
				audio.send(&tick.pcm,output,control)?;
				last = Instant::now();
				due = (due + period).max(last);
			},
			result=&mut pipeline, if !done => {
				result?;
				done = true;
			},
			_ = tokio::time::sleep_until(last+Duration::from_secs(25)), if !paused => anyhow::bail!("YouTube playback stalled"),
		}
	}
}
