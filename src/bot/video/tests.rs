//! Real transport test. No TeamSpeak credentials or external media needed.
use super::*;
use webrtc::{
	api::{media_engine::MediaEngine, APIBuilder},
	peer_connection::{sdp::session_description::RTCSessionDescription, RTCPeerConnection},
	rtp_transceiver::rtp_codec::RTPCodecType,
};

#[test]
fn check_codec_and_network_modes() {
	let fmt = "packetization-mode=1;profile-level-id=42e028";
	assert!(peer::compatible_h264(fmt, 40));
	assert!(!peer::compatible_h264(&fmt.replace("28", "1f"), 40));
	assert!(!peer::compatible_h264(&fmt.replace("mode=1", "mode=0"), 31));
	assert!(!peer::compatible_h264(fmt, 42));
	assert!(peer::compatible_h264(&fmt.replace("28", "2a"), 42));
	assert!(!public_v4([192, 168, 0, 1].into()));
	assert!(!public_v4([100, 64, 0, 1].into()));
	assert!(public_v4([1, 1, 1, 1].into()));
}

type Arrival = (u16, u32, Instant);
async fn viewer(
	packets: &broadcast::Sender<peer::Frame>,
	id: u16,
	tracks: mpsc::Sender<(u16, RTPCodecType)>,
	arrivals: Option<mpsc::Sender<Arrival>>,
) -> Result<(peer::Peer, RTCPeerConnection)> {
	let codec = if id == 1 && arrivals.is_none() { crate::config::VideoCodec::Vp8 } else { crate::config::VideoCodec::Auto };
	let mut p = peer::Peer::start(None, packets.subscribe(), codec, if arrivals.is_some() { 42 } else { 40 });
	let sdp = (&mut p.offer).await?;
	assert!(sdp.contains("m=audio") && sdp.contains("m=video"));
	assert_eq!(sdp.contains("H264/90000"), id == 2 || arrivals.is_some());
	assert!(sdp.contains("VP8/90000") && sdp.contains("opus/48000/2"));
	assert!(wire::respond("stream-id", ClientId(id), Some(&sdp)).content().len() < 9150);
	let mut media = MediaEngine::default();
	media.register_default_codecs()?;
	let api = APIBuilder::new().with_media_engine(media).build();
	let pc = api.new_peer_connection(Default::default()).await?;
	pc.on_track(Box::new(move |track, _, _| {
		let tx = tracks.clone();
		let times = arrivals.clone();
		tokio::spawn(async move {
			let mut first = true;
			while let Ok((packet, _)) = track.read_rtp().await {
				if first {
					assert!(!packet.payload.is_empty());
					let _ = tx.send((id, track.kind())).await;
					first = false;
				}
				if let Some(ref times) = times {
					if track.kind() == RTPCodecType::Video && packet.header.marker {
						let _ = times.send((id, packet.header.timestamp, Instant::now())).await;
					}
				} else {
					break;
				}
			}
		});
		Box::pin(async {})
	}));
	pc.set_remote_description(RTCSessionDescription::offer(sdp)?).await?;
	let mut gathered = pc.gathering_complete_promise().await;
	pc.set_local_description(pc.create_answer(None).await?).await?;
	gathered.recv().await;
	let answer = pc.local_description().await.unwrap();
	p.input.send(peer::Signal::Answer(answer.sdp)).await.map_err(|_| anyhow!("peer closed"))?;
	while !p.connected() {
		time::sleep(Duration::from_millis(50)).await;
	}
	Ok((p, pc))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
#[ignore = "requires FFmpeg and a non-loopback network interface"]
async fn five_viewers_share_1080p60_timestamps() -> Result<()> {
	time::timeout(Duration::from_secs(40), async {
		let (packets, _) = broadcast::channel(512);
		let (tx, mut tracks) = mpsc::channel(10);
		let (times, mut rx) = mpsc::channel(2048);
		let mut viewers = Vec::new();
		for id in 0..5 {
			let v = viewer(&packets, id, tx.clone(), Some(times.clone())).await?;
			assert_eq!(v.0.codec(), 1);
			viewers.push(v);
		}
		let control = encoder::Control::new(VideoConfig::default(), [0, 8000]);
		control.configure("1920 1080", cadence::Fps::parse("60"));
		let mut ffmpeg = tokio::process::Command::new("ffmpeg");
		ffmpeg.args([
			"-re",
			"-f",
			"lavfi",
			"-i",
			"testsrc2=size=1920x1080:rate=60:duration=4",
			"-f",
			"lavfi",
			"-i",
			"sine=duration=4",
		]);
		media::stream(ffmpeg, media::Input::Split, packets, control.clone(), "ffmpeg").await?;
		assert_eq!(control.status().len(), 1);
		for _ in 0..10 {
			tracks.recv().await.unwrap();
		}
		time::sleep(Duration::from_millis(200)).await;
		let mut frames: HashMap<u32, [Option<Instant>; 5]> = HashMap::new();
		let mut first = None;
		while let Ok((id, ts, arrival)) = rx.try_recv() {
			let base = *first.get_or_insert(ts);
			assert_eq!(ts.wrapping_sub(base) % 1500, 0);
			frames.entry(ts).or_default()[usize::from(id)] = Some(arrival);
		}
		let arrivals = frames.values().filter_map(|times| times[0]);
		let elapsed = arrivals.clone().max().unwrap().duration_since(arrivals.min().unwrap());
		eprintln!("Frame arrival span for the first viewer {elapsed:?}");
		let mut spreads: Vec<_> = frames
			.values()
			.filter(|v| v.iter().all(Option::is_some))
			.map(|v| {
				let times = v.iter().flatten();
				times.clone().max().unwrap().duration_since(*times.min().unwrap())
			})
			.collect();
		assert!(spreads.len() >= 225, "{} shared frames", spreads.len());
		spreads.sort_unstable();
		eprintln!(
			"{} common RTP frame timestamps, p50 {:?}, p95 {:?}, max {:?}",
			spreads.len(),
			spreads[spreads.len() / 2],
			spreads[spreads.len() * 95 / 100],
			spreads.last().unwrap()
		);
		for (_, pc) in viewers {
			pc.close().await?;
		}
		Ok(())
	})
	.await?
}

#[tokio::test]
#[ignore = "requires FFmpeg with libvpx and libopus, and a non-loopback network interface"]
async fn two_viewers_receive_audio_and_video() -> Result<()> {
	time::timeout(Duration::from_secs(20), async {
		let (packets, _) = broadcast::channel(512);
		let (tx, mut rx) = mpsc::channel(4);
		let (a, b) = tokio::try_join!(viewer(&packets, 1, tx.clone(), None), viewer(&packets, 2, tx, None))?;
		assert_eq!(a.0.codec(), 0);
		assert_eq!(b.0.codec(), 1);
		assert!(!a.0.take_frame_sent() && !b.0.take_frame_sent());
		let mut ffmpeg = tokio::process::Command::new("ffmpeg");
		ffmpeg.args([
			"-re",
			"-f",
			"lavfi",
			"-i",
			"testsrc2=size=640x360:rate=30:duration=2",
			"-f",
			"lavfi",
			"-i",
			"sine=frequency=440:duration=2",
		]);
		media::stream(
			ffmpeg,
			media::Input::Split,
			packets,
			encoder::Control::new(VideoConfig::default(), [5000, 5000]),
			"ffmpeg",
		)
		.await?;
		let mut got = Vec::new();
		for _ in 0..4 {
			got.push(rx.recv().await.unwrap());
		}
		for id in [1, 2] {
			assert!(got.contains(&(id, RTPCodecType::Audio)));
			assert!(got.contains(&(id, RTPCodecType::Video)));
		}
		assert!(a.0.take_frame_sent() && b.0.take_frame_sent());
		a.1.close().await?;
		b.1.close().await?;
		Ok(())
	})
	.await?
}

#[tokio::test]
#[ignore = "requires FFmpeg with libvpx and libopus"]
async fn twitch_timestamp_jump_does_not_freeze_media() -> Result<()> {
	let (tx, mut rx) = broadcast::channel(512);
	let mut ffmpeg = tokio::process::Command::new("ffmpeg");
	ffmpeg.args([
		"-f",
		"lavfi",
		"-i",
		"testsrc=size=320x180:rate=30:duration=3,setpts='PTS+gte(T,1)*4600/TB'[out0];sine=duration=3,asetpts='PTS+gte(T,1)*4600/TB'[out1]",
	]);
	let start = Instant::now();
	let mut stream = std::pin::pin!(media::stream(
		ffmpeg,
		media::Input::Live,
		tx,
		encoder::Control::new(VideoConfig { height: 480, ..Default::default() }, [1200, 0]),
		"ffmpeg"
	));
	let mut last = [Duration::ZERO; 2];
	time::timeout(Duration::from_secs(10), async {
		loop {
			tokio::select! {
				result = &mut stream => break result,
				Ok(frame) = rx.recv() => last[frame.audio as usize] = start.elapsed(),
			}
		}
	})
	.await??;
	assert!(last.iter().all(|t| *t > Duration::from_secs(2)), "{last:?}");
	Ok(())
}

async fn local_vod() -> Result<(String, tokio::task::JoinHandle<()>)> {
	// A seekable HTTP source longer than the watchdog timeout. Serve
	// generated media only on loopback, without depending on YouTube or SponsorBlock.
	let output = tokio::process::Command::new("ffmpeg")
		.args([
			"-v",
			"error",
			"-f",
			"lavfi",
			"-i",
			"color=size=320x180:rate=30:duration=69",
			"-f",
			"lavfi",
			"-i",
			"sine=sample_rate=48000:duration=69",
			"-c:v",
			"libx264",
			"-threads",
			"2",
			"-preset",
			"ultrafast",
			"-g",
			"15",
			"-c:a",
			"aac",
			"-movflags",
			"frag_keyframe+empty_moov",
			"-f",
			"mp4",
			"pipe:1",
		])
		.output()
		.await?;
	assert!(output.status.success());
	let bytes = axum::body::Bytes::from(output.stdout);
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
	let url = format!("http://{}/video", listener.local_addr()?);
	let app = axum::Router::new().route(
		"/video",
		axum::routing::get(move |headers: axum::http::HeaderMap| async move {
			let offset = headers
				.get("range")
				.and_then(|s| s.to_str().ok()?.strip_prefix("bytes=")?.split_once('-')?.0.parse::<usize>().ok())
				.unwrap_or(0);
			let len = bytes.len();
			axum::http::Response::builder()
				.status(206)
				.header("accept-ranges", "bytes")
				.header("content-range", format!("bytes {offset}-{}/{len}", len - 1))
				.body(axum::body::Body::from(bytes.slice(offset.min(len)..)))
				.unwrap()
		}),
	);
	let server = tokio::spawn(async move {
		let _ = axum::serve(listener, app).await;
	});
	Ok((url, server))
}

#[tokio::test]
#[ignore = "requires FFmpeg with libx264, libvpx and AAC"]
async fn sponsorblock_keeps_audio_and_video_together() -> Result<()> {
	let (url, server) = local_vod().await?;
	let (tx, mut rx) = broadcast::channel(512);
	let control = encoder::Control::new(VideoConfig::default(), [1200, 1500]);
	control.configure("320 180", cadence::Fps::parse("30"));
	control.enable_playback(69000);
	control.set_cuts(vec![sponsor::Cut { start: 1000, end: 68000 }], "ready");
	let source = seek::Source { tools: Default::default(), urls: vec![url] };
	let start = Instant::now();
	let mut pipeline = std::pin::pin!(media::stream(
		tokio::process::Command::new("ffmpeg"),
		media::Input::Vod(Box::new(source), false),
		tx,
		control.clone(),
		"ffmpeg"
	));
	let (mut frames, mut audio) = ([0i32; 2], 0i32);
	let mut previous = None;
	let mut max_gap = Duration::ZERO;
	loop {
		tokio::select! {
			result=&mut pipeline=>{result?;break;},
			Ok(frame)=rx.recv()=>{
				if frame.audio {
					assert!(frames.iter().all(|&n| n>0));
					audio+=1;
				} else if frame.bytes[1]&128!=0 {
					let i = encoder::PAYLOADS.iter().position(|pt| *pt==frame.bytes[1]&127).unwrap();
					let now=Instant::now();
					if let Some(last)=previous {max_gap=max_gap.max(now-last);}
					previous=Some(now);
					frames[i]+=1;
				}
				assert!(frames.iter().all(|n| (n*1000/30-audio*20).abs() < 80));
			}
		}
	}
	server.abort();
	assert!((1.8..6.0).contains(&start.elapsed().as_secs_f64()));
	assert!(max_gap < Duration::from_millis(300), "{max_gap:?}");
	assert!((97..=103).contains(&audio), "{audio} audio packets");
	assert!(frames.iter().all(|n| (58..=62).contains(n)), "{frames:?} frames");
	assert_eq!(control.filters().skipped_ms, 67000);
	Ok(())
}

#[test]
fn playback_commands_and_sponsor_positions() {
	use VideoAction::*;
	assert_eq!(parse_seek("1:02:03"), Some(Seek(3723000)));
	assert_eq!(parse_seek("+10"), Some(Jump(10000)));
	assert_eq!(parse_seek("-1:30"), Some(Jump(-90000)));
	for bad in ["", "1:60", "1:2:3:4", "-+1", "1.5", "18446744073709551615"] {
		assert!(parse_seek(bad).is_none());
	}
	let c = encoder::Control::new(VideoConfig::default(), [0, 0]);
	assert!(!c.change(Pause));
	c.enable_playback(150000);
	c.set_cuts(
		vec![
			sponsor::Cut { start: 0, end: 2000 },
			sponsor::Cut { start: 52530, end: 119390 },
			sponsor::Cut { start: 140000, end: 150000 },
		],
		"ready",
	);
	assert!(c.change(Seek(120000)));
	assert!(c.change(Pause));
	assert!(c.change(Jump(-10000)));
	assert_eq!(c.playback().unwrap().position_ms, 43140);
	assert!(c.change(Jump(10000)));
	assert_eq!(c.playback().unwrap().position_ms, 120000);
	assert!(c.change(Seek(59000)));
	assert_eq!(c.playback().unwrap().position_ms, 119390);
	c.position(0, 0);
	assert_eq!(c.playback().unwrap().position_ms, 119390);
	assert!(c.playback().unwrap().paused);
	assert!(c.change(Seek(u64::MAX)));
	assert_eq!(c.playback().unwrap().position_ms, 139500);
	assert!(c.change(Jump(i64::MIN)));
	assert_eq!(c.playback().unwrap().position_ms, 2000);
	assert_eq!(c.filters().skipped_segments, 0);
	assert!(c.change(Resume));
	assert!(c.playback().unwrap().seeking);
}

#[tokio::test]
#[ignore = "requires FFmpeg with libx264, libvpx and AAC"]
async fn playback_controls_preserve_rtp_across_restarts() -> Result<()> {
	use VideoAction::*;
	let (url, server) = local_vod().await?;
	for cuts in [false, true] {
		let (tx, mut rx) = broadcast::channel::<peer::Frame>(512);
		let control = encoder::Control::new(VideoConfig::default(), [1200, 1500]);
		control.configure("320 180", cadence::Fps::parse("30"));
		control.enable_playback(69000);
		if cuts {
			control.set_cuts(vec![sponsor::Cut { start: 1000, end: 28000 }], "ready");
		}
		let source = seek::Source { tools: Default::default(), urls: vec![url.clone()] };
		let mut stream = std::pin::pin!(media::stream(
			tokio::process::Command::new("ffmpeg"),
			media::Input::Vod(Box::new(source), false),
			tx,
			control.clone(),
			"ffmpeg"
		));
		let mut last: [Option<(u16, u32)>; 3] = [None; 3];
		let test = async {
			for start in [0, 42000, 300, 32000] {
				let mut seen = [false; 3];
				while seen.contains(&false) || control.playback().unwrap().position_ms < start + 160 {
					let frame = rx.recv().await?;
					let data = &frame.bytes;
					let i = if frame.audio { 2 } else { encoder::PAYLOADS.iter().position(|pt| *pt == data[1] & 127).unwrap() };
					let seq = u16::from_be_bytes(data[2..4].try_into()?);
					let ts = u32::from_be_bytes(data[4..8].try_into()?);
					if let Some((prev, t)) = last[i].replace((seq, ts)) {
						assert_eq!(seq, prev.wrapping_add(1));
						assert!(ts.wrapping_sub(t) <= if i == 2 { 960 } else { 3000 });
					}
					seen[i] = true;
				}
				assert!(control.playback().unwrap().position_ms < start + 1000);
				match start {
					0 => {
						control.change(Pause);
						// Packets already published before pause remain in the receiver.
						let pending = rx.len();
						let at = control.playback().unwrap().position_ms;
						// Include a pause beyond both the buffer lifetime and the stall timeout.
						let delay = if cuts { Duration::from_secs(26) } else { Duration::from_millis(200) };
						tokio::time::sleep(delay).await;
						assert_eq!(control.playback().unwrap().position_ms, at);
						assert_eq!(rx.len(), pending);
						control.change(Seek(42000));
						assert!(control.playback().unwrap().paused);
						control.change(Resume);
					}
					42000 => {
						control.change(Seek(300));
					}
					300 => {
						control.change(Seek(31000));
						control.change(Jump(1000));
					}
					_ => {}
				}
			}
			assert_eq!(control.filters().skipped_segments, 0);
			Ok::<_, anyhow::Error>(())
		};
		tokio::select! {
			result=&mut stream=>{result?;anyhow::bail!("stream ended early")},
			result=tokio::time::timeout(Duration::from_secs(45),test)=>result??,
		}
	}
	server.abort();
	Ok(())
}

#[tokio::test]
#[ignore = "requires FFmpeg"]
async fn fractional_source_preserves_rtp_cadence() -> Result<()> {
	let (tx, mut rx) = broadcast::channel(512);
	let control = encoder::Control::new(VideoConfig::default(), [0, 1500]);
	control.configure("640 360", cadence::Fps::parse("59.94"));
	let mut ffmpeg = tokio::process::Command::new("ffmpeg");
	ffmpeg.args([
		"-f",
		"lavfi",
		"-i",
		"testsrc2=size=640x360:rate=60000/1001:duration=2",
		"-f",
		"lavfi",
		"-i",
		"sine=duration=2",
	]);
	let mut pipeline = std::pin::pin!(media::stream(ffmpeg, media::Input::Split, tx, control, "ffmpeg"));
	let mut previous = None;
	let mut frames = 0;
	loop {
		tokio::select! {
		result=&mut pipeline=>{result?; break;},
		Ok(frame)=rx.recv()=>{
		if !frame.audio && frame.bytes[1]&128!=0{
		let ts=u32::from_be_bytes(frame.bytes[4..8].try_into()?);
		if let Some(prev)=previous{assert!(matches!(ts.wrapping_sub(prev),1501|1502));}
		previous=Some(ts);
		frames+=1;
		}
		}
		}
	}
	assert!((118..=120).contains(&frames), "{frames} frames");
	Ok(())
}

#[tokio::test]
#[ignore = "requires FFmpeg, H.264 and VP8"]
async fn adaptive_encoder_restarts_without_restarting_the_source() -> Result<()> {
	let (tx, mut rx) = broadcast::channel(512);
	let mut ffmpeg = tokio::process::Command::new("ffmpeg");
	ffmpeg.args([
		"-re",
		"-f",
		"lavfi",
		"-i",
		"testsrc2=size=1920x1080:rate=30:duration=5",
		"-f",
		"lavfi",
		"-i",
		"sine=duration=5",
	]);
	let control = encoder::Control::new(VideoConfig::default(), [0, 5000]);
	let mut pipeline = std::pin::pin!(media::stream(ffmpeg, media::Input::Split, tx, control.clone(), "ffmpeg"));
	let mut previous = None;
	let mut frames = 0;
	let mut switched = false;
	time::timeout(Duration::from_secs(14), async {
		loop {
			tokio::select! {
			result=&mut pipeline=>break result,
			frame=rx.recv()=>{
			let frame=frame?;
			if !frame.audio && frame.bytes[1]&128!=0{
			frames+=1;
			let ts=u32::from_be_bytes(frame.bytes[4..8].try_into()?);
			if let Some(prev)=previous{assert_eq!(ts.wrapping_sub(prev),3000);}
			previous=Some(ts);
			if frames==45{control.set([0,2400]);}
			if control.status().iter().any(|(_,bps)|*bps==2400) {switched=true;}
			}
			}
			}
		}
	})
	.await??;
	assert!(switched && frames >= 145, "frames {frames}");
	Ok(())
}

// Run against an isolated test server with one bot, default channel, prefix and open admin list.
#[tokio::test]
#[ignore = "requires TS6_TEST_ADDRESS and TS6_TEST_URL, sends chat commands to a running test bot"]
async fn ts6_live_roundtrip() -> Result<()> {
	let addr = std::env::var("TS6_TEST_ADDRESS")?;
	let url = std::env::var("TS6_TEST_URL")?;
	let duration = Duration::from_secs(std::env::var("TS6_TEST_SECONDS").unwrap_or_else(|_| "0".into()).parse()?);
	let source = media::source(&url).ok_or_else(|| anyhow!("expected a video URL"))?;
	let mut identity = Identity::create();
	identity.upgrade_level(8);
	let mut con = Connection::build(effective_address(&addr).await)
		.identity(identity)
		.name("Video Test")
		.logger(crate::tslog::logger())
		.connect()?;
	let (tx, mut rx) = mpsc::channel(4);
	let mut media = MediaEngine::default();
	media.register_default_codecs()?;
	let pc = APIBuilder::new().with_media_engine(media).build().new_peer_connection(Default::default()).await?;
	pc.on_track(Box::new(move |track, _, _| {
		let tx = tx.clone();
		// WebRTC serializes on_track callbacks. Read the two tracks concurrently.
		tokio::spawn(async move {
			let first = Instant::now();
			let mut previous = first;
			let mut max_gap = Duration::ZERO;
			let mut frames = 0;
			for n in 1.. {
				let Ok(Ok((packet, _))) = time::timeout(Duration::from_secs(8), track.read_rtp()).await else {
					eprintln!("{:?} stalled after {frames} frames", track.kind());
					return;
				};
				if track.kind() == RTPCodecType::Audio || packet.header.marker {
					let now = Instant::now();
					if now.duration_since(previous) > Duration::from_millis(250) {
						eprintln!("{:?} gap {:?} at {:?}", track.kind(), now.duration_since(previous), first.elapsed());
					}
					max_gap = max_gap.max(now.duration_since(previous));
					previous = now;
					frames += 1;
				}
				if n >= 10 && first.elapsed() >= duration {
					eprintln!("{:?}: {frames} frames, longest gap {max_gap:?}", track.kind());
					break;
				}
			}
			let _ = tx.send(track.kind()).await;
		});
		Box::pin(async {})
	}));
	let mut got = Vec::new();
	let mut joined = None;
	let mut requested = false;
	let start = Instant::now();
	let mut tick = time::interval(Duration::from_millis(50));
	loop {
		anyhow::ensure!(start.elapsed() < Duration::from_secs(75) + duration, "TS6 timed out, received tracks {got:?}");
		let mut events = con.events();
		tokio::select! {
			item = events.next() => {
				match item.ok_or_else(|| anyhow!("disconnected"))?? {
					StreamItem::BookEvents(list) => for event in list {
						if let Event::Message { message, .. } = event {
							eprintln!("chat: {message}");
						}
					},
					StreamItem::MessageResult(_, Err(e)) => anyhow::bail!("message failed: {e}"),
					_ => {}
				}
				continue;
			}
			_ = tick.tick() => {}
		}
		drop(events);
		let Ok(state) = con.get_state() else { continue };
		if !requested && state.clients.len() >= 2 {
			anyhow::ensure!(con.get_tsproto_client()?.stream_p2p, "TS6 missing STREAM_P2P");
			state.send_message(MessageTarget::Channel, &format!("!live {url}")).send(&mut con)?;
			eprintln!("Requested {}", source.name);
			requested = true;
		}
		while let Some(data) = con.get_tsproto_client_mut()?.pop_stream_event() {
			use tsproto_packets::commands::{CommandItem, CommandParser};
			let (event, items) = CommandParser::new(&data);
			eprintln!("notification {}", String::from_utf8_lossy(event));
			let args: HashMap<_, _> = items
				.filter_map(|i| {
					let CommandItem::Argument(a) = i else { return None };
					Some((std::str::from_utf8(a.name()).ok()?, a.value().get_str().ok()?.into_owned()))
				})
				.collect();
			let id = &args["id"];
			match event {
				b"notifystreamstarted" if requested && args.get("name").is_some_and(|s| s == source.name) => {
					let owner = &args["clid"];
					joined = Some((id.clone(), owner.clone()));
					wire::send(
						&mut con,
						wire::command("joinstreamrequest", &[("id", id), ("clid", owner), ("msg", "test"), ("is_remove", "0")]),
					)?;
				}
				b"notifyrespondjoinstreamrequest" => {
					let (session, owner) = joined.as_ref().unwrap();
					assert_eq!(id, session);
					assert_eq!(args["decision"], "1");
					for line in args["offer"].lines().filter(|line| line.starts_with("a=candidate:")) {
						let port = line.split_whitespace().nth(5).unwrap().parse::<u16>()?;
						assert!((50000..=50031).contains(&port), "unexpected candidate port {port}");
					}
					pc.set_remote_description(RTCSessionDescription::offer(args["offer"].clone())?).await?;
					let mut gathered = pc.gathering_complete_promise().await;
					pc.set_local_description(pc.create_answer(None).await?).await?;
					time::timeout(Duration::from_secs(5), gathered.recv()).await?;
					let sdp = pc.local_description().await.unwrap().sdp;
					let json = serde_json::json!({"cmd":"answer","args":{"answer":sdp}}).to_string();
					wire::send(&mut con, wire::command("streamsignaling", &[("id", id), ("clid", owner), ("json", &json)]))?;
				}
				b"notifystreamstopped" if joined.as_ref().is_some_and(|(sid, _)| sid == id) => {
					pc.close().await?;
					assert!(got.contains(&RTPCodecType::Audio) && got.contains(&RTPCodecType::Video));
					return Ok(());
				}
				_ => {}
			}
		}
		if let Ok(kind) = rx.try_recv() {
			eprintln!("Received {kind:?}");
			got.push(kind);
			if got.len() == 2 {
				con.get_state()?.send_message(MessageTarget::Channel, "!livestop").send(&mut con)?;
			}
		}
	}
}
