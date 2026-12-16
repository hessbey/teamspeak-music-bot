//! Each viewer has independent ICE, DTLS and RTP state. A slow peer only loses its own packets.
use anyhow::{ensure, Context, Result};
use std::{
	net::Ipv4Addr,
	sync::{
		atomic::{AtomicBool, Ordering},
		Arc,
	},
	time::Duration,
};
use tokio::{
	sync::{broadcast, mpsc, oneshot},
	time::{self, Instant},
};
use webrtc::{
	api::{
		interceptor_registry::register_default_interceptors,
		media_engine::{MediaEngine, MIME_TYPE_OPUS, MIME_TYPE_VP8},
		setting_engine::SettingEngine,
		APIBuilder,
	},
	ice::{
		network_type::NetworkType,
		udp_network::{EphemeralUDP, UDPNetwork},
	},
	ice_transport::{ice_candidate::RTCIceCandidateInit, ice_candidate_type::RTCIceCandidateType},
	interceptor::registry::Registry,
	peer_connection::{
		peer_connection_state::RTCPeerConnectionState as State, sdp::session_description::RTCSessionDescription,
		RTCPeerConnection,
	},
	rtp_transceiver::{
		rtp_codec::{RTCRtpCodecCapability, RTCRtpCodecParameters, RTPCodecType},
		rtp_transceiver_direction::RTCRtpTransceiverDirection,
		RTCRtpTransceiverInit,
	},
	track::track_local::{track_local_static_rtp::TrackLocalStaticRTP, TrackLocalWriter},
};

#[derive(Clone)]
pub(super) struct Frame {
	pub audio: bool,
	pub bytes: Arc<[u8]>,
}

pub(super) enum Signal {
	Answer(String),
	Ice(RTCIceCandidateInit),
}

pub(super) struct Peer {
	pub input: mpsc::Sender<Signal>,
	pub offer: oneshot::Receiver<String>,
	connected: Arc<AtomicBool>,
}

impl Peer {
	pub fn start(ip: Option<Ipv4Addr>, packets: broadcast::Receiver<Frame>) -> Self {
		let (input, rx) = mpsc::channel(32);
		let (tx, offer) = oneshot::channel();
		let connected = Arc::new(AtomicBool::new(false));
		let flag = connected.clone();
		tokio::spawn(async move {
			if let Err(e) = run(ip, packets, rx, tx, flag).await {
				tracing::warn!("Video viewer disconnected: {e}");
			}
		});
		Self { input, offer, connected }
	}

	pub fn connected(&self) -> bool {
		self.connected.load(Ordering::Relaxed)
	}
}

async fn run(
	ip: Option<Ipv4Addr>,
	packets: broadcast::Receiver<Frame>,
	rx: mpsc::Receiver<Signal>,
	offer: oneshot::Sender<String>,
	connected: Arc<AtomicBool>,
) -> Result<()> {
	let mut settings = SettingEngine::default();
	settings.set_network_types(vec![NetworkType::Udp4]);
	settings.set_udp_network(UDPNetwork::Ephemeral(EphemeralUDP::new(50000, 50031)?));
	if let Some(ip) = ip {
		settings.set_nat_1to1_ips(vec![ip.to_string()], RTCIceCandidateType::Host);
	}
	let mut media = MediaEngine::default();
	let mut tracks = Vec::new();
	for (kind, id, mime, clock, channels, pt) in [
		(RTPCodecType::Audio, "audio", MIME_TYPE_OPUS, 48000, 2, 111),
		(RTPCodecType::Video, "video", MIME_TYPE_VP8, 90000, 0, 96),
	] {
		let capability = RTCRtpCodecCapability { mime_type: mime.to_owned(), clock_rate: clock, channels, ..Default::default() };
		media.register_codec(
			RTCRtpCodecParameters { capability: capability.clone(), payload_type: pt, ..Default::default() },
			kind,
		)?;
		tracks.push(Arc::new(TrackLocalStaticRTP::new(capability, id.into(), "live".into())));
	}
	let registry = register_default_interceptors(Registry::new(), &mut media)?;
	let api =
		APIBuilder::new().with_setting_engine(settings).with_media_engine(media).with_interceptor_registry(registry).build();
	let pc = api.new_peer_connection(Default::default()).await?;
	let result = serve(&pc, &tracks, packets, rx, offer, connected).await;
	let _ = pc.close().await;
	result
}

async fn serve(
	pc: &RTCPeerConnection,
	tracks: &[Arc<TrackLocalStaticRTP>],
	mut packets: broadcast::Receiver<Frame>,
	mut rx: mpsc::Receiver<Signal>,
	offer: oneshot::Sender<String>,
	connected: Arc<AtomicBool>,
) -> Result<()> {
	let mut readers = tokio::task::JoinSet::new();
	for track in tracks {
		let transceiver = pc
			.add_transceiver_from_track(
				track.clone(),
				Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Sendonly, send_encodings: vec![] }),
			)
			.await?;
		let sender = transceiver.sender().await;
		readers.spawn(async move { while sender.read_rtcp().await.is_ok() {} });
	}
	// Embed our candidates in the SDP so the TS connection only has to carry one offer.
	let mut done = pc.gathering_complete_promise().await;
	pc.set_local_description(pc.create_offer(None).await?).await?;
	time::timeout(Duration::from_secs(6), done.recv()).await?;
	let sdp = pc.local_description().await.context("missing local SDP")?.sdp;
	ensure!(sdp.contains("a=candidate:"), "no local ICE candidate");
	if offer.send(sdp).is_err() {
		return Ok(());
	}
	let mut pending = Vec::new();
	let mut answered = false;
	let mut tick = time::interval(Duration::from_millis(150));
	let mut last = Instant::now();
	loop {
		tokio::select! {
			signal = rx.recv() => match signal {
				None => return Ok(()),
				Some(Signal::Answer(sdp)) if !answered => {
					pc.set_remote_description(RTCSessionDescription::answer(sdp)?).await?;
					answered = true;
					for c in pending.drain(..) {
						let _ = pc.add_ice_candidate(c).await;
					}
				}
				Some(Signal::Ice(c)) if answered => { let _ = pc.add_ice_candidate(c).await; }
				Some(Signal::Ice(c)) if pending.len() < 32 => pending.push(c),
				_ => {}
			},
			_ = tick.tick() => {
				let state = pc.connection_state();
				connected.store(state == State::Connected, Ordering::Relaxed);
				match state {
					State::Failed | State::Closed => return Ok(()),
					State::Connected => last = Instant::now(),
					_ => ensure!(last.elapsed() < Duration::from_secs(25), "WebRTC negotiation timed out"),
				}
			},
			packet = packets.recv() => match packet {
				Ok(frame) if pc.connection_state() == State::Connected => {
					let track = if frame.audio { &tracks[0] } else { &tracks[1] };
					track.write(&frame.bytes).await?;
				}
				Err(broadcast::error::RecvError::Closed) => return Ok(()),
				_ => {}
			}
		}
	}
}
