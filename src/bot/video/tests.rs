//! Real transport test. No TeamSpeak credentials or external media needed.
use super::*;
use webrtc::{
	api::{media_engine::MediaEngine, APIBuilder},
	peer_connection::{sdp::session_description::RTCSessionDescription, RTCPeerConnection},
	rtp_transceiver::rtp_codec::RTPCodecType,
};

async fn viewer(
	packets: &broadcast::Sender<peer::Frame>,
	id: u16,
	tracks: mpsc::Sender<(u16, RTPCodecType)>,
) -> Result<(peer::Peer, RTCPeerConnection)> {
	let mut p = peer::Peer::start(None, packets.subscribe());
	let sdp = (&mut p.offer).await?;
	assert!(sdp.contains("m=audio") && sdp.contains("m=video"));
	assert!(sdp.contains("VP8/90000") && sdp.contains("opus/48000/2"));
	assert!(wire::respond("stream-id", ClientId(id), Some(&sdp)).content().len() < 9150);
	let mut media = MediaEngine::default();
	media.register_default_codecs()?;
	let api = APIBuilder::new().with_media_engine(media).build();
	let pc = api.new_peer_connection(Default::default()).await?;
	pc.on_track(Box::new(move |track, _, _| {
		let tx = tracks.clone();
		Box::pin(async move {
			if let Ok((packet, _)) = track.read_rtp().await {
				assert!(!packet.payload.is_empty());
				let _ = tx.send((id, track.kind())).await;
			}
		})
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

#[tokio::test]
#[ignore = "requires FFmpeg with libvpx and libopus, and a non-loopback network interface"]
async fn two_viewers_receive_audio_and_video() -> Result<()> {
	time::timeout(Duration::from_secs(20), async {
		let (packets, _) = broadcast::channel(512);
		let (tx, mut rx) = mpsc::channel(4);
		let (a, b) = tokio::try_join!(viewer(&packets, 1, tx.clone()), viewer(&packets, 2, tx))?;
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
		media::stream(ffmpeg, media::Input::Split, packets).await?;
		let mut got = Vec::new();
		for _ in 0..4 {
			got.push(rx.recv().await.unwrap());
		}
		for id in [1, 2] {
			assert!(got.contains(&(id, RTPCodecType::Audio)));
			assert!(got.contains(&(id, RTPCodecType::Video)));
		}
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
	let mut stream = std::pin::pin!(media::stream(ffmpeg, media::Input::TwitchLive, tx));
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

// Run against an isolated test server with one bot, default channel, prefix and open admin list.
#[tokio::test]
#[ignore = "requires TS6_TEST_ADDRESS and TS6_TEST_URL, sends chat commands to a running test bot"]
async fn ts6_live_roundtrip() -> Result<()> {
	let addr = std::env::var("TS6_TEST_ADDRESS")?;
	let url = std::env::var("TS6_TEST_URL")?;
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
		Box::pin(async move {
			for _ in 0..10 {
				if track.read_rtp().await.is_err() {
					return;
				}
			}
			let _ = tx.send(track.kind()).await;
		})
	}));
	let mut got = Vec::new();
	let mut joined = None;
	let mut requested = false;
	let start = Instant::now();
	let mut tick = time::interval(Duration::from_millis(50));
	loop {
		anyhow::ensure!(start.elapsed() < Duration::from_secs(75), "TS6 timed out, received tracks {got:?}");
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
