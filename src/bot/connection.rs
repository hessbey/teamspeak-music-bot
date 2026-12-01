//! TeamSpeak connection helpers: address, identity, events and subscriptions.

use super::*;

/// If a port is given explicitly (`name:port`), the name is resolved here so that this port
/// is honoured: otherwise the library may prefer the domain's DNS SRV record (`_ts3._udp`) or
/// TSDNS, which may point to another virtual server.
pub(super) async fn effective_address(addr: &str) -> String {
	if let Some((host, port)) = addr.rsplit_once(':') {
		let is_ipv6 = host.contains(':') || host.starts_with('[');
		if let (false, Ok(port)) = (is_ipv6, port.parse::<u16>()) {
			if host.parse::<std::net::Ipv4Addr>().is_err() {
				match tokio::net::lookup_host((host, port)).await {
					Ok(found) => {
						let found: Vec<_> = found.collect();
						if let Some(a) = found.iter().find(|a| a.is_ipv4()).or(found.first()) {
							tracing::info!("{} → {}", addr, a);
							return a.to_string();
						}
					}
					Err(e) => tracing::warn!("Could not resolve {}: {}", host, e),
				}
			}
		}
	}
	addr.to_string()
}

/// UID (base64) of client `id`, if connected.
pub(super) fn client_uid(con: &Connection, id: ClientId) -> Option<String> {
	let state = con.get_state().ok()?;
	state.clients.get(&id)?.uid.as_ref().map(|u| B64.encode(&u.0))
}

/// The recipient of a code has left (or their client id has been reassigned).
pub(super) fn recipient_gone(l: Lang) -> WebError {
	WebError::new(
		axum::http::StatusCode::NOT_FOUND,
		"not_found",
		tr!(l, en: "This person just disconnected.", fr: "Cette personne vient de se déconnecter."),
	)
}

/// TeamSpeak did not confirm that a code was sent in time (or the session was lost).
pub(super) fn private_unconfirmed(l: Lang) -> WebError {
	WebError::new(
		axum::http::StatusCode::SERVICE_UNAVAILABLE,
		"bot_offline",
		tr!(l, en: "The bot could not send the code.", fr: "Le bot n'a pas pu envoyer le code."),
	)
}

/// TeamSpeak rejected a private message.
pub(super) fn send_failed(e: impl std::fmt::Display, l: Lang) -> WebError {
	WebError::new(
		axum::http::StatusCode::BAD_GATEWAY,
		"send_failed",
		tr!(l,
			en: format!("TeamSpeak rejected the message: {}", e),
			fr: format!("TeamSpeak a refusé le message : {}", e),
		),
	)
}

/// Leaves the server and waits (at most `wait`) for the departure to be confirmed. During a
/// (re)connection, there is nobody to notify: the current attempt is simply abandoned.
pub(super) async fn leave(con: &mut Connection, options: DisconnectOptions, wait: Duration) {
	if con.get_state().is_err() {
		return;
	}
	let _ = con.disconnect(options);
	let _ = time::timeout(wait, drain_events(con)).await;
}

/// Reads events until the connection ends or the first error. After an error, tsclientlib
/// must not be polled any more: a connection attempt that ended in a refusal stays in place
/// and reading it again panics.
pub(super) async fn drain_events(con: &mut Connection) {
	let mut events = con.events();
	while let Some(Ok(_)) = events.next().await {}
}

/// See the users of every channel (needed for !join from another channel).
pub(super) fn subscribe_all(con: &mut Connection) {
	if let Err(e) = tsclientlib::messages::c2s::OutChannelSubscribeAllMessage::new().send(con) {
		tracing::warn!("Could not subscribe to channels: {}", e);
	}
}
