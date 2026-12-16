//! Native TS6 publisher. The bot loop owns signalling, worker tasks own media and WebRTC.
mod media;
mod peer;
#[cfg(test)]
mod tests;
mod wire;

use super::*;
use tokio::sync::{broadcast, oneshot};
use wire::Kind;

pub(super) struct Live {
	name: &'static str,
	channel: ChannelId,
	requester: Notify,
	id: Option<String>,
	announced: Option<Instant>,
	last_viewer: Instant,
	peers: HashMap<ClientId, (String, peer::Peer)>,
	packets: broadcast::Sender<peer::Frame>,
	ready: oneshot::Receiver<()>,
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
	fn new(source: media::Source, tools: crate::config::ToolsConfig, channel: ChannelId, requester: Notify) -> Self {
		let name = source.name;
		let (packets, _) = broadcast::channel(512);
		let output = packets.clone();
		let (ready_tx, ready) = oneshot::channel();
		let (start, wait) = oneshot::channel();
		let (finish, result) = oneshot::channel();
		let worker = tokio::spawn(async move {
			let r = async {
				let urls = media::resolve(&tools, source).await?;
				let _ = ready_tx.send(());
				wait.await?;
				media::stream(media::input(&tools, &urls), urls.len() == 2, output).await
			}
			.await;
			let _ = finish.send(r);
		});
		Self {
			name,
			channel,
			requester,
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
		if self.ready.try_recv().is_ok() {
			wire::send(con, wire::setup(self.name))?;
			self.announced = Some(Instant::now());
		}
		if let Some(id) = &self.id {
			for (&clid, (_, p)) in &mut self.peers {
				if let Ok(offer) = p.offer.try_recv() {
					wire::send(con, wire::respond(id, clid, Some(&offer)))?;
				}
			}
			if self.peers.values().any(|(_, p)| p.connected()) {
				self.last_viewer = Instant::now();
				if let Some(start) = self.start.take() {
					let _ = start.send(());
				}
			}
			if self.last_viewer.elapsed() > Duration::from_secs(90) {
				return Ok(false);
			}
		} else if self.announced.is_some_and(|t| t.elapsed() > Duration::from_secs(12)) {
			return Err(anyhow!("no TS6 stream confirmation"));
		}
		Ok(true)
	}

	fn event(&mut self, con: &mut Connection, n: wire::Notice, ip: Option<std::net::Ipv4Addr>) -> Result<bool> {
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
				if !in_bot_channel(state, id) || id == state.own_client || self.peers.len() >= 8 || uid.is_none() {
					wire::send(con, wire::respond(&n.id, id, None))?;
				} else if let Some(uid) = uid {
					self.peers.entry(id).or_insert_with(|| (uid, peer::Peer::start(ip, self.packets.subscribe())));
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
	pub(super) fn cmd_live(&mut self, con: &mut Connection, reply: ReplyTo, from: ClientId, args: &str) {
		let l = self.lang();
		let msg = if !self.cfg.video.enabled {
			tr!(l, en: "Video is disabled in config.toml.", fr: "La vidéo est désactivée dans config.toml.")
		} else if !con.get_tsproto_client().is_ok_and(|c| c.stream_p2p) {
			tr!(l, en: "This server does not support TS6 screen sharing.", fr: "Ce serveur ne prend pas en charge le partage vidéo TS6.")
		} else if self.player.is_blind() || self.blind_brief().is_some() {
			tr!(l, en: "Wait for the blind test to finish.", fr: "Attends la fin du blind test.")
		} else if self.video.is_some() {
			tr!(l, en: "A stream is already running.", fr: "Un live est déjà en cours.")
		} else if let Some(source) = media::source(args) {
			let Ok(state) = con.get_state() else { return };
			let Some(me) = state.clients.get(&state.own_client) else { return };
			if !in_bot_channel(state, from) {
				return;
			}
			let requester = Notify { clid: from.0, uid: client_uid(con, from) };
			self.video = Some(Live::new(source, self.cfg.resolved_tools(), me.channel, requester));
			tr!(l, en: "Preparing the video…", fr: "Préparation de la vidéo…")
		} else {
			tr!(l,
				en: "Provide a YouTube video, Twitch channel or Twitch VOD link.",
				fr: "Indique un lien vidéo YouTube, une chaîne Twitch ou une rediffusion Twitch.",
			)
		};
		self.say(con, reply, msg);
	}

	pub(super) fn stop_live(&mut self, con: &mut Connection) -> bool {
		let Some(v) = self.video.take() else { return false };
		if let Some(id) = &v.id {
			if let Err(e) = wire::send(con, wire::stop(id)) {
				tracing::warn!("Could not stop TS6 stream: {e}");
			}
		}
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
		let msg = if let Err(e) = result {
			tracing::warn!("Video stopped: {e}");
			tr!(self.lang(),
				en: "Stream failed. Check the source, TS6 and bot logs.",
				fr: "Échec du live. Vérifie la source, TS6 et les journaux du bot.",
			)
		} else {
			tr!(self.lang(), en: "Stream ended.", fr: "Live terminé.")
		};
		self.say_private(con, who.clid, who.uid.as_deref(), msg);
	}

	fn poll_live(&mut self, con: &mut Connection) -> Result<bool> {
		let ip = self.cfg.video.advertised_ip;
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
				self.say_private(con, who.clid, who.uid.as_deref(), msg);
			} else if let Some(v) = &mut self.video {
				if !v.event(con, n, ip)? {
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
