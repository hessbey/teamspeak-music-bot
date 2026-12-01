//! Settings routes: bot configuration and dashboard password.

use super::*;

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
	if let Err(e) = edit.check(&current) {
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
			format!("Ton adresse ({}) ne ferait plus partie des réseaux autorisés : tu perdrais l'accès au tableau de bord.", ip),
		);
	}
	match send_to_bot(&st, WebCmd::ApplyConfig(Box::new(edit)), Requester::from(&me), lang_of(&st, &headers)).await {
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

pub(super) fn check_new_password(p: &str) -> Result<(), String> {
	// No strength rules: the owner picks whatever password they want. It just cannot be empty (the
	// dashboard would no longer be protected), and its length is capped for hashing.
	let n = p.chars().count();
	if n == 0 {
		return Err("Le nouveau mot de passe ne peut pas être vide.".into());
	}
	if n > 256 || p.chars().any(char::is_control) {
		return Err("Nouveau mot de passe invalide.".into());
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
	if st.password_locked {
		return json_err(
			StatusCode::BAD_REQUEST,
			"Le mot de passe est imposé par config.toml ou DASHBOARD_PASSWORD : change-le là-bas.",
		);
	}
	let ip = visitor_ip(&st, addr.ip(), &headers);
	let key = limit_key(ip);
	if let Some(left) = lockout_remaining(&st.failures, key) {
		return lockout_response(left);
	}
	if let Err(e) = check_new_password(&body.new) {
		return json_err(StatusCode::BAD_REQUEST, e);
	}
	if let Err(left) = reserve_attempt(&st.failures, key) {
		return lockout_response(left);
	}
	if !password_matches(&st, &body.current).await {
		record_failure(&st.failures, key, "wrong password").await;
		return json_err(StatusCode::BAD_REQUEST, "Mot de passe actuel incorrect.");
	}
	clear_failures(&st.failures, key);
	if body.new == body.current {
		return json_err(StatusCode::BAD_REQUEST, "Le nouveau mot de passe est identique à l'actuel.");
	}
	let new = body.new.clone();
	let Ok(hash) = tokio::task::spawn_blocking(move || auth::hash_password(&new)).await else {
		return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne.");
	};
	if let Err(e) = send_to_bot(&st, WebCmd::SetPasswordHash(hash.clone()), Requester::from(&me), lang_of(&st, &headers)).await {
		return web_err(e);
	}
	let _ = std::fs::remove_file(&st.initial_file);
	// Other devices logged in with the password will have to log in again; TeamSpeak sessions do
	// not depend on the password and stay open.
	let mine = session_token(&headers);
	st.sessions.lock().close_other_passwords(mine.as_deref());
	tracing::info!("Dashboard: password changed from {}", ip);
	json_ok("Mot de passe modifié. Les autres appareils devront se reconnecter.")
}
