//! Native TS6 publisher. The bot loop owns signalling, worker tasks own media and WebRTC.
mod audience;
mod cadence;
mod encoder;
mod media;
mod seek;
mod sponsor;
mod twitch;
use crate::config::VideoConfig;
use std::net::Ipv4Addr;

async fn address(cfg: &VideoConfig) -> Result<Option<Ipv4Addr>> {
	if !cfg.public_ip {
		return Ok(cfg.advertised_ip);
	}
	let client = reqwest::Client::builder()
		.no_proxy()
		.redirect(reqwest::redirect::Policy::none())
		.timeout(Duration::from_secs(5))
		.build()?;
	let ip: Ipv4Addr = client.get("https://api.ipify.org").send().await?.error_for_status()?.text().await?.trim().parse()?;
	anyhow::ensure!(public_v4(ip), "public IP lookup returned a non-public address");
	Ok(Some(ip))
}

fn public_v4(ip: Ipv4Addr) -> bool {
	!ip.is_private()
		&& !ip.is_documentation()
		&& !ip.is_link_local()
		&& !ip.is_loopback()
		&& !matches!(ip.octets(), [0 | 224..=255, ..] | [100, 64..=127, ..] | [198, 18 | 19, ..] | [192, 0, 0, ..])
}
mod peer;
#[cfg(test)]
mod tests;
mod wire;

use super::*;
use tokio::sync::{broadcast, oneshot};
use wire::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
	TwitchSubscribers,
	TwitchVod,
	Other,
}

impl Failure {
	pub(super) fn code(self) -> &'static str {
		match self {
			Self::TwitchSubscribers => "twitch_subscribers",
			Self::TwitchVod => "twitch_vod",
			Self::Other => "other",
		}
	}
}

impl std::fmt::Display for Failure {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(match self {
			Self::TwitchSubscribers => "Twitch replay requires subscriber access",
			Self::TwitchVod => "yt-dlp could not resolve Twitch replay",
			Self::Other => "stream error",
		})
	}
}
impl std::error::Error for Failure {}

pub(super) struct Live {
	audience: audience::Audience,
	name: &'static str,
	channel: ChannelId,
	requester: Option<Notify>,
	cfg: VideoConfig,
	ip: Option<Ipv4Addr>,
	control: encoder::Control,
	rates: [encoder::Rate; 2],
	last_feedback: Instant,
	id: Option<String>,
	announced: Option<Instant>,
	last_viewer: Instant,
	peers: HashMap<ClientId, (String, peer::Peer)>,
	packets: broadcast::Sender<peer::Frame>,
	ready: oneshot::Receiver<Option<Ipv4Addr>>,
	start: Option<oneshot::Sender<()>>,
	worker: tokio::task::JoinHandle<()>,
	result: oneshot::Receiver<Result<()>>,
}

impl Drop for Live {
	fn drop(&mut self) {
		self.worker.abort();
	}
}

impl Live {
	fn new(
		source: media::Source,
		tools: crate::config::ToolsConfig,
		channel: ChannelId,
		requester: Option<Notify>,
		by: Who,
		cfg: VideoConfig,
	) -> Self {
		let name = source.name;
		let (packets, _) = broadcast::channel(512);
		let output = packets.clone();
		let (ready_tx, ready) = oneshot::channel();
		let (start, wait) = oneshot::channel();
		let (finish, result) = oneshot::channel();
		let control = encoder::Control::new(cfg.clone(), [0, 0]);
		let live = control.clone();
		let worker = tokio::spawn(async move {
			let r = async {
				let (ip, (cmd, input)) = tokio::try_join!(address(&live.cfg), media::resolve(&tools, source, &live))?;
				let _ = ready_tx.send(ip);
				wait.await?;
				media::stream(cmd, input, output, live, &tools.ffmpeg).await
			}
			.await;
			let _ = finish.send(r);
		});
		Self {
			audience: audience::Audience::new(by),
			name,
			channel,
			requester,
			rates: [encoder::Rate::new(control.target()); 2],
			last_feedback: Instant::now(),
			control,
			cfg,
			ip: None,
			id: None,
			announced: None,
			last_viewer: Instant::now(),
			peers: HashMap::new(),
			packets,
			ready,
			start: Some(start),
			worker,
			result,
		}
	}

	pub(super) fn status(&self) -> crate::web::VideoStatus {
		let viewers = self.peers.values().filter(|(_, p)| p.connected()).count();
		crate::web::VideoStatus {
			platform: self.name,
			filters: self.control.filters(),
			viewers,
			limit: self.cfg.max_viewers,
			height: self.control.size().1,
			fps: self.control.fps().value(),
			source_fps: self.control.source_fps().map(|fps| fps.value()),
			phase: if self.id.is_none() {
				"preparing"
			} else if viewers == 0 {
				"waiting"
			} else {
				"live"
			},
			encoders: self.control.status(),
		}
	}

	fn update_encoders(&mut self) {
		let mut active = [false; 2];
		let mut worst = [None; 2];
		let update = self.cfg.adaptive && self.last_feedback.elapsed() >= Duration::from_secs(4);
		for (_, peer) in self.peers.values().filter(|(_, p)| p.connected()) {
			let i = peer.codec();
			active[i] = true;
			if update {
				worst[i] = worst[i].max(peer.loss());
			}
		}
		if update {
			for (rate, loss) in self.rates.iter_mut().zip(worst) {
				rate.observe(loss);
			}
			self.last_feedback = Instant::now();
		}
		let rates = std::array::from_fn(|i| if active[i] { self.rates[i].current } else { 0 });
		self.control.set(rates);
	}

	fn tick(&mut self, con: &mut Connection) -> Result<bool> {
		use oneshot::error::TryRecvError;
		match self.result.try_recv() {
			Ok(r) => {
				r?;
				return Ok(false);
			}
			Err(TryRecvError::Closed) => return Err(anyhow!("media worker stopped")),
			Err(TryRecvError::Empty) => {}
		}
		let state = con.get_state()?;
		if state.clients.get(&state.own_client).map(|me| me.channel) != Some(self.channel) {
			return Ok(false);
		}
		self.peers.retain(|&id, (uid, p)| {
			in_bot_channel(state, id) && client_uid(con, id).as_ref() == Some(uid) && !p.input.is_closed()
		});
		let at = Instant::now();
		for (&clid, (uid, p)) in &self.peers {
			if p.take_frame_sent() {
				self.audience.sent(at, uid, &state.clients[&clid].name);
			}
		}
		if let Ok(ip) = self.ready.try_recv() {
			self.ip = ip;
			let target = self.control.target();
			self.rates = [encoder::Rate::new(target); 2];
			wire::send(con, wire::setup(self.name, target, self.cfg.max_viewers))?;
			self.announced = Some(Instant::now());
		}
		if let Some(id) = &self.id {
			for (&clid, (_, p)) in &mut self.peers {
				if let Ok(offer) = p.offer.try_recv() {
					wire::send(con, wire::respond(id, clid, Some(&offer)))?;
				}
			}
			if self.peers.values().any(|(_, p)| p.connected()) {
				self.update_encoders();
				self.last_viewer = Instant::now();
				if let Some(start) = self.start.take() {
					let _ = start.send(());
				}
			}
			if self.last_viewer.elapsed() > Duration::from_secs(self.cfg.idle_seconds) {
				return Ok(false);
			}
		} else if self.announced.is_some_and(|t| t.elapsed() > Duration::from_secs(12)) {
			return Err(anyhow!("no TS6 stream confirmation"));
		}
		Ok(true)
	}

	fn event(&mut self, con: &mut Connection, n: wire::Notice) -> Result<bool> {
		let state = con.get_state()?;
		if self.id.as_ref() != Some(&n.id) {
			return Ok(true);
		}
		match n.kind {
			Kind::Stopped => {
				self.id = None;
				return Ok(false);
			}
			Kind::Join(id) => {
				let uid = client_uid(con, id);
				if !in_bot_channel(state, id)
					|| id == state.own_client
					|| self.peers.len() >= self.cfg.max_viewers
					|| uid.is_none()
				{
					wire::send(con, wire::respond(&n.id, id, None))?;
				} else if let Some(uid) = uid {
					self.peers.entry(id).or_insert_with(|| {
						(uid, peer::Peer::start(self.ip, self.packets.subscribe(), self.cfg.codec, self.control.level()))
					});
				}
			}
			Kind::Leave(id) => {
				self.peers.remove(&id);
			}
			Kind::Signal(id, s) => {
				if let Some((_, p)) = self.peers.get(&id) {
					let _ = p.input.try_send(s);
				}
			}
			Kind::Started(_) => {}
		}
		Ok(true)
	}
}

impl Bot {
	pub(super) fn cmd_live(&mut self, con: &mut Connection, reply: ReplyTo, from: ClientId, args: &str, by: Who) {
		let Ok(state) = con.get_state() else { return };
		if !in_bot_channel(state, from) {
			return;
		}
		let requester = Notify { clid: from.0, uid: client_uid(con, from) };
		let l = self.lang();
		let msg = match self.start_video(con, args, Some(requester), by, l) {
			Ok(()) => tr!(l, en: "Preparing the video…", fr: "Préparation de la vidéo…"),
			Err(msg) => msg,
		};
		self.say(con, reply, msg);
	}

	pub(super) fn start_video(
		&mut self,
		con: &mut Connection,
		args: &str,
		requester: Option<Notify>,
		by: Who,
		l: Lang,
	) -> std::result::Result<(), &'static str> {
		if !self.cfg.video.enabled {
			return Err(tr!(l, en: "Enable video in the Video tab.", fr: "Active la vidéo dans l’onglet Vidéo."));
		}
		if !con.get_tsproto_client().is_ok_and(|c| c.stream_p2p) {
			return Err(
				tr!(l, en: "This server does not support TS6 screen sharing.", fr: "Ce serveur ne prend pas en charge le partage vidéo TS6."),
			);
		}
		if self.player.is_blind() || self.blind_brief().is_some() {
			return Err(tr!(l, en: "Wait for the blind test to finish.", fr: "Attends la fin du blind test."));
		}
		if self.video.is_some() {
			return Err(tr!(l, en: "A stream is already running.", fr: "Un live est déjà en cours."));
		}
		let source = media::source(args).ok_or(
			tr!(l, en: "Provide a YouTube, Twitch, Kick or TikTok link.", fr: "Indique un lien YouTube, Twitch, Kick ou TikTok."),
		)?;
		let channel = con
			.get_state()
			.ok()
			.and_then(|s| s.clients.get(&s.own_client))
			.map(|me| me.channel)
			.ok_or(tr!(l, en: "No TeamSpeak channel.", fr: "Aucun salon TeamSpeak."))?;
		self.video_failure = None;
		self.video = Some(Live::new(source, self.cfg.resolved_tools(), channel, requester, by, self.cfg.video.clone()));
		Ok(())
	}

	pub(super) fn finish_video(&mut self) {
		if let Some(v) = self.video.take() {
			if let Some(mut entry) = v.audience.record(v.name) {
				let filters = v.control.filters();
				entry.skipped_ms = filters.skipped_ms;
				entry.skipped_segments = filters.skipped_segments;
				self.history.append(&[entry]);
			}
		}
	}

	pub(super) fn stop_live(&mut self, con: &mut Connection) -> bool {
		let Some(v) = &self.video else { return false };
		if let Some(id) = &v.id {
			if let Err(e) = wire::send(con, wire::stop(id)) {
				tracing::warn!("Could not stop TS6 stream: {e}");
			}
		}
		self.finish_video();
		true
	}

	pub(super) fn live_tick(&mut self, con: &mut Connection) {
		let result = self.poll_live(con);
		if matches!(result, Ok(true)) {
			return;
		}
		let Some(v) = &self.video else { return };
		let who = v.requester.clone();
		self.stop_live(con);
		self.video_failure = result.as_ref().err().map(|e| e.downcast_ref::<Failure>().copied().unwrap_or(Failure::Other));
		let msg = if let Err(e) = result {
			tracing::warn!("Video stopped: {e}");
			match self.video_failure {
				Some(Failure::TwitchSubscribers) => tr!(self.lang(),
					en: "This Twitch replay is for subscribers only. The bot does not have access.",
					fr: "Cette rediffusion Twitch est réservée aux abonnés. Le bot n’y a pas accès.",
				),
				Some(Failure::TwitchVod) => tr!(self.lang(),
					en: "The bot could not open this Twitch replay. Check that it is still available.",
					fr: "Le bot n’a pas pu ouvrir cette rediffusion Twitch. Vérifie qu’elle est toujours disponible.",
				),
				_ => tr!(self.lang(),
					en: "Stream failed. Check the source, TS6 and bot logs.",
					fr: "Échec du live. Vérifie la source, TS6 et les journaux du bot.",
				),
			}
		} else {
			tr!(self.lang(), en: "Stream ended.", fr: "Live terminé.")
		};
		if let Some(who) = who {
			self.say_private(con, who.clid, who.uid.as_deref(), msg);
		}
	}

	fn poll_live(&mut self, con: &mut Connection) -> Result<bool> {
		while let Some(data) = con.get_tsproto_client_mut()?.pop_stream_event() {
			let Some(n) = wire::parse(&data) else { continue };
			if let Kind::Started(owner) = n.kind {
				if owner != con.get_state()?.own_client {
					continue;
				}
				let Some(v) = self.video.as_mut().filter(|v| v.announced.is_some()) else {
					// The requester cancelled before the server acknowledged setup.
					wire::send(con, wire::stop(&n.id))?;
					continue;
				};
				if v.id.is_some() {
					continue;
				}
				v.id = Some(n.id);
				v.last_viewer = Instant::now();
				let who = v.requester.clone();
				let msg = tr!(self.lang(),
					en: "Stream ready. Click Join in TeamSpeak to start playback.",
					fr: "Live prêt. Clique sur Rejoindre dans TeamSpeak pour démarrer la lecture.",
				);
				if let Some(who) = who {
					self.say_private(con, who.clid, who.uid.as_deref(), msg);
				}
			} else if let Some(v) = &mut self.video {
				if !v.event(con, n)? {
					return Ok(false);
				}
			}
		}
		if let Some(v) = &mut self.video {
			v.tick(con)
		} else {
			Ok(true)
		}
	}
}
