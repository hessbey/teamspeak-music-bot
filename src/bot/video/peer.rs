//! Each viewer has independent ICE, DTLS and RTP state. A slow peer only loses its own packets.
use crate::config::VideoCodec;
use anyhow::{ensure, Context, Result};
use std::sync::atomic::{AtomicU16, AtomicUsize};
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
	api::media_engine::MIME_TYPE_H264,
	rtcp::receiver_report::ReceiverReport,
	rtp::packet::Packet,
	track::track_local::{TrackLocal, TrackLocalContext},
	util::Unmarshal,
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

#[derive(Default)]
struct Feedback {
	frame_sent: AtomicBool,
	codec: AtomicUsize,
	loss: AtomicU16,
}

// Select the sender from codecs actually negotiated in the remote answer.
// Packetization mode 1 and a sufficient constrained-baseline level are required.
pub(super) fn compatible_h264(fmtp: &str, level: u32) -> bool {
	let mut packetized = false;
	let mut profile = None;
	for field in fmtp.split(';').map(str::trim) {
		if field == "packetization-mode=1" {
			packetized = true;
		}
		if let Some(id) = field.strip_prefix("profile-level-id=") {
			profile = u32::from_str_radix(id, 16).ok();
		}
	}
	packetized && profile.is_some_and(|id| id >> 16 == 0x42 && id & 0x4000 != 0 && id & 255 >= level)
}

struct VideoTrack {
	level: u32,
	tracks: [TrackLocalStaticRTP; 2],
	feedback: Arc<Feedback>,
}
impl VideoTrack {
	fn selected(&self) -> &TrackLocalStaticRTP {
		&self.tracks[self.feedback.codec.load(Ordering::Relaxed)]
	}
}

#[async_trait::async_trait]
impl TrackLocal for VideoTrack {
	async fn bind(&self, ctx: &TrackLocalContext) -> webrtc::error::Result<RTCRtpCodecParameters> {
		let codecs = ctx.codec_parameters();
		let h264 = codecs.iter().any(|c| {
			c.capability.mime_type.eq_ignore_ascii_case(MIME_TYPE_H264)
				&& compatible_h264(&c.capability.sdp_fmtp_line, self.level)
		});
		if !h264 && !codecs.iter().any(|c| c.capability.mime_type.eq_ignore_ascii_case(MIME_TYPE_VP8)) {
			return Err(webrtc::Error::ErrUnsupportedCodec);
		}
		self.feedback.codec.store(h264 as usize, Ordering::Relaxed);
		self.selected().bind(ctx).await
	}
	async fn unbind(&self, ctx: &TrackLocalContext) -> webrtc::error::Result<()> {
		self.selected().unbind(ctx).await
	}
	fn id(&self) -> &str {
		"video"
	}
	fn rid(&self) -> Option<&str> {
		None
	}
	fn stream_id(&self) -> &str {
		"live"
	}
	fn kind(&self) -> RTPCodecType {
		RTPCodecType::Video
	}
	fn as_any(&self) -> &dyn std::any::Any {
		self
	}
}

pub(super) struct Peer {
	feedback: Arc<Feedback>,
	pub input: mpsc::Sender<Signal>,
	pub offer: oneshot::Receiver<String>,
	connected: Arc<AtomicBool>,
}

impl Peer {
	pub fn start(ip: Option<Ipv4Addr>, packets: broadcast::Receiver<Frame>, codec: VideoCodec, level: u32) -> Self {
		let (input, rx) = mpsc::channel(32);
		let (tx, offer) = oneshot::channel();
		let connected = Arc::new(AtomicBool::new(false));
		let flag = connected.clone();
		let feedback = Arc::new(Feedback::default());
		let stats = feedback.clone();
		tokio::spawn(async move {
			if let Err(e) = run((ip, codec, level), packets, rx, tx, flag, stats).await {
				tracing::warn!("Video viewer disconnected: {e}");
			}
		});
		Self { input, offer, connected, feedback }
	}

	pub fn codec(&self) -> usize {
		self.feedback.codec.load(Ordering::Relaxed)
	}
	pub fn loss(&self) -> Option<u16> {
		self.feedback.loss.swap(0, Ordering::Relaxed).checked_sub(1)
	}
	pub fn connected(&self) -> bool {
		self.connected.load(Ordering::Relaxed)
	}
	pub fn take_frame_sent(&self) -> bool {
		self.feedback.frame_sent.swap(false, Ordering::Relaxed)
	}
}

async fn run(
	(ip, codec, level): (Option<Ipv4Addr>, VideoCodec, u32),
	packets: broadcast::Receiver<Frame>,
	rx: mpsc::Receiver<Signal>,
	offer: oneshot::Sender<String>,
	connected: Arc<AtomicBool>,
	feedback: Arc<Feedback>,
) -> Result<()> {
	let mut settings = SettingEngine::default();
	settings.set_network_types(vec![NetworkType::Udp4]);
	settings.set_udp_network(UDPNetwork::Ephemeral(EphemeralUDP::new(50000, 50031)?));
	if let Some(ip) = ip {
		settings.set_nat_1to1_ips(vec![ip.to_string()], RTCIceCandidateType::Host);
	}
	let mut media = MediaEngine::default();
	let opus = RTCRtpCodecCapability { mime_type: MIME_TYPE_OPUS.into(), clock_rate: 48000, channels: 2, ..Default::default() };
	let vp8 = RTCRtpCodecCapability { mime_type: MIME_TYPE_VP8.into(), clock_rate: 90000, ..Default::default() };

	let h264 = RTCRtpCodecCapability {
		mime_type: MIME_TYPE_H264.into(),
		clock_rate: 90000,
		sdp_fmtp_line: format!("level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e0{level:02x}"),
		..Default::default()
	};
	for (kind, capability, pt) in
		[(RTPCodecType::Audio, &opus, 111), (RTPCodecType::Video, &h264, 102), (RTPCodecType::Video, &vp8, 96)]
	{
		if (pt == 96 && codec == VideoCodec::H264) || (pt == 102 && codec == VideoCodec::Vp8) {
			continue;
		}
		media.register_codec(
			RTCRtpCodecParameters { capability: capability.clone(), payload_type: pt, ..Default::default() },
			kind,
		)?;
	}
	let audio = Arc::new(TrackLocalStaticRTP::new(opus, "audio".into(), "live".into()));
	let video = Arc::new(VideoTrack {
		level,
		tracks: [vp8, h264].map(|c| TrackLocalStaticRTP::new(c, "video".into(), "live".into())),
		feedback,
	});
	let registry = register_default_interceptors(Registry::new(), &mut media)?;
	let api =
		APIBuilder::new().with_setting_engine(settings).with_media_engine(media).with_interceptor_registry(registry).build();
	let pc = api.new_peer_connection(Default::default()).await?;
	let result = serve(&pc, audio, video, packets, rx, offer, connected).await;
	let _ = pc.close().await;
	result
}

async fn serve(
	pc: &RTCPeerConnection,
	audio: Arc<TrackLocalStaticRTP>,
	video: Arc<VideoTrack>,
	mut packets: broadcast::Receiver<Frame>,
	mut rx: mpsc::Receiver<Signal>,
	offer: oneshot::Sender<String>,
	connected: Arc<AtomicBool>,
) -> Result<()> {
	let mut readers = tokio::task::JoinSet::new();
	let tracks: [Arc<dyn TrackLocal + Send + Sync>; 2] = [audio.clone(), video.clone()];
	for track in tracks {
		let is_video = track.kind() == RTPCodecType::Video;
		let transceiver = pc
			.add_transceiver_from_track(
				track.clone(),
				Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Sendonly, send_encodings: vec![] }),
			)
			.await?;
		let sender = transceiver.sender().await;
		let feedback = video.feedback.clone();
		readers.spawn(async move {
			while let Ok((reports, _)) = sender.read_rtcp().await {
				if !is_video {
					continue;
				}
				for packet in reports {
					if let Some(rr) = packet.as_any().downcast_ref::<ReceiverReport>() {
						for report in &rr.reports {
							feedback.loss.fetch_max(1 + u16::from(report.fraction_lost), Ordering::Relaxed);
						}
					}
				}
			}
		});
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
						   if frame.audio {audio.write(&frame.bytes).await?;}
		else if frame.bytes[1]&127 == [96,102][video.feedback.codec.load(Ordering::Relaxed)]{
		// write() reports the bytes remaining after parsing. write_rtp() reports bytes sent.
		let packet = Packet::unmarshal(&mut frame.bytes.as_ref())?;
		let sent = video.selected().write_rtp(&packet).await?;
		if sent > 0 && packet.header.marker {
			video.feedback.frame_sent.store(true, Ordering::Relaxed);
		}
		}
					   }
					   Err(broadcast::error::RecvError::Closed) => return Ok(()),
					   _ => {}
				   }
			   }
	}
}
