//! Protections shared by every route: security headers, network and origin checks, sessions
//! and permissions.

use super::*;

pub(super) async fn security_headers(req: Request, next: Next) -> Response {
	let mut res = next.run(req).await;
	let h = res.headers_mut();
	let set = |h: &mut HeaderMap, k: header::HeaderName, v: &'static str| {
		h.insert(k, HeaderValue::from_static(v));
	};
	set(
		h,
		header::CONTENT_SECURITY_POLICY,
		"default-src 'none'; script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline'; \
		 img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; \
		 form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
	);
	set(h, header::X_FRAME_OPTIONS, "DENY");
	set(h, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
	set(h, header::REFERRER_POLICY, "no-referrer");
	if !h.contains_key(header::CACHE_CONTROL) {
		set(h, header::CACHE_CONTROL, "no-store");
	}
	set(h, header::HeaderName::from_static("permissions-policy"), "camera=(), microphone=(), geolocation=()");
	set(h, header::HeaderName::from_static("cross-origin-opener-policy"), "same-origin");
	res
}

/// IP address filter, plus refusal of requests sent from another site.
pub(super) async fn guard(State(st): State<St>, req: Request, next: Next) -> Response {
	let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
	// Networks are read from the current configuration (never from a copy that could drift).
	let (networks, trusted) = {
		let cfg = st.cfg.read().unwrap();
		(parse_nets(&cfg.dashboard.allowed_networks), parse_nets(&cfg.dashboard.trusted_proxies))
	};
	// Behind a trusted proxy, the visitor's address is the one being filtered.
	let ip = peer.map(|p| client_ip(p, req.headers(), &trusted));
	let allowed = ip.is_some_and(|ip| networks.iter().any(|n| n.contains(&ip)));
	let l = lang_of(&st, req.headers());
	if !allowed {
		tracing::warn!("Dashboard: access denied for {:?} (outside dashboard.allowed_networks)", ip);
		let msg = tr!(l,
			en: "Access denied from this address (see dashboard.allowed_networks).",
			fr: "Accès refusé depuis cette adresse (voir dashboard.allowed_networks).",
		);
		return (StatusCode::FORBIDDEN, msg).into_response();
	}
	if req.method() != Method::GET && req.method() != Method::HEAD {
		let h = req.headers();
		if h.get("sec-fetch-site").and_then(|v| v.to_str().ok()) == Some("cross-site") {
			return (StatusCode::FORBIDDEN, tr!(l, en: "Request refused.", fr: "Requête refusée.")).into_response();
		}
		if let Some(origin) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
			let origin_host = origin.split("://").nth(1).unwrap_or("");
			let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
			if origin_host.is_empty() || !origin_host.eq_ignore_ascii_case(host) {
				let msg = tr!(l,
					en: "Request refused (different origin).",
					fr: "Requête refusée (origine différente).",
				);
				return (StatusCode::FORBIDDEN, msg).into_response();
			}
		}
	}
	next.run(req).await
}

pub(super) fn session_token(headers: &HeaderMap) -> Option<String> {
	headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| {
		let (k, v) = c.trim().split_once('=')?;
		(k == COOKIE && v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| v.to_string())
	})
}

/// Copy of what the Snapshot knows about clients (the lock is released right away).
pub(super) fn presence_view(st: &AppState) -> PresenceView {
	PresenceView::of(&st.snapshot.read().unwrap())
}

/// Name of the channel the bot is in (for refusal messages).
fn bot_channel_name(st: &AppState) -> String {
	let snap = st.snapshot.read().unwrap();
	snap.channels.iter().find(|c| c.id == snap.channel_id).map(|c| c.name.clone()).unwrap_or_default()
}

/// Applies the presence rules to every TeamSpeak session and removes expired sessions. The two
/// locks are taken one after the other, never together.
pub(super) fn sweep_sessions(st: &AppState) {
	let view = presence_view(st);
	st.sessions.lock().sweep(&view, Instant::now());
}

/// Closed session (left the TeamSpeak server...): 401 with the reason, in language `l`.
fn session_ended(why: access::Ended, l: Lang) -> WebError {
	WebError::new(StatusCode::UNAUTHORIZED, why.code(), why.message(l))
}

pub(super) fn auth_required(l: Lang) -> WebError {
	WebError::new(StatusCode::UNAUTHORIZED, "auth_required", tr!(l, en: "Login required.", fr: "Connexion requise."))
}

/// Who is making the request? Missing or expired session: 401 `auth_required`; closed TeamSpeak
/// session: 401 `ts_left`. Presence on the server is re-checked on every request.
pub(super) fn caller(st: &AppState, headers: &HeaderMap) -> Result<Caller, WebError> {
	let l = lang_of(st, headers);
	let Some(tok) = session_token(headers) else { return Err(auth_required(l)) };
	let now = Instant::now();
	let lookup = st.sessions.lock().lookup(&tok, now);
	let mut session = match lookup {
		Lookup::Live(s) => s,
		Lookup::Ended(why) => return Err(session_ended(why, l)),
		Lookup::Missing => return Err(auth_required(l)),
	};
	let view = match session.kind {
		SessionKind::Password => {
			let snap = st.snapshot.read().unwrap();
			PresenceView { connected: snap.connected, channel_id: snap.channel_id, ..Default::default() }
		}
		SessionKind::Ts { .. } => presence_view(st),
	};
	let presence = match &session.kind {
		SessionKind::Ts { uid, .. } => Some(access::presence(uid, &view, now)),
		SessionKind::Password => None,
	};
	if let Some(p) = &presence {
		let observed = st.sessions.lock().observe(&tok, p, now);
		session = match observed {
			Lookup::Live(s) => s,
			Lookup::Ended(why) => return Err(session_ended(why, l)),
			Lookup::Missing => return Err(auth_required(l)),
		};
	}
	let cfg = st.cfg.read().unwrap().clone();
	Ok(Caller::new(&session, presence.as_ref(), &view, &cfg.bot, l))
}

/// `caller()`, then a check of the right required by the route (fast answer: the bot re-checks).
pub(super) fn require(st: &AppState, headers: &HeaderMap, op: Op) -> Result<Caller, WebError> {
	let c = caller(st, headers)?;
	let need = op.need();
	let channel = if matches!(need, access::Need::Control | access::Need::AdminControl) && !c.is_owner() {
		bot_channel_name(st)
	} else {
		String::new()
	};
	c.check(need, &channel)?;
	Ok(c)
}

pub(super) fn secure_flag(headers: &HeaderMap) -> &'static str {
	let https = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("https"));
	if https {
		"; Secure"
	} else {
		""
	}
}
