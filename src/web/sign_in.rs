//! Sign-in routes: dashboard password, TeamSpeak code login and logout.

use super::*;

#[derive(Deserialize)]
pub(super) struct LoginBody {
	pub(super) password: String,
}

pub(super) async fn login(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	JsonBody(body): JsonBody<LoginBody>,
) -> Response {
	let l = lang_of(&st, &headers);
	let ip = visitor_ip(&st, addr.ip(), &headers);
	let key = limit_key(ip);
	if let Err(left) = reserve_attempt(&st.failures, key) {
		return lockout_response(left, l);
	}

	if !password_matches(&st, &body.password).await {
		record_failure(&st.failures, key, "wrong password").await;
		return json_err(StatusCode::UNAUTHORIZED, tr!(l, en: "Wrong password.", fr: "Mot de passe incorrect."));
	}

	clear_failures(&st.failures, key);
	match start_session(&st, &headers, SessionKind::Password, l) {
		Ok(res) => {
			tracing::info!("Dashboard: login from {}", ip);
			res
		}
		Err(e) => web_err(e),
	}
}

/// Opens a session (caps included) and answers "Logged in." with its cookie (texts in language `l`).
fn start_session(st: &AppState, headers: &HeaderMap, kind: SessionKind, l: Lang) -> Result<Response, WebError> {
	let token = auth::random_token();
	let ttl = Duration::from_secs(st.cfg.read().unwrap().dashboard.session_hours * 3600);
	st.sessions.lock().open(token.clone(), kind, ttl, Instant::now(), l)?;
	let cookie =
		format!("{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}", COOKIE, token, ttl.as_secs(), secure_flag(headers));
	let mut res = json_ok(tr!(l, en: "Logged in.", fr: "Connecté."));
	res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).unwrap());
	Ok(res)
}

pub(super) async fn logout(State(st): State<St>, headers: HeaderMap) -> Response {
	if let Some(tok) = session_token(&headers) {
		st.sessions.lock().remove(&tok);
	}
	let mut res = json_ok(tr!(lang_of(&st, &headers), en: "Logged out.", fr: "Déconnecté."));
	let cookie = format!("{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{}", COOKIE, secure_flag(&headers));
	res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).unwrap());
	res
}

/// Delay imposed after a wrong code (once the failure has been counted).
const BAD_CODE_DELAY: Duration = Duration::from_millis(600);

/// Request refused by a limit: 429 with the delay before retrying.
pub(super) fn refused(r: Refusal) -> Response {
	json_err_retry(StatusCode::TOO_MANY_REQUESTS, r.code, r.message, r.retry_in)
}

pub(super) fn invalid(msg: &str) -> Response {
	json_err_code(StatusCode::BAD_REQUEST, "invalid", msg)
}

fn command_prefix(st: &AppState) -> String {
	st.cfg.read().unwrap().bot.command_prefix.clone()
}

/// Language of the bot, for the private messages it sends on TeamSpeak.
fn bot_lang(st: &AppState) -> Lang {
	st.cfg.read().unwrap().lang()
}

fn msg_enter_nickname_max(l: Lang) -> &'static str {
	tr!(l,
		en: "Enter your TeamSpeak nickname (64 characters at most).",
		fr: "Indique ton pseudo TeamSpeak (64 caractères au plus).",
	)
}

/// TeamSpeak nickname received from the browser: 1 to 64 characters.
fn valid_name(name: &str) -> Option<&str> {
	let name = name.trim();
	(1..=64).contains(&name.chars().count()).then_some(name)
}

#[derive(Serialize)]
struct LoginInfo {
	ts_login: bool,
	reason: Option<&'static str>,
	bot_name: String,
	/// Christmas theme: the login screen shows it too (purely cosmetic setting).
	#[serde(rename = "noel")]
	christmas: bool,
	/// Bot language: the dashboard default for visitors who have not picked one.
	lang: Lang,
}

/// Is TeamSpeak login possible right now? (login page)
pub(super) async fn login_info(State(st): State<St>, ReqLang(l): ReqLang) -> Response {
	let (connected, bot_name) = {
		let snap = st.snapshot.read().unwrap();
		(snap.connected, snap.bot_name.clone())
	};
	let (configured, nickname, christmas, lang) = {
		let cfg = st.cfg.read().unwrap();
		(cfg.is_configured(), cfg.server.nickname.clone(), cfg.ui.christmas, cfg.lang())
	};
	let reason = if !configured {
		Some(tr!(l, en: "The TeamSpeak server is not set up yet.", fr: "Le serveur TeamSpeak n'est pas encore configuré."))
	} else if !connected {
		Some(tr!(l, en: "The bot is not connected to TeamSpeak.", fr: "Le bot n'est pas connecté à TeamSpeak."))
	} else {
		None
	};
	let bot_name = if bot_name.is_empty() { nickname } else { bot_name };
	Json(LoginInfo { ts_login: reason.is_none(), reason, bot_name, christmas, lang }).into_response()
}

#[derive(Deserialize)]
pub(super) struct NamesQuery {
	#[serde(default)]
	pub(super) q: String,
}

/// Autocompletion of connected nicknames (nicknames only: no UID, no channel).
pub(super) async fn login_names(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	query: Result<Query<NamesQuery>, QueryRejection>,
) -> Response {
	let key = limit_key(visitor_ip(&st, addr.ip(), &headers));
	let now = Instant::now();
	if !st.login.lock().allow_names(key, now) {
		let msg = tr!(lang_of(&st, &headers),
			en: "Too many requests: try again in a moment.",
			fr: "Trop de requêtes : réessaie dans un instant.",
		);
		return json_err_retry(StatusCode::TOO_MANY_REQUESTS, "rate_limited", msg, 1);
	}
	let q = query.map(|Query(q)| q.q).unwrap_or_default();
	let configured = st.cfg.read().unwrap().is_configured();
	let view = presence_view(&st);
	let available = configured && view.reliable(now);
	let names = if available { login::search_names(&view.clients, &q) } else { Vec::new() };
	Json(serde_json::json!({ "available": available, "names": names })).into_response()
}

#[derive(Deserialize)]
pub(super) struct CodeBody {
	pub(super) name: String,
}

/// Sends a login code as a private message to the person with this nickname.
pub(super) async fn login_code(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	body: Result<JsonBody<CodeBody>, JsonRejection>,
) -> Response {
	let l = lang_of(&st, &headers);
	let ip = visitor_ip(&st, addr.ip(), &headers);
	let key = limit_key(ip);
	let Ok(JsonBody(body)) = body else {
		return invalid(tr!(l, en: "Enter your TeamSpeak nickname.", fr: "Indique ton pseudo TeamSpeak."));
	};
	let Some(name) = valid_name(&body.name) else { return invalid(msg_enter_nickname_max(l)) };
	let now = Instant::now();
	// Per-address limits first; the request counts even if the nickname is not found.
	let begun = st.login.lock().begin_request(key, now, l);
	if let Err(r) = begun {
		return refused(r);
	}
	let view = presence_view(&st);
	if !view.reliable(now) {
		return json_err_code(
			StatusCode::SERVICE_UNAVAILABLE,
			"bot_offline",
			tr!(l,
				en: "The bot is not connected to TeamSpeak: log in with the administrator password.",
				fr: "Le bot n'est pas connecté à TeamSpeak : connecte-toi avec le mot de passe administrateur.",
			),
		);
	}
	let Some(client) = login::find_client(&view.clients, name).cloned() else {
		let msg = tr!(l,
			en: "Nobody on the TeamSpeak server has this nickname.",
			fr: "Personne ne porte ce pseudo sur le serveur TeamSpeak.",
		);
		return json_err_code(StatusCode::NOT_FOUND, "not_found", msg);
	};
	let prefix = command_prefix(&st);
	let issued = st.login.lock().issue_web(&client.uid, &client.name, key, now, &prefix, l);
	let issued = match issued {
		Ok(i) => i,
		Err(r) => return refused(r),
	};
	// Read on TeamSpeak: in the bot language.
	let address = crate::text::escape(&ip.to_string());
	let text = tr!(bot_lang(&st),
		en: format!(
			"[b]Dashboard login code: {}[/b]\n\
			 Valid for 5 minutes, for a single login. Requested from the address {}.\n\
			 Do not share it with anyone. If you did not ask for it, ignore this message.",
			issued.code, address
		),
		fr: format!(
			"[b]Code de connexion au tableau de bord : {}[/b]\n\
			 Valable 5 minutes, pour une seule connexion. Demandé depuis l'adresse {}.\n\
			 Ne le communique à personne. Si tu n'as rien demandé, ignore ce message.",
			issued.code, address
		),
	);
	let cmd = WebCmd::SendPrivate { clid: client.clid, uid: client.uid.clone(), text };
	if let Err(e) = send_to_bot(&st, cmd, Requester::dashboard(), l).await {
		st.login.lock().cancel(&issued.id);
		return web_err(e);
	}
	tracing::info!("Dashboard: login code sent to '{}' (requested from {})", client.name, ip);
	Json(serde_json::json!({
		"ok": true,
		"challenge": issued.id,
		"name": client.name,
		"expires_in": login::CODE_TTL.as_secs(),
		"resend_in": login::RESEND_AFTER.as_secs(),
		"message": tr!(l,
			en: format!("Code sent as a private message to \"{}\" in TeamSpeak.", client.name),
			fr: format!("Code envoyé en message privé à « {} » dans TeamSpeak.", client.name),
		),
	}))
	.into_response()
}

#[derive(Deserialize)]
pub(super) struct VerifyBody {
	#[serde(default)]
	pub(super) challenge: Option<String>,
	#[serde(default)]
	pub(super) name: Option<String>,
	pub(super) code: String,
}

/// Privately notifies the person concerned (lock triggered, `!login` code cancelled), in the bot
/// language.
fn send_alert(st: &AppState, alert: login::Alert, ip: IpAddr) {
	let p = command_prefix(st);
	let l = bot_lang(st);
	let (uid, text) = match alert {
		login::Alert::UidLocked { uid, lock } => {
			tracing::warn!(
				"Dashboard: code login locked for {} for one person (too many wrong codes, last address: {})",
				login::lock_text(lock),
				ip
			);
			let address = crate::text::escape(&ip.to_string());
			let text = tr!(l,
				en: format!(
					"[color=orange]Someone typed several wrong codes to log in to the dashboard as you[/color] \
					 (last address: {}). Logging in with a code from the dashboard is blocked for you for {}; \
					 send {}login to get a code directly.",
					address,
					login::lock_text(lock),
					p
				),
				fr: format!(
					"[color=orange]Quelqu'un a tapé plusieurs codes faux pour se connecter au tableau de bord à ta place[/color] \
					 (dernière adresse : {}). La connexion par code depuis le site est bloquée {} pour toi ; tape {}connexion \
					 pour recevoir un code directement.",
					address,
					login::lock_text(lock),
					p
				),
			);
			(uid, text)
		}
		login::Alert::TsCancelled { uid } => {
			let text = tr!(l,
				en: format!("Your {p}login code was cancelled after 3 wrong attempts. Send {p}login to get another one."),
				fr: format!("Ton code {p}connexion a été annulé après 3 essais faux. Tape {p}connexion pour en recevoir un autre."),
			);
			(uid, text)
		}
	};
	let _ = st.bot.send(Internal::TellUid { uid, text });
}

/// Validates a code (web challenge by its identifier, or `!login` challenge by nickname) and
/// opens a TeamSpeak session.
pub(super) async fn login_verify(
	State(st): State<St>,
	ConnectInfo(addr): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	body: Result<JsonBody<VerifyBody>, JsonRejection>,
) -> Response {
	let l = lang_of(&st, &headers);
	// Held until the end, including the delay after a wrong code.
	let Ok(_slot) = st.code_slots.acquire().await else { return web_err(WebError::bot_unreachable(l)) };
	let ip = visitor_ip(&st, addr.ip(), &headers);
	let key = limit_key(ip);
	let Ok(JsonBody(body)) = body else { return invalid(msg_invalid_request(l)) };
	let Some(code) = login::parse_code(&body.code) else {
		return invalid(tr!(l, en: "The code has 6 digits.", fr: "Le code comporte 6 chiffres."));
	};
	// Nickname → UID using a copy of the clients, taken before the verification.
	enum Wanted {
		Id(String),
		Uid(Option<String>),
	}
	let wanted = match (body.challenge.as_deref(), body.name.as_deref()) {
		(Some(id), _) if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) => Wanted::Id(id.to_ascii_lowercase()),
		(None, Some(name)) => match valid_name(name) {
			Some(name) => Wanted::Uid(login::find_client(&presence_view(&st).clients, name).map(|c| c.uid.clone())),
			None => return invalid(msg_enter_nickname_max(l)),
		},
		_ => return invalid(msg_invalid_request(l)),
	};
	let target = match &wanted {
		Wanted::Id(id) => Target::Id(id),
		Wanted::Uid(uid) => Target::Uid(uid.as_deref()),
	};
	let verdict = st.login.lock().verify(target, &code, key, Instant::now());
	match verdict {
		Verdict::LockedOut(left) => refused(login::locked_out(left, l)),
		Verdict::Busy => refused(login::busy(l)),
		Verdict::UidLocked(left) => refused(login::uid_locked(left, &command_prefix(&st), l)),
		Verdict::Expired => json_err_code(
			StatusCode::GONE,
			"expired",
			tr!(l, en: "Code expired: ask for a new code.", fr: "Code expiré : demande un nouveau code."),
		),
		Verdict::Wrong { left, failures, alert } => {
			tracing::warn!("Dashboard: wrong TeamSpeak code from {} ({} attempt(s))", key, failures);
			if let Some(a) = alert {
				send_alert(&st, a, ip);
			}
			tokio::time::sleep(BAD_CODE_DELAY).await;
			let msg = wrong_code(left, l);
			json_err_code(StatusCode::BAD_REQUEST, "bad_code", msg)
		}
		Verdict::Right { uid, name } => {
			let now = Instant::now();
			let current = match access::presence(&uid, &presence_view(&st), now) {
				access::Presence::Present { name, .. } => name,
				_ => {
					tracing::info!("Dashboard: '{}' is no longer on the TeamSpeak server, login refused", name);
					let msg = tr!(l,
						en: "You are no longer connected to the TeamSpeak server.",
						fr: "Tu n'es plus connecté au serveur TeamSpeak.",
					);
					return json_err_code(StatusCode::FORBIDDEN, "ts_absent", msg);
				}
			};
			st.login.lock().clear_failures(key);
			match start_session(&st, &headers, SessionKind::Ts { uid, name: current.clone() }, l) {
				Ok(res) => {
					tracing::info!("Dashboard: TeamSpeak login of '{}' from {}", current, ip);
					res
				}
				Err(e) => web_err(e),
			}
		}
	}
}

/// Answer to a wrong code, with the attempts left on that code.
pub(super) fn wrong_code(left: u8, l: Lang) -> String {
	match left {
		0 => tr!(l, en: "Wrong code: ask for a new code.", fr: "Code incorrect : demande un nouveau code.").to_string(),
		n => tr!(l,
			en: format!("Wrong code ({} {} left).", n, l.plural(u64::from(n), "attempt", "attempts")),
			fr: match n {
				1 => "Code incorrect (1 essai restant).".to_string(),
				n => format!("Code incorrect ({} essais restants).", n),
			},
		),
	}
}
