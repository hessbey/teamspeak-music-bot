//! Experimental TS6 screen sharing protocol. See HoneyBBQ/teamspeak-go, docs/streams.md.
use super::peer::Signal;
use anyhow::{ensure, Result};
use tsclientlib::{ClientId, Connection};
use tsproto_packets::{
	commands::{CommandItem, CommandParser},
	packets::{Direction, Flags, OutCommand, OutPacket, PacketType},
};

pub(super) struct Notice {
	pub id: String,
	pub kind: Kind,
}

pub(super) enum Kind {
	Started(ClientId),
	Stopped,
	Join(ClientId),
	Leave(ClientId),
	Signal(ClientId, Signal),
}

pub(super) fn parse(data: &[u8]) -> Option<Notice> {
	let (name, items) = CommandParser::new(data);
	let (mut id, mut client, mut json, mut remove) = (None, None, None, false);
	for item in items {
		let CommandItem::Argument(arg) = item else { return None };
		match arg.name() {
			b"id" => id = Some(arg.value().get_str().ok()?.into_owned()),
			b"clid" => client = Some(ClientId(arg.value().get_str().ok()?.parse().ok()?)),
			b"json" => json = Some(arg.value().get()),
			b"is_remove" => remove = arg.value().get_raw() == b"1",
			_ => {}
		}
	}
	let id = id.filter(|s| !s.is_empty() && s.len() <= 128)?;
	let kind = match name {
		b"notifystreamstarted" => Kind::Started(client?),
		b"notifystreamstopped" => Kind::Stopped,
		b"notifyjoinstreamrequest" if !remove => Kind::Join(client?),
		b"notifyjoinstreamrequest" | b"notifystreamclientleft" => Kind::Leave(client?),
		b"notifystreamsignaling" => {
			let msg: serde_json::Value = serde_json::from_slice(&json?).ok()?;
			let args = &msg["args"];
			let signal = match msg["cmd"].as_str()? {
				"answer" => Signal::Answer(args["answer"].as_str()?.into()),
				"iceCandidate" => Signal::Ice(webrtc::ice_transport::ice_candidate::RTCIceCandidateInit {
					candidate: args["sdp"].as_str()?.into(),
					sdp_mid: args["mid"].as_str().map(String::from),
					sdp_mline_index: args["mLine"].as_u64().and_then(|n| n.try_into().ok()),
					username_fragment: None,
				}),
				_ => return None,
			};
			Kind::Signal(client?, signal)
		}
		_ => return None,
	};
	Some(Notice { id, kind })
}

pub(super) fn command(name: &str, fields: &[(&str, &str)]) -> OutPacket {
	let mut cmd = OutCommand::new(Direction::C2S, Flags::empty(), PacketType::Command, name);
	for (key, val) in fields {
		cmd.write_arg(key, val);
	}
	cmd.into_packet()
}

pub(super) fn setup(name: &str, cfg: &crate::config::VideoConfig) -> OutPacket {
	command(
		"setupstream",
		&[
			("name", name),
			("type", "2"),
			("bitrate", &(cfg.target() * 1000).to_string()),
			("accessibility", "1"),
			("mode", "1"),
			("viewer_limit", &cfg.max_viewers.to_string()),
			("audio", "1"),
		],
	)
}
pub(super) fn stop(id: &str) -> OutPacket {
	command("stopstream", &[("id", id), ("reason", "0")])
}
pub(super) fn respond(id: &str, client: ClientId, offer: Option<&str>) -> OutPacket {
	// OutCommand elides '=' on empty values. TS6 requires an explicit empty offer on rejection.
	let mut packet = command(
		"respondjoinstreamrequest",
		&[
			("id", id),
			("clid", &client.0.to_string()),
			("msg", "live"),
			("decision", if offer.is_some() { "1" } else { "0" }),
			("offer", offer.unwrap_or("")),
		],
	);
	if offer.is_none() {
		packet.data_mut().push(b'=');
	}
	packet
}
pub(super) fn send(con: &mut Connection, packet: OutPacket) -> Result<()> {
	ensure!(packet.content().len() <= 9150, "oversized TS6 stream message");
	con.get_tsproto_client_mut()?.send_packet(packet)?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn signaling() {
		let packet = command(
			"notifystreamsignaling",
			&[("id", "x"), ("clid", "5"), ("json", r#"{"cmd":"answer","args":{"answer":"v=0\r\na=1 test\r\n"}}"#)],
		);
		assert!(
			matches!(parse(packet.content()).unwrap().kind,Kind::Signal(ClientId(5),Signal::Answer(s)) if s=="v=0\r\na=1 test\r\n")
		);
		assert!(matches!(parse(b"notifyjoinstreamrequest id=x clid=5 is_remove=1").unwrap().kind, Kind::Leave(ClientId(5))));
		assert!(parse(b"notifyjoinstreamrequest id=x").is_none());
		assert!(parse(b"notifyjoinstreamrequest id=x clid=1|clid=2").is_none());
		assert!(respond("x", ClientId(7), None).content().ends_with(b"decision=0 offer="));
		assert!(respond("x", ClientId(7), Some("v=0\r\n")).content().ends_with(br"decision=1 offer=v=0\r\n"));
	}
}
