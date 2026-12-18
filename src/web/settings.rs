//! Settings routes: bot configuration and dashboard password.

use super::*;

pub(super) async fn video_get(State(st): State<St>, headers: HeaderMap) -> Response {
	if let Err(e) = require(&st, &headers, Op::ConfigGet) {
		return web_err(e);
	}
	Json(st.cfg.read().unwrap().video.clone()).into_response()
}

pub(super) async fn video_post(
	State(st): State<St>,
	headers: HeaderMap,
	JsonBody(cfg): JsonBody<crate::config::VideoConfig>,
) -> Response {
	let me = match require(&st, &headers, Op::ConfigPost) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	match send_to_bot(&st, WebCmd::VideoSettings(cfg), Requester::from(&me), me.lang).await {
		Ok(msg) => json_ok(msg),
		Err(e) => web_err(e),
	}
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum VideoControl {
	Start { url: String },
	Stop { session: Option<String> },
	Pause { session: String },
	Resume { session: String },
	Seek { session: String, position_ms: u64 },
	Jump { session: String, delta_ms: i64 },
}

pub(super) async fn video_control(
	State(st): State<St>,
	headers: HeaderMap,
	JsonBody(action): JsonBody<VideoControl>,
) -> Response {
	let me = match require(&st, &headers, Op::Play) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let playback = |session, action| WebCmd::VideoControl { session, action };
	let cmd = match action {
		VideoControl::Start { url } => WebCmd::VideoStart(url),
		VideoControl::Stop { session } => playback(session, VideoAction::Stop),
		VideoControl::Pause { session } => playback(Some(session), VideoAction::Pause),
		VideoControl::Resume { session } => playback(Some(session), VideoAction::Resume),
		VideoControl::Seek { session, position_ms } => playback(Some(session), VideoAction::Seek(position_ms)),
		VideoControl::Jump { session, delta_ms } => playback(Some(session), VideoAction::Jump(delta_ms)),
	};
	match send_to_bot(&st, cmd, Requester::from(&me), me.lang).await {
		Ok(msg) => json_ok(msg),
		Err(e) => web_err(e),
	}
}

pub(super) async fn config_get(State(st): State<St>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Response {
	if let Err(e) = require(&st, &headers, Op::ConfigGet) {
		return web_err(e);
	}
	let cfg = st.cfg.read().unwrap().clone();
	let initial = !st.password_locked && st.initial_file.exists();
	let ip = client_ip(addr.ip(), &headers, &parse_nets(&cfg.dashboard.trusted_proxies));
	Json(crate::panel_config::view(&cfg, st.password_locked, initial, ip.to_string())).into_response()
}

pub(super) async fn config_post(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	JsonBody(edit): JsonBody<crate::panel_config::ConfigEdit>,
) -> Response {
	let me = match require(&st, &headers, Op::ConfigPost) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let current = st.cfg.read().unwrap().clone();
	if let Err(e) = edit.check(&current, me.lang) {
		return json_err(StatusCode::BAD_REQUEST, e);
	}
	// An administrator logged in through TeamSpeak cannot remove themselves from the list by mistake
	// (the bot checks again).
	if let Some(uid) = me.uid() {
		if let Err(e) = access::check_keeps_self(uid, &edit.bot.admins, me.lang) {
			return web_err(e);
		}
	}
	// Prevents locking oneself out of the dashboard: the address is evaluated the way the filter
	// will see it once the new settings apply (trusted proxies included).
	let trusted = parse_nets(edit.dashboard.trusted_proxies.as_ref().unwrap_or(&current.dashboard.trusted_proxies));
	let ip = client_ip(addr.ip(), &headers, &trusted);
	let nets = parse_nets(&edit.dashboard.allowed_networks);
	if !nets.iter().any(|n| n.contains(&ip)) {
		return json_err(
			StatusCode::BAD_REQUEST,
			tr!(me.lang,
				en: format!("Your address ({}) would no longer be in the allowed networks: you would lose access to the dashboard.", ip),
				fr: format!("Ton adresse ({}) ne ferait plus partie des réseaux autorisés : tu perdrais l'accès au tableau de bord.", ip),
			),
		);
	}
	match send_to_bot(&st, WebCmd::ApplyConfig(Box::new(edit)), Requester::from(&me), me.lang).await {
		Ok(msg) => {
			tracing::info!("Dashboard: settings changed by '{}' from {}", me.name, ip);
			json_ok(msg)
		}
		Err(e) => web_err(e),
	}
}

#[derive(Deserialize)]
pub(super) struct PasswordBody {
	pub(super) current: String,
	pub(super) new: String,
}

pub(super) fn check_new_password(p: &str, l: Lang) -> Result<(), &'static str> {
	// No strength rules: the owner picks whatever password they want. It just cannot be empty (the
	// dashboard would no longer be protected), and its length is capped for hashing.
	let n = p.chars().count();
	if n == 0 {
		return Err(tr!(l, en: "The new password cannot be empty.", fr: "Le nouveau mot de passe ne peut pas être vide."));
	}
	if n > 256 || p.chars().any(char::is_control) {
		return Err(tr!(l, en: "Invalid new password.", fr: "Nouveau mot de passe invalide."));
	}
	Ok(())
}

pub(super) async fn password_post(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	JsonBody(body): JsonBody<PasswordBody>,
) -> Response {
	let me = match require(&st, &headers, Op::Password) {
		Ok(c) => c,
		Err(e) => return web_err(e),
	};
	let l = me.lang;
	if st.password_locked {
		return json_err(
			StatusCode::BAD_REQUEST,
			tr!(l,
				en: "The password is set by config.toml or DASHBOARD_PASSWORD: change it there.",
				fr: "Le mot de passe est imposé par config.toml ou DASHBOARD_PASSWORD : change-le là-bas.",
			),
		);
	}
	let ip = visitor_ip(&st, addr.ip(), &headers);
	let key = limit_key(ip);
	if let Some(left) = lockout_remaining(&st.failures, key) {
		return lockout_response(left, l);
	}
	if let Err(e) = check_new_password(&body.new, l) {
		return json_err(StatusCode::BAD_REQUEST, e);
	}
	if let Err(left) = reserve_attempt(&st.failures, key) {
		return lockout_response(left, l);
	}
	if !password_matches(&st, &body.current).await {
		record_failure(&st.failures, key, "wrong password").await;
		return json_err(StatusCode::BAD_REQUEST, tr!(l, en: "Wrong current password.", fr: "Mot de passe actuel incorrect."));
	}
	clear_failures(&st.failures, key);
	if body.new == body.current {
		return json_err(
			StatusCode::BAD_REQUEST,
			tr!(l,
				en: "The new password is the same as the current one.",
				fr: "Le nouveau mot de passe est identique à l'actuel.",
			),
		);
	}
	let new = body.new.clone();
	let Ok(hash) = tokio::task::spawn_blocking(move || auth::hash_password(&new)).await else {
		return json_err(StatusCode::INTERNAL_SERVER_ERROR, msg_internal_error(l));
	};
	if let Err(e) = send_to_bot(&st, WebCmd::SetPasswordHash(hash.clone()), Requester::from(&me), l).await {
		return web_err(e);
	}
	let _ = std::fs::remove_file(&st.initial_file);
	// Other devices logged in with the password will have to log in again; TeamSpeak sessions do
	// not depend on the password and stay open.
	let mine = session_token(&headers);
	st.sessions.lock().close_other_passwords(mine.as_deref());
	tracing::info!("Dashboard: password changed from {}", ip);
	json_ok(tr!(l,
		en: "Password changed. Other devices will have to log in again.",
		fr: "Mot de passe modifié. Les autres appareils devront se reconnecter.",
	))
}
