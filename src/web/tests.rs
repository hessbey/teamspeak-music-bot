use super::*;

#[test]
fn cookie_parsing() {
	let tok = "a".repeat(64);
	let mut h = HeaderMap::new();
	h.insert(header::COOKIE, HeaderValue::from_str(&format!("x=1; {}={}; y=2", COOKIE, tok)).unwrap());
	assert_eq!(session_token(&h), Some(tok));
	let mut h = HeaderMap::new();
	h.insert(header::COOKIE, HeaderValue::from_static("tsmb_session=../../etc"));
	assert_eq!(session_token(&h), None);
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
	let mut h = HeaderMap::new();
	for (k, v) in pairs {
		h.append(*k, HeaderValue::from_str(v).unwrap());
	}
	h
}

fn ip(s: &str) -> IpAddr {
	s.parse().unwrap()
}

#[test]
fn visitor_address() {
	let trusted = parse_nets(&["10.0.0.1/32".into(), "10.0.0.2/32".into(), "::1/128".into()]);
	let xff = headers(&[("x-forwarded-for", "203.0.113.7, 198.51.100.9")]);
	// Peer not in the list: headers ignored.
	assert_eq!(client_ip(ip("192.168.1.20"), &xff, &trusted), ip("192.168.1.20"));
	assert_eq!(client_ip(ip("192.168.1.20"), &xff, &[]), ip("192.168.1.20"));
	// Trusted peer: last hop.
	assert_eq!(client_ip(ip("10.0.0.1"), &xff, &trusted), ip("198.51.100.9"));
	// Chain of two trusted proxies: walk back one step.
	let chain = headers(&[("x-forwarded-for", "203.0.113.7, 10.0.0.2")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &chain, &trusted), ip("203.0.113.7"));
	// Several headers: read in order, as a single list.
	let split = headers(&[("x-forwarded-for", "203.0.113.7"), ("x-forwarded-for", "10.0.0.2")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &split, &trusted), ip("203.0.113.7"));
	// Only trusted proxies: the earliest hop.
	let only = headers(&[("x-forwarded-for", "10.0.0.2")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &only, &trusted), ip("10.0.0.2"));
	// Unreadable value: the peer's address.
	let bad = headers(&[("x-forwarded-for", "203.0.113.7, pas-une-adresse")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &bad, &trusted), ip("10.0.0.1"));
	// Ports and brackets accepted, IPv4-mapped addresses reduced to IPv4.
	let port = headers(&[("x-forwarded-for", "[2001:db8::5]:443")]);
	assert_eq!(client_ip(ip("::1"), &port, &trusted), ip("2001:db8::5"));
	let port4 = headers(&[("x-forwarded-for", "198.51.100.9:5678")]);
	assert_eq!(client_ip(ip("::ffff:10.0.0.1"), &port4, &trusted), ip("198.51.100.9"));
	let mapped = headers(&[("x-forwarded-for", "::ffff:198.51.100.9")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &mapped, &trusted), ip("198.51.100.9"));
	// X-Real-IP ignored: without X-Forwarded-For, the peer's address.
	let real = headers(&[("x-real-ip", "198.51.100.42")]);
	assert_eq!(client_ip(ip("10.0.0.1"), &real, &trusted), ip("10.0.0.1"));
	assert_eq!(client_ip(ip("10.0.0.1"), &HeaderMap::new(), &trusted), ip("10.0.0.1"));
	assert_eq!(client_ip(ip("::ffff:192.168.1.20"), &HeaderMap::new(), &[]), ip("192.168.1.20"));
}

#[test]
fn limit_keys() {
	assert_eq!(limit_key(ip("2001:db8:1:2:aaaa::1")), limit_key(ip("2001:db8:1:2:ffff:1:2:3")));
	assert_ne!(limit_key(ip("2001:db8:1:2::1")), limit_key(ip("2001:db8:1:3::1")));
	assert_eq!(limit_key(ip("::ffff:192.168.1.20")), limit_key(ip("192.168.1.20")));
	assert_ne!(limit_key(ip("192.168.1.20")), limit_key(ip("192.168.1.21")));
	assert_eq!(limit_key(ip("192.168.1.20")).to_string(), "192.168.1.20");
	assert_eq!(limit_key(ip("2001:db8:1:2:aaaa::1")).to_string(), "2001:db8:1:2::/64");
}

async fn body_json(res: Response) -> serde_json::Value {
	let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
	serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn error_format() {
	let res = web_err(WebError::not_in_channel("Taverne", Lang::Fr));
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	assert_eq!(
		body_json(res).await,
		serde_json::json!({
			"ok": false, "code": "not_in_channel",
			"error": "Rejoins le canal « Taverne » du bot dans TeamSpeak pour interagir avec la musique.",
		})
	);
	// Ordinary bot error: 400 without a code.
	let res = web_err(WebError::from("Rien à passer."));
	assert_eq!(res.status(), StatusCode::BAD_REQUEST);
	assert_eq!(body_json(res).await, serde_json::json!({ "ok": false, "error": "Rien à passer." }));
	let e: WebError = String::from("x").into();
	assert_eq!((e.status, e.code), (StatusCode::BAD_REQUEST, None));
	let res = web_err(WebError::bot_unreachable(Lang::Fr));
	assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
	assert_eq!(body_json(res).await["code"], "bot_offline");
	for (e, status, code) in [
		(WebError::bot_offline(Lang::Fr), StatusCode::SERVICE_UNAVAILABLE, "bot_offline"),
		(WebError::blindtest_running("Partie en cours."), StatusCode::CONFLICT, "blindtest_running"),
		(WebError::forbidden("Non."), StatusCode::FORBIDDEN, "forbidden"),
	] {
		assert_eq!((e.status, e.code), (status, Some(code)));
	}
	let res = json_err_code(StatusCode::NOT_FOUND, "not_found", "Introuvable.");
	assert_eq!(res.status(), StatusCode::NOT_FOUND);
	assert_eq!(body_json(res).await, serde_json::json!({ "ok": false, "error": "Introuvable.", "code": "not_found" }));
	let res = web_err(auth_required(Lang::Fr));
	assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
	assert_eq!(body_json(res).await["code"], "auth_required");
}

#[tokio::test]
async fn attempts_reserved_before_checking() {
	let table: FailureTable = Mutex::new(HashMap::new());
	let key = limit_key(ip("192.168.1.20"));
	assert!(reserve_attempt(&table, key).is_ok());
	assert_eq!(table.lock().get(&key).map(|e| e.0), Some(1), "attempt counted before the check");
	let mut fut = Box::pin(record_failure(&table, key, "wrong password"));
	assert!(futures::poll!(&mut fut).is_pending(), "the visitor waits after a failure");
	drop(fut);
	assert_eq!(table.lock().get(&key).map(|e| e.0), Some(1), "the failure is not counted twice");
	assert!(locked_out(&table, key).is_none());
	// Attempts still being verified: the limit holds without waiting for their result.
	for _ in 1..MAX_FAILURES {
		assert!(reserve_attempt(&table, key).is_ok());
	}
	let res = lockout_response(reserve_attempt(&table, key).expect_err("essai de trop refusé"), Lang::Fr);
	assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
	let body = body_json(res).await;
	assert_eq!(body["code"], "locked_out");
	assert!(body["retry_in"].as_u64().unwrap() > 14 * 60);
	assert!(locked_out(&table, key).is_some());
	assert_eq!(table.lock().get(&key).map(|e| e.0), Some(MAX_FAILURES), "a refusal does not count");
	// Right password: the counter starts over from zero.
	clear_failures(&table, key);
	assert!(reserve_attempt(&table, key).is_ok());
	clear_failures(&table, key);
	// Table full: an address that is not locked out is forgotten, never a locked-out one.
	{
		let full: FailureTable = Mutex::new(HashMap::new());
		let now = Instant::now();
		for i in 0..MAX_FAILURE_ENTRIES as u32 {
			full.lock().insert(IpKey::V4(i), (if i == 0 { MAX_FAILURES } else { 1 }, now));
		}
		assert!(reserve_attempt(&full, IpKey::V4(u32::MAX)).is_ok());
		let t = full.lock();
		assert_eq!(t.len(), MAX_FAILURE_ENTRIES);
		assert!(t.contains_key(&IpKey::V4(0)), "ongoing lockout kept");
		assert_eq!(t.get(&IpKey::V4(u32::MAX)).map(|e| e.0), Some(1));
	}
	// Another address is not affected; stale entries are pruned.
	assert!(locked_out(&table, limit_key(ip("192.168.1.21"))).is_none());
	if let Some(old) = Instant::now().checked_sub(FAILURE_WINDOW) {
		table.lock().insert(IpKey::V4(1), (MAX_FAILURES, old));
		assert!(locked_out(&table, IpKey::V4(1)).is_none());
		assert!(reserve_attempt(&table, IpKey::V4(1)).is_ok(), "lockout expired");
		assert_eq!(table.lock().get(&IpKey::V4(1)).map(|e| e.0), Some(1));
	}
}

/// Burst of passwords from the same address: only the first `MAX_FAILURES` are checked, and a
/// right password arriving afterwards does not open a session.
#[tokio::test]
async fn parallel_logins_respect_lockout() {
	let (st, _rx) = test_state("burst");
	*st.password.write().unwrap() = auth::hash_password("bon");
	let from = "192.168.1.20:5000";
	let tries = (0..12).map(|i| {
		let password = if i == 8 { "bon".to_string() } else { format!("faux{}", i) };
		login(State(st.clone()), peer(from), fr(), JsonBody(LoginBody { password }))
	});
	let codes: Vec<StatusCode> = futures::future::join_all(tries).await.iter().map(|r| r.status()).collect();
	let count = |c: StatusCode| codes.iter().filter(|s| **s == c).count();
	assert_eq!(count(StatusCode::UNAUTHORIZED), MAX_FAILURES as usize, "{:?}", codes);
	assert_eq!(count(StatusCode::TOO_MANY_REQUESTS), 12 - MAX_FAILURES as usize, "{:?}", codes);
	// Another address logs in normally, and its success clears its counter.
	let other = limit_key(ip("192.168.1.30"));
	assert!(reserve_attempt(&st.failures, other).is_ok());
	let res = login(State(st.clone()), peer("192.168.1.30:5000"), fr(), JsonBody(LoginBody { password: "bon".into() })).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert!(!st.failures.lock().contains_key(&other));
}

#[test]
fn password_rules() {
	assert!(check_new_password("", Lang::Fr).is_err(), "empty rejected");
	assert!(check_new_password("a", Lang::Fr).is_ok(), "no length or complexity rule");
	assert!(check_new_password("1234", Lang::Fr).is_ok());
	assert!(check_new_password(&"x".repeat(257), Lang::Fr).is_err(), "technical limit");
}

/// The settings page moved from /reglages to /settings: the old address redirects.
#[tokio::test]
async fn old_settings_address_redirects() {
	for old in ["/reglages", "/reglages/"] {
		let res = serve(&old.parse().unwrap(), Lang::En);
		assert_eq!(res.status(), StatusCode::PERMANENT_REDIRECT, "{}", old);
		assert_eq!(res.headers()[header::LOCATION], "/settings");
	}
	let res = serve(&"/reglages?x=1".parse().unwrap(), Lang::En);
	assert_eq!(res.headers()[header::LOCATION], "/settings?x=1");
	// Other paths are not touched.
	assert_ne!(serve(&"/reglages/x".parse().unwrap(), Lang::En).status(), StatusCode::PERMANENT_REDIRECT);
}

/// Pages carry the bot language, so the dashboard shows it before the bot answers.
#[tokio::test]
async fn pages_carry_the_bot_language() {
	let page = |path: &'static str, l: Lang| async move {
		let res = serve(&path.parse().unwrap(), l);
		let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
		String::from_utf8(body.to_vec()).unwrap()
	};
	for l in [Lang::En, Lang::Fr] {
		let tag = format!("<html lang=\"{0}\" data-bot-lang=\"{0}\"", l.code());
		for path in ["/", "/settings", "/does-not-exist"] {
			let body = page(path, l).await;
			// The 404 page only exists in a built dashboard.
			if body.contains("<html lang=") {
				assert!(body.contains(&tag), "{} in {}: {}", path, l, &body[..body.len().min(200)]);
			}
		}
	}
	assert_eq!(
		with_bot_lang(b"<!DOCTYPE html><html lang=\"en\"><head>", Lang::Fr),
		b"<!DOCTYPE html><html lang=\"fr\" data-bot-lang=\"fr\"><head>"
	);
	assert_eq!(with_bot_lang(b"body{}", Lang::Fr), b"body{}");
}

/// Language of a request: `Accept-Language` first, the bot language otherwise; every answer of
/// the request uses it.
#[tokio::test]
async fn english_answers() {
	use crate::i18n::tests::assert_english;
	let (st, _rx) = test_state("lang");
	// No header: the bot language (English by default, French once set).
	assert_eq!(lang_of(&st, &HeaderMap::new()), Lang::En);
	let mut c = (**st.cfg.read().unwrap()).clone();
	c.bot.language = Some(Lang::Fr);
	*st.cfg.write().unwrap() = Arc::new(c);
	assert_eq!(lang_of(&st, &HeaderMap::new()), Lang::Fr);
	assert_eq!(lang_of(&st, &headers(&[("accept-language", "en")])), Lang::En);
	assert_eq!(lang_of(&st, &headers(&[("accept-language", "de, fr;q=0.5")])), Lang::Fr);
	// The public login info: reason in the request language, bot language for the default.
	let v = body_json(login_info(State(st.clone()), ReqLang(Lang::En)).await).await;
	assert_eq!(v["reason"], "The TeamSpeak server is not set up yet.");
	assert_eq!(v["lang"], "fr");
	// A representative set of English answers.
	let texts: Vec<String> = vec![
		v["reason"].as_str().unwrap().to_string(),
		WebError::bot_offline(Lang::En).message,
		WebError::bot_unreachable(Lang::En).message,
		WebError::not_in_channel("Tavern", Lang::En).message,
		WebError::track_changed(Lang::En).message,
		WebError::not_seekable(Lang::En).message,
		access::msg_admin_only(Lang::En).into(),
		access::msg_owner_only(Lang::En).into(),
		access::msg_settings_member(Lang::En).into(),
		access::msg_keep_self(Lang::En).into(),
		access::msg_own_channel(Lang::En).into(),
		access::settings_refusal(&crate::config::BotConfig::default(), "uid=", Lang::En).message,
		engine::msg_running(Lang::En).into(),
		engine::msg_import_locked(Lang::En).into(),
		crate::library::msg_import_busy(Lang::En).into(),
		crate::library::edit_refusal(None, Lang::En),
		auth_required(Lang::En).message,
		access::Ended::Left.message(Lang::En).into(),
		access::Ended::Unverifiable.message(Lang::En).into(),
		WebError::channel_empty(Lang::En).message,
		msg_playlist_locked(Lang::En).into(),
		msg_playlist_not_found(Lang::En).into(),
		msg_invalid_request(Lang::En).into(),
		msg_internal_error(Lang::En).into(),
		check_new_password("", Lang::En).unwrap_err().into(),
		check_new_password(&"x".repeat(300), Lang::En).unwrap_err().into(),
		wrong_code(0, Lang::En),
		wrong_code(2, Lang::En),
		login::busy(Lang::En).message,
		login::locked_out(Duration::from_secs(60), Lang::En).message,
		login::uid_locked(Duration::from_secs(60), "!", Lang::En).message,
		login::wait_text(Duration::from_secs(600), Lang::En),
	];
	let mut texts = texts;
	let body = body_json(lockout_response(Duration::from_secs(60), Lang::En)).await;
	assert_eq!(body["error"], "Too many attempts. Try again in 2 minutes.");
	texts.push(body["error"].as_str().unwrap().into());
	for t in &texts {
		assert_english(t);
	}
	assert_eq!(
		body_json(lockout_response(Duration::from_secs(60), Lang::Fr)).await["error"],
		"Trop d'essais. Réessaie dans 2 minute(s)."
	);

	// Through the routes: a password session asking in English, then in French.
	let tok = "f".repeat(64);
	open(&st, &tok, SessionKind::Password);
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, tok)), ("accept-language", "en-US,en;q=0.9")]);
	st.people.observe([("u-seen", "Passant")], 1);
	let res = stats_reset(State(st.clone()), en.clone()).await;
	assert_eq!(body_json(res).await["message"], "Statistics reset (a copy of the old history is kept).");
	assert!(st.people.current_name("u-seen").is_none(), "the nicknames seen go with the history");
	let res = stats_reset(State(st.clone()), cookie(&tok)).await;
	assert_eq!(body_json(res).await["message"], "Statistiques remises à zéro (une copie de l'ancien historique est gardée).");
	let missing = || axum::extract::Path("ffffffffffff".to_string());
	assert_eq!(body_json(playlist_get(State(st.clone()), en.clone(), missing()).await).await["error"], "Playlist not found.");
	assert_eq!(body_json(playlist_get(State(st.clone()), cookie(&tok), missing()).await).await["error"], "Playlist introuvable.");
	let body = JsonBody(ImportBody { urls: vec![], name: None });
	let v = body_json(playlists_import(State(st.clone()), en.clone(), body).await).await;
	assert_eq!(v["error"], "Paste at least one playlist link.");
	let start =
		|| JsonBody(serde_json::from_value::<BlindStartBody>(serde_json::json!({ "playlists": [], "rounds": 2 })).unwrap());
	let v = body_json(blind_start(State(st.clone()), en.clone(), start()).await).await;
	assert_eq!(v["error"], "Number of rounds: 3 to 30.");
	let v = body_json(blind_start(State(st.clone()), cookie(&tok), start()).await).await;
	assert_eq!(v["error"], "Nombre de manches : de 3 à 30.");
	// No session: "login required" in the language of the request.
	let v = body_json(state_handler(State(st.clone()), headers(&[("accept-language", "en")])).await).await;
	assert_eq!(v["error"], "Login required.");
	let v = body_json(state_handler(State(st.clone()), fr()).await).await;
	assert_eq!(v["error"], "Connexion requise.");
}

/// Web server state for tests (missing files: empty library and history).
fn test_state(name: &str) -> (St, mpsc::UnboundedReceiver<Internal>) {
	let dir = std::env::temp_dir().join(format!("tsmb-web-{}-{}", name, std::process::id()));
	let (tx, rx) = mpsc::unbounded_channel();
	let st = Arc::new(AppState {
		cfg: Arc::new(RwLock::new(Arc::new(Config::default()))),
		http: reqwest::Client::new(),
		snapshot: Arc::new(RwLock::new(Snapshot::default())),
		bot: tx,
		password: Arc::new(RwLock::new(String::new())),
		password_locked: false,
		initial_file: dir.join(INITIAL_FILE),
		verify_slots: tokio::sync::Semaphore::new(2),
		sessions: Mutex::new(access::Sessions::default()),
		failures: Mutex::new(HashMap::new()),
		login: Arc::new(Mutex::new(Login::default())),
		code_slots: tokio::sync::Semaphore::new(2),
		library: Arc::new(crate::library::Library::load(&dir.join("library.json"))),
		history: Arc::new(crate::stats::History::new(&dir.join("history.jsonl"))),
		people: Arc::new(crate::people::People::load(&dir)),
		import_slots: tokio::sync::Semaphore::new(1),
		blind: Arc::new(Mutex::new(Engine::default())),
		blind_store: Arc::new(Store::open(dir.join("blindtest.jsonl"))),
	});
	(st, rx)
}

/// Request of a session, from a dashboard set to French (the existing assertions check the French
/// texts; see `english_answers` for English).
fn cookie(tok: &str) -> HeaderMap {
	headers(&[("cookie", &format!("{}={}", COOKIE, tok)), ("accept-language", "fr")])
}

/// Bot connected for 10 s, in channel 1 "Taverne".
fn online(st: &AppState, clients: Vec<ClientInfo>) {
	let mut s = st.snapshot.write().unwrap();
	s.connected = true;
	s.connected_at = Instant::now().checked_sub(Duration::from_secs(10));
	s.channel_id = 1;
	s.channels = vec![
		ChannelView { id: 1, name: "Taverne".into(), depth: 0, users: vec![] },
		ChannelView { id: 2, name: "Salle 2".into(), depth: 0, users: vec![] },
	];
	s.clients = clients;
}

fn arthur(channel: u64) -> ClientInfo {
	ClientInfo { clid: 7, uid: "u1".into(), name: "Arthur".into(), channel }
}

fn set_admins(st: &AppState, admins: &[&str]) {
	let mut cfg = (**st.cfg.read().unwrap()).clone();
	cfg.bot.admins = admins.iter().map(|a| a.to_string()).collect();
	*st.cfg.write().unwrap() = Arc::new(cfg);
}

/// Body of a settings save, with this administrator list.
fn edit_with_admins(admins: &[&str]) -> crate::panel_config::ConfigEdit {
	serde_json::from_value(serde_json::json!({
		"server": { "address": "", "nickname": "Barde", "channel": "" },
		"bot": { "admins": admins }, "audio": {}, "idle": {},
		"tools": { "cookies_file": "", "ytdlp_args": [], "proxy": "", "soundcloud_fallback": false, "youtube_music": true },
		"spotify": { "client_id": "" },
		"dashboard": { "allowed_networks": ["127.0.0.1/32"], "session_hours": 24 },
	}))
	.unwrap()
}

/// Settings: listed administrator yes (without being able to remove themselves from the list),
/// empty list no, dashboard password never.
#[tokio::test]
async fn settings_for_listed_admins() {
	let (st, mut rx) = test_state("reglages");
	// Fake bot: accepts every settings save.
	let applied = Arc::new(Mutex::new(0));
	let count = applied.clone();
	tokio::spawn(async move {
		while let Some(i) = rx.recv().await {
			if let Internal::Web(WebRequest { cmd: WebCmd::ApplyConfig(_), .. }, tx) = i {
				*count.lock() += 1;
				let _ = tx.send(Ok("Réglages enregistrés.".into()));
			}
		}
	});
	online(&st, vec![arthur(2)]);
	let ts = "f".repeat(64);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let me = || peer("127.0.0.1:5000");
	let post = |admins: &[&str]| config_post(State(st.clone()), me(), cookie(&ts), JsonBody(edit_with_admins(admins)));

	// Empty list: refused, with the person's identifier and where to add it.
	let res = config_get(State(st.clone()), me(), cookie(&ts)).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	let msg = body_json(res).await["error"].as_str().unwrap().to_string();
	assert!(msg.contains("(u1)") && msg.contains("Réglages › Chat et commandes › Administrateurs"), "{}", msg);
	assert_eq!(post(&["u1"]).await.status(), StatusCode::FORBIDDEN);

	// Member (non-empty list without them): refused.
	set_admins(&st, &["autre"]);
	let res = config_get(State(st.clone()), me(), cookie(&ts)).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	assert_eq!(body_json(res).await["error"], access::msg_settings_member(Lang::Fr));

	// Listed administrator, even outside the bot's channel: read and save.
	set_admins(&st, &["autre", "u1"]);
	assert_eq!(config_get(State(st.clone()), me(), cookie(&ts)).await.status(), StatusCode::OK);
	let res = post(&["autre", "  u1  "]).await;
	assert_eq!(res.status(), StatusCode::OK, "{}", body_json(res).await);
	assert_eq!(*applied.lock(), 1);
	// Removing oneself from the list (or emptying it): clear refusal, nothing is sent to the bot.
	for admins in [&["autre"][..], &[][..]] {
		let res = post(admins).await;
		assert_eq!(res.status(), StatusCode::FORBIDDEN);
		assert_eq!(body_json(res).await["error"], access::msg_keep_self(Lang::Fr));
	}
	assert_eq!(*applied.lock(), 1);
	// Existing safeguards still apply: no way to lock oneself out.
	let mut edit = edit_with_admins(&["u1"]);
	edit.dashboard.allowed_networks = vec!["10.0.0.0/8".into()];
	let res = config_post(State(st.clone()), me(), cookie(&ts), JsonBody(edit)).await;
	assert_eq!(res.status(), StatusCode::BAD_REQUEST);
	assert_eq!(*applied.lock(), 1);
	// Resetting the statistics and the leaderboard: allowed.
	assert_eq!(stats_reset(State(st.clone()), cookie(&ts)).await.status(), StatusCode::OK);
	assert_eq!(blind_leaderboard_reset(State(st.clone()), cookie(&ts)).await.status(), StatusCode::OK);
	// Dashboard password: reserved to the password session.
	let body = PasswordBody { current: "x".into(), new: "y".into() };
	let res = password_post(State(st.clone()), me(), cookie(&ts), JsonBody(body)).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	assert_eq!(body_json(res).await["error"], "Réservé à la connexion par mot de passe administrateur.");

	// Password session: may remove anyone, including emptying the list.
	let pw = "e".repeat(64);
	open(&st, &pw, SessionKind::Password);
	let res = config_post(State(st.clone()), me(), cookie(&pw), JsonBody(edit_with_admins(&[]))).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert_eq!(*applied.lock(), 2);
}

fn open(st: &AppState, tok: &str, kind: SessionKind) {
	st.sessions.lock().open(tok.into(), kind, Duration::from_secs(3600), Instant::now(), Lang::Fr).unwrap();
}

#[tokio::test]
async fn state_includes_me() {
	let (st, _rx) = test_state("me");
	online(&st, vec![arthur(2)]);
	let (pw, ts) = ("a".repeat(64), "b".repeat(64));
	open(&st, &pw, SessionKind::Password);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Ancien pseudo".into() });

	let res = state_handler(State(st.clone()), cookie(&pw)).await;
	assert_eq!(res.status(), StatusCode::OK);
	let v = body_json(res).await;
	assert_eq!(v["connected"], true, "Snapshot fields flattened");
	assert!(v.get("clients").is_none() && v.get("connected_at").is_none(), "clients never returned");
	assert_eq!(
		v["me"],
		serde_json::json!({
			"kind": "password", "name": "Administrateur", "uid": null, "role": "owner", "presence": "present",
			"in_channel": false, "channel_id": null, "channel_name": null, "admins_open": true,
			"can": { "control": true, "admin": true, "library": true, "settings": true },
		})
	);

	// Person logged in through TeamSpeak, outside the bot's channel; non-empty admin list.
	*st.cfg.write().unwrap() = Arc::new(Config {
		bot: crate::config::BotConfig { admins: vec!["autre".into()], ..Default::default() },
		..Default::default()
	});
	let v = body_json(state_handler(State(st.clone()), cookie(&ts)).await).await;
	assert_eq!(
		v["me"],
		serde_json::json!({
			"kind": "teamspeak", "name": "Arthur", "uid": "u1", "role": "member", "presence": "present",
			"in_channel": false, "channel_id": 2, "channel_name": "Salle 2", "admins_open": false,
			"can": { "control": false, "admin": false, "library": true, "settings": false },
		})
	);
	// In the bot's channel.
	online(&st, vec![arthur(1)]);
	let v = body_json(state_handler(State(st.clone()), cookie(&ts)).await).await;
	assert_eq!((v["me"]["in_channel"].clone(), v["me"]["can"]["control"].clone()), (true.into(), true.into()));
	// Listed administrator (whitespace around the UID ignored): settings included.
	set_admins(&st, &[" u1 "]);
	let v = body_json(state_handler(State(st.clone()), cookie(&ts)).await).await;
	assert_eq!((v["me"]["role"].clone(), v["me"]["admins_open"].clone()), ("admin".into(), false.into()));
	assert_eq!(v["me"]["can"], serde_json::json!({ "control": true, "admin": true, "library": true, "settings": true }));
	// Empty list: administrator for commands, but not for settings.
	set_admins(&st, &[]);
	let v = body_json(state_handler(State(st.clone()), cookie(&ts)).await).await;
	assert_eq!((v["me"]["role"].clone(), v["me"]["admins_open"].clone()), ("admin".into(), true.into()));
	assert_eq!(v["me"]["can"], serde_json::json!({ "control": true, "admin": true, "library": true, "settings": false }));
	assert_eq!(v["me"]["uid"], "u1");
	// No cookie: login required.
	let res = state_handler(State(st.clone()), HeaderMap::new()).await;
	assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
	assert_eq!(body_json(res).await["code"], "auth_required");
}

/// Christmas theme: same rights as the other settings (member refused, listed administrator and
/// password session allowed, even during a game), and visible to every session in the state.
#[tokio::test]
async fn christmas_theme() {
	let (st, mut rx) = test_state("noel");
	std::fs::create_dir_all(st.initial_file.parent().unwrap()).unwrap();
	// Fake bot: saves the theme and publishes it in the state, like the real one.
	let shot = st.snapshot.clone();
	let sent = Arc::new(Mutex::new(Vec::new()));
	let log = sent.clone();
	tokio::spawn(async move {
		while let Some(i) = rx.recv().await {
			if let Internal::Web(WebRequest { cmd: WebCmd::Ui(ui), .. }, tx) = i {
				log.lock().push(ui.christmas);
				shot.write().unwrap().christmas = ui.christmas;
				let _ = tx.send(Ok("ok".into()));
			}
		}
	});
	online(&st, vec![arthur(2)]);
	let ts = "a".repeat(64);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let theme = |tok: &str, christmas: bool| {
		let body: Action = serde_json::from_value(serde_json::json!({ "action": "theme", "noel": christmas })).unwrap();
		action(State(st.clone()), cookie(tok), JsonBody(body))
	};
	let christmas_of = |v: serde_json::Value| v["noel"].clone();

	// Off at first, and readable by a plain member.
	set_admins(&st, &["autre"]);
	assert_eq!(christmas_of(body_json(state_handler(State(st.clone()), cookie(&ts)).await).await), false);
	// Member: refused, nothing is sent to the bot.
	let res = theme(&ts, true).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	assert_eq!(body_json(res).await["error"], access::msg_settings_member(Lang::Fr));
	// Empty list: everyone is an administrator for commands, not for the theme.
	set_admins(&st, &[]);
	assert_eq!(theme(&ts, true).await.status(), StatusCode::FORBIDDEN);
	assert!(sent.lock().is_empty());
	// Listed administrator, outside the bot's channel: allowed.
	set_admins(&st, &["u1"]);
	assert_eq!(theme(&ts, true).await.status(), StatusCode::OK);
	// Everyone sees it right away, members included.
	set_admins(&st, &["autre"]);
	assert_eq!(christmas_of(body_json(state_handler(State(st.clone()), cookie(&ts)).await).await), true);
	// Password session: allowed, even during a blind test.
	let pw = "b".repeat(64);
	open(&st, &pw, SessionKind::Password);
	let url = "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M";
	let id = playlist(&st, url, &["A - Un", "B - Deux", "C - Trois"]);
	running_game(&st, &id, url);
	assert!(blind_running(&st));
	assert_eq!(theme(&pw, false).await.status(), StatusCode::OK);
	assert_eq!(*sent.lock(), [true, false]);
	assert_eq!(christmas_of(body_json(state_handler(State(st.clone()), cookie(&pw)).await).await), false);
	// Invalid value rejected by the request format.
	assert!(serde_json::from_value::<Action>(serde_json::json!({ "action": "theme", "noel": "oui" })).is_err());
}

#[tokio::test]
async fn ts_session_rules() {
	let (st, _rx) = test_state("ts");
	online(&st, vec![arthur(2)]);
	let ts = "c".repeat(64);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	// Outside the channel: viewing allowed, music refused with the bot's channel name.
	assert!(require(&st, &cookie(&ts), Op::Stats).is_ok());
	let e = require(&st, &cookie(&ts), Op::Pause).unwrap_err();
	assert_eq!(e.code, Some("not_in_channel"));
	assert!(e.message.contains("« Taverne »"));
	assert_eq!(require(&st, &cookie(&ts), Op::ConfigGet).unwrap_err().code, Some("forbidden"));
	// Requester passed to the bot: nickname, UID and client to notify.
	online(&st, vec![arthur(1)]);
	let me = require(&st, &cookie(&ts), Op::Pause).unwrap();
	let by = Requester::from(&me);
	assert_eq!((by.name.as_str(), by.uid.as_deref()), ("Arthur", Some("u1")));
	assert_eq!(by.notify.map(|n| (n.clid, n.uid)), Some((7, Some("u1".to_string()))));
	// The person leaves the server: read-only, then closed by the sweep.
	online(&st, vec![]);
	let me = caller(&st, &cookie(&ts)).unwrap();
	assert!(!me.can_control());
	assert_eq!(me.ts.as_ref().map(|t| t.presence), Some(access::PresenceKind::Absent));
	assert_eq!(require(&st, &cookie(&ts), Op::Play).unwrap_err().code, Some("not_in_channel"));
	let view = presence_view(&st);
	st.sessions.lock().sweep(&view, Instant::now() + access::ABSENCE_GRACE + Duration::from_secs(1));
	let res = state_handler(State(st.clone()), cookie(&ts)).await;
	assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
	let v = body_json(res).await;
	assert_eq!(v["code"], "ts_left");
	assert_eq!(v["error"], "Tu as quitté le serveur TeamSpeak : reconnecte-toi.");
	// The reason is stored as a code: another request reads it in its own language.
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, ts)), ("accept-language", "en")]);
	let v = body_json(state_handler(State(st.clone()), en).await).await;
	assert_eq!(
		(v["code"].clone(), v["error"].clone()),
		("ts_left".into(), "You left the TeamSpeak server: log in again.".into())
	);
	// Bot offline: no control possible, "bot offline" answer.
	let other = "d".repeat(64);
	open(&st, &other, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	st.snapshot.write().unwrap().connected = false;
	assert_eq!(require(&st, &cookie(&other), Op::Skip).unwrap_err().code, Some("bot_offline"));
	assert!(require(&st, &cookie(&other), Op::State).is_ok());
	// Password session: never subject to the channel rule, requester is `DASHBOARD_REQUESTER`.
	let pw = "e".repeat(64);
	open(&st, &pw, SessionKind::Password);
	let me = require(&st, &cookie(&pw), Op::Stop).unwrap();
	let by = Requester::from(&me);
	assert_eq!((by.name.as_str(), by.uid, by.notify.is_none()), (crate::stats::DASHBOARD_REQUESTER, None, true));
}

#[tokio::test]
async fn password_change_closes_only_password_sessions() {
	let (st, _rx) = test_state("pw");
	let (mine, other, ts) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
	open(&st, &mine, SessionKind::Password);
	open(&st, &other, SessionKind::Password);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	st.sessions.lock().close_other_passwords(session_token(&cookie(&mine)).as_deref());
	online(&st, vec![arthur(1)]);
	assert!(caller(&st, &cookie(&mine)).is_ok());
	assert_eq!(caller(&st, &cookie(&other)).unwrap_err().code, Some("auth_required"));
	assert!(caller(&st, &cookie(&ts)).is_ok(), "TeamSpeak session kept");
}

// ---------- Code login ----------

fn peer(s: &str) -> ConnectInfo<SocketAddr> {
	ConnectInfo(s.parse().unwrap())
}

/// Fake bot: answers code sends with `answer` and keeps the messages it receives.
fn fake_bot(mut rx: mpsc::UnboundedReceiver<Internal>, answer: Result<String, WebError>) -> Arc<Mutex<Vec<(String, String)>>> {
	let seen = Arc::new(Mutex::new(Vec::new()));
	let out = seen.clone();
	tokio::spawn(async move {
		while let Some(i) = rx.recv().await {
			match i {
				Internal::Web(WebRequest { cmd: WebCmd::SendPrivate { uid, text, .. }, .. }, tx) => {
					seen.lock().push((uid, text));
					let _ = tx.send(answer.clone());
				}
				Internal::TellUid { uid, text } => seen.lock().push((uid, text)),
				_ => {}
			}
		}
	});
	out
}

/// The 6-digit code in a private message (whatever its language).
fn sent_code(text: &str) -> String {
	let b = text.as_bytes();
	let start = (0..b.len() - 5).find(|&i| b[i..i + 6].iter().all(u8::is_ascii_digit)).unwrap();
	text[start..start + 6].to_string()
}

/// Headers of a request made in French (no session).
fn fr() -> HeaderMap {
	headers(&[("accept-language", "fr")])
}

/// Sets the bot language (private messages sent on TeamSpeak, default of the requests).
fn set_bot_lang(st: &AppState, l: Lang) {
	let mut c = (**st.cfg.read().unwrap()).clone();
	c.bot.language = Some(l);
	*st.cfg.write().unwrap() = Arc::new(c);
}

async fn request_code(st: &St, from: &str, name: &str) -> Response {
	request_code_in(st, from, name, fr()).await
}

async fn request_code_in(st: &St, from: &str, name: &str, h: HeaderMap) -> Response {
	login_code(State(st.clone()), peer(from), h, Ok(JsonBody(CodeBody { name: name.into() }))).await
}

async fn verify(st: &St, from: &str, challenge: Option<&str>, name: Option<&str>, code: &str) -> Response {
	verify_in(st, from, challenge, name, code, fr()).await
}

async fn verify_in(st: &St, from: &str, challenge: Option<&str>, name: Option<&str>, code: &str, h: HeaderMap) -> Response {
	let body = VerifyBody { challenge: challenge.map(Into::into), name: name.map(Into::into), code: code.into() };
	login_verify(State(st.clone()), peer(from), h, Ok(JsonBody(body))).await
}

fn other_code(code: &str) -> String {
	let mut c = code.as_bytes().to_vec();
	c[5] = if c[5] == b'9' { b'0' } else { c[5] + 1 };
	String::from_utf8(c).unwrap()
}

fn set_cookie_token(res: &Response) -> String {
	let c = res.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();
	assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"));
	c.split(';').next().unwrap().split_once('=').unwrap().1.to_string()
}

#[tokio::test]
async fn login_info_and_names() {
	let (st, _rx) = test_state("names");
	let v = body_json(login_info(State(st.clone()), ReqLang(Lang::Fr)).await).await;
	assert_eq!(v["ts_login"], false);
	assert_eq!(v["reason"], "Le serveur TeamSpeak n'est pas encore configuré.");
	*st.cfg.write().unwrap() = Arc::new(Config {
		server: crate::config::ServerConfig { address: "ts.example".into(), ..Default::default() },
		..Default::default()
	});
	let v = body_json(login_info(State(st.clone()), ReqLang(Lang::Fr)).await).await;
	assert_eq!((v["ts_login"].clone(), v["reason"].clone()), (false.into(), "Le bot n'est pas connecté à TeamSpeak.".into()));
	let names = |q: &str| {
		let st = st.clone();
		let q = q.to_string();
		async move {
			let q = Ok(Query(NamesQuery { q }));
			body_json(login_names(State(st), peer("192.168.1.20:5000"), fr(), q).await).await
		}
	};
	assert_eq!(names("Ar").await, serde_json::json!({ "available": false, "names": [] }));
	online(&st, vec![arthur(1), ClientInfo { clid: 8, uid: "u2".into(), name: "Le Roi Arthur".into(), channel: 2 }]);
	st.snapshot.write().unwrap().bot_name = "Barde".into();
	let v = body_json(login_info(State(st.clone()), ReqLang(Lang::Fr)).await).await;
	assert_eq!(v, serde_json::json!({ "ts_login": true, "reason": null, "bot_name": "Barde", "noel": false, "lang": "en" }));
	// Christmas theme: the login screen shows it too.
	let mut c = (**st.cfg.read().unwrap()).clone();
	c.ui.christmas = true;
	*st.cfg.write().unwrap() = Arc::new(c);
	assert_eq!(body_json(login_info(State(st.clone()), ReqLang(Lang::Fr)).await).await["noel"], true);
	assert_eq!(names("ar").await, serde_json::json!({ "available": true, "names": ["Arthur", "Le Roi Arthur"] }));
	assert_eq!(names("a").await["names"], serde_json::json!([]));
	// List not reliable yet right after the bot connects.
	st.snapshot.write().unwrap().connected_at = Some(Instant::now());
	assert_eq!(names("ar").await["available"], false);
	// 20 requests in a row, then refused.
	for _ in 0..16 {
		names("ar").await;
	}
	let q = Ok(Query(NamesQuery { q: "ar".into() }));
	let res = login_names(State(st.clone()), peer("192.168.1.20:5000"), fr(), q).await;
	assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
	let v = body_json(res).await;
	assert_eq!(
		(v["code"].clone(), v["error"].clone()),
		("rate_limited".into(), "Trop de requêtes : réessaie dans un instant.".into())
	);
}

#[tokio::test]
async fn code_login_flow() {
	let (st, rx) = test_state("code");
	set_bot_lang(&st, Lang::Fr);
	let seen = fake_bot(rx, Ok("Code envoyé.".into()));
	// Bot offline.
	let res = request_code(&st, "192.168.1.20:5000", "Arthur").await;
	assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
	assert_eq!(body_json(res).await["code"], "bot_offline");
	online(&st, vec![arthur(1)]);
	// Invalid body, nickname not found.
	let res = request_code(&st, "192.168.1.20:5000", &"x".repeat(65)).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::BAD_REQUEST, "invalid".into()));
	let res = request_code(&st, "192.168.1.20:5000", "Perceval").await;
	assert_eq!(res.status(), StatusCode::NOT_FOUND);
	assert_eq!(body_json(res).await["error"], "Personne ne porte ce pseudo sur le serveur TeamSpeak.");
	// Code sent privately to the right person.
	let res = request_code(&st, "192.168.1.20:5000", "arthur").await;
	assert_eq!(res.status(), StatusCode::OK);
	let v = body_json(res).await;
	assert_eq!((v["name"].clone(), v["expires_in"].clone(), v["resend_in"].clone()), ("Arthur".into(), 300.into(), 30.into()));
	assert_eq!(v["message"], "Code envoyé en message privé à « Arthur » dans TeamSpeak.");
	let challenge = v["challenge"].as_str().unwrap().to_string();
	let (uid, text) = seen.lock().last().cloned().unwrap();
	assert_eq!(uid, "u1");
	assert!(text.starts_with("[b]Code de connexion au tableau de bord : "));
	assert!(text.contains("Demandé depuis l'adresse 192.168.1.20."));
	let code = sent_code(&text);
	// New request too early.
	let res = request_code(&st, "192.168.1.20:5000", "Arthur").await;
	assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
	assert!(body_json(res).await["retry_in"].as_u64().unwrap() <= 30);
	// Wrong code, then a code from another address.
	let res = verify(&st, "192.168.1.20:5000", Some(&challenge), None, &other_code(&code)).await;
	assert_eq!(res.status(), StatusCode::BAD_REQUEST);
	let v = body_json(res).await;
	assert_eq!((v["code"].clone(), v["error"].clone()), ("bad_code".into(), "Code incorrect (2 essais restants).".into()));
	let res = verify(&st, "192.168.1.21:5000", Some(&challenge), None, &code).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::GONE, "expired".into()));
	// Invalid code (format).
	let res = verify(&st, "192.168.1.20:5000", Some(&challenge), None, "12345").await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::BAD_REQUEST, "invalid".into()));
	// Right code, typed with a space: TeamSpeak session opened.
	let spaced = format!("{} {}", &code[..3], &code[3..]);
	let res = verify(&st, "192.168.1.20:5000", Some(&challenge), None, &spaced).await;
	assert_eq!(res.status(), StatusCode::OK);
	let tok = set_cookie_token(&res);
	assert_eq!(body_json(res).await["message"], "Connecté.");
	let v = body_json(state_handler(State(st.clone()), cookie(&tok)).await).await;
	assert_eq!((v["me"]["kind"].clone(), v["me"]["name"].clone()), ("teamspeak".into(), "Arthur".into()));
	// Single use.
	let res = verify(&st, "192.168.1.20:5000", Some(&challenge), None, &code).await;
	assert_eq!(res.status(), StatusCode::GONE);
}

#[tokio::test]
async fn code_send_failure_and_absent() {
	let (st, rx) = test_state("sendfail");
	let gone = WebError::new(StatusCode::NOT_FOUND, "not_found", "Cette personne vient de se déconnecter.");
	let _seen = fake_bot(rx, Err(gone));
	online(&st, vec![arthur(1)]);
	let res = request_code(&st, "192.168.1.20:5000", "Arthur").await;
	assert_eq!(res.status(), StatusCode::NOT_FOUND);
	assert_eq!(body_json(res).await["error"], "Cette personne vient de se déconnecter.");
	// Right code, but the person has left the server in the meantime.
	let issued = st.login.lock().issue_web("u1", "Arthur", limit_key(ip("192.168.1.30")), Instant::now(), "!", Lang::Fr).unwrap();
	online(&st, vec![]);
	let res = verify(&st, "192.168.1.30:5000", Some(&issued.id), None, &issued.code).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN);
	assert_eq!(body_json(res).await["code"], "ts_absent");
}

#[tokio::test]
async fn ts_command_code_by_name() {
	let (st, rx) = test_state("tscode");
	set_bot_lang(&st, Lang::Fr);
	let seen = fake_bot(rx, Ok("Code envoyé.".into()));
	online(&st, vec![arthur(1)]);
	let code = st.login.lock().issue_ts("u1", "Arthur", Instant::now()).unwrap();
	// Unknown nickname: challenge not found.
	let res = verify(&st, "10.1.1.1:5000", None, Some("Perceval"), &code).await;
	assert_eq!(res.status(), StatusCode::GONE);
	// Three wrong attempts: challenge cancelled, the person is notified privately.
	for left in
		["Code incorrect (2 essais restants).", "Code incorrect (1 essai restant).", "Code incorrect : demande un nouveau code."]
	{
		let res = verify(&st, "10.1.1.1:5000", None, Some("Arthur"), &other_code(&code)).await;
		assert_eq!(body_json(res).await["error"], left);
	}
	tokio::task::yield_now().await;
	let (uid, text) = seen.lock().last().cloned().unwrap();
	assert_eq!(uid, "u1");
	assert_eq!(text, "Ton code !connexion a été annulé après 3 essais faux. Tape !connexion pour en recevoir un autre.");
	let res = verify(&st, "10.1.1.1:5000", None, Some("Arthur"), &code).await;
	assert_eq!(res.status(), StatusCode::GONE);
	// New code: from any address, by nickname.
	let code = st.login.lock().issue_ts("u1", "Arthur", Instant::now() + login::RESEND_AFTER).unwrap();
	let res = verify(&st, "10.9.9.9:5000", None, Some("Arthur"), &code).await;
	assert_eq!(res.status(), StatusCode::OK);
}

/// Code login in English: answers in the language of the request, private messages on TeamSpeak
/// in the bot language.
#[tokio::test]
async fn code_login_in_english() {
	use crate::i18n::tests::assert_english;
	let (st, rx) = test_state("code-en");
	let seen = fake_bot(rx, Ok("Code sent.".into()));
	let en = || headers(&[("accept-language", "en")]);
	let res = request_code_in(&st, "192.168.1.20:5000", "Arthur", en()).await;
	let v = body_json(res).await;
	assert_eq!(v["error"], "The bot is not connected to TeamSpeak: log in with the administrator password.");
	let mut texts = vec![v["error"].as_str().unwrap().to_string()];
	online(&st, vec![arthur(1)]);
	let v = body_json(request_code_in(&st, "192.168.1.20:5000", "Perceval", en()).await).await;
	texts.push(v["error"].as_str().unwrap().to_string());
	let v = body_json(request_code_in(&st, "192.168.1.20:5000", &"x".repeat(65), en()).await).await;
	texts.push(v["error"].as_str().unwrap().to_string());
	// Bot in English (default): the private message too.
	let v = body_json(request_code_in(&st, "192.168.1.20:5000", "Arthur", en()).await).await;
	assert_eq!(v["message"], "Code sent as a private message to \"Arthur\" in TeamSpeak.");
	texts.push(v["message"].as_str().unwrap().to_string());
	let challenge = v["challenge"].as_str().unwrap().to_string();
	let (_, text) = seen.lock().last().cloned().unwrap();
	assert!(text.starts_with("[b]Dashboard login code: "), "{}", text);
	assert!(text.contains("Requested from the address 192.168.1.20."));
	texts.push(text.clone());
	let code = sent_code(&text);
	texts
		.push(body_json(request_code_in(&st, "192.168.1.20:5000", "Arthur", en()).await).await["error"].as_str().unwrap().into());
	for (left, want) in [(2, "Wrong code (2 attempts left)."), (1, "Wrong code (1 attempt left).")] {
		let res = verify_in(&st, "192.168.1.20:5000", Some(&challenge), None, &other_code(&code), en()).await;
		assert_eq!(body_json(res).await["error"], want, "{} left", left);
		texts.push(want.into());
	}
	assert_eq!(wrong_code(0, Lang::En), "Wrong code: ask for a new code.");
	assert_eq!(wrong_code(2, Lang::Fr), "Code incorrect (2 essais restants).");
	texts.push(wrong_code(0, Lang::En));
	let res = verify_in(&st, "192.168.1.20:5000", Some(&challenge), None, &code, en()).await;
	assert_eq!(body_json(res).await["message"], "Logged in.");
	let res = verify_in(&st, "192.168.1.20:5000", Some(&challenge), None, &code, en()).await;
	texts.push(body_json(res).await["error"].as_str().unwrap().into());
	// A French visitor gets French answers, but the private message stays in the bot language.
	let v = body_json(request_code(&st, "192.168.1.40:5000", "Arthur").await).await;
	assert_eq!(v["message"], "Code envoyé en message privé à « Arthur » dans TeamSpeak.");
	assert!(seen.lock().last().unwrap().1.starts_with("[b]Dashboard login code: "));
	// `!login` code cancelled: the alert is in the bot language.
	let code = st.login.lock().issue_ts("u1", "Arthur", Instant::now()).unwrap();
	for _ in 0..3 {
		verify_in(&st, "10.1.1.1:5000", None, Some("Arthur"), &other_code(&code), en()).await;
	}
	tokio::task::yield_now().await;
	let (_, text) = seen.lock().last().cloned().unwrap();
	assert_eq!(text, "Your !login code was cancelled after 3 wrong attempts. Send !login to get another one.");
	texts.push(text);
	for t in &texts {
		assert_english(t);
	}
}

#[tokio::test]
async fn code_failures_do_not_block_password() {
	let (st, _rx) = test_state("sep");
	online(&st, vec![arthur(1)]);
	let from = "192.168.1.20:5000";
	let key = limit_key(ip("192.168.1.20"));
	for i in 0..5u64 {
		let now = Instant::now() + login::RESEND_AFTER * (i as u32);
		let issued = st.login.lock().issue_web(&format!("x{}", i), "X", key, now, "!", Lang::Fr).unwrap();
		st.login.lock().cancel(&issued.id);
		let issued = st.login.lock().issue_web("u1", "Arthur", key, now, "!", Lang::Fr).unwrap();
		let res = verify(&st, from, Some(&issued.id), None, &other_code(&issued.code)).await;
		assert_eq!(res.status(), StatusCode::BAD_REQUEST);
		st.login.lock().cancel(&issued.id);
	}
	// Address locked out for codes...
	let res = request_code(&st, from, "Arthur").await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::TOO_MANY_REQUESTS, "locked_out".into()));
	// ...but not for the password (refused here because it is wrong, without a lockout).
	assert!(locked_out(&st.failures, key).is_none());
	let res = login(State(st.clone()), peer(from), fr(), JsonBody(LoginBody { password: "faux".into() })).await;
	assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
	assert_eq!(body_json(res).await["error"], "Mot de passe incorrect.");
}

/// 50 simultaneous verifications on the same challenge: never more than 3 comparisons.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_verifications() {
	for good_at in [None, Some(10)] {
		let (st, _rx) = test_state("race");
		online(&st, vec![arthur(1)]);
		let key = limit_key(ip("192.168.1.20"));
		let issued = st.login.lock().issue_web("u1", "Arthur", key, Instant::now(), "!", Lang::Fr).unwrap();
		let bad = other_code(&issued.code);
		let tasks: Vec<_> = (0..50)
			.map(|i| {
				let st = st.clone();
				let code = if Some(i) == good_at { issued.code.clone() } else { bad.clone() };
				let id = issued.id.clone();
				tokio::spawn(async move { verify(&st, "192.168.1.20:5000", Some(&id), None, &code).await.status() })
			})
			.collect();
		let mut counts = HashMap::new();
		for t in tasks {
			*counts.entry(t.await.unwrap()).or_insert(0) += 1;
		}
		let n = |s: StatusCode| counts.get(&s).copied().unwrap_or(0);
		let (bad_codes, ok, expired) = (n(StatusCode::BAD_REQUEST), n(StatusCode::OK), n(StatusCode::GONE));
		assert_eq!(bad_codes + ok + expired, 50, "{:?}", counts);
		match good_at {
			None => {
				assert_eq!((bad_codes, expired), (3, 47));
				assert_eq!(st.login.lock().code_failures(key), 3);
			}
			Some(_) => {
				assert!(bad_codes + ok <= 3, "{:?}", counts);
				assert!(ok == 1 || bad_codes == 3, "{:?}", counts);
			}
		}
		assert!(!st.login.lock().has_challenge(&issued.id));
	}
}

// ---------- Library ----------

/// Playlist added by `by` (no author: added before authors were recorded).
fn playlist_by(st: &AppState, url: &str, name: &str, by: Option<(&str, &str)>) -> String {
	let res = crate::resolve::Resolved { tracks: vec![track("A - Un"), track("B - Deux")], collection: None, truncated: false };
	let editor = match by {
		Some((uid, who)) => Editor { uid: Some(uid.into()), name: who.into(), admin: true },
		None => Editor::owner(),
	};
	st.library.import(url, Some(name), res, &editor, Lang::Fr).unwrap().0.id
}

/// Any member can add playlists, from anywhere; they can only edit their own.
#[tokio::test]
async fn library_open_to_members() {
	let (st, rx) = test_state("biblio");
	let _ = std::fs::create_dir_all(std::env::temp_dir().join(format!("tsmb-web-biblio-{}", std::process::id())));
	// Arthur (u1) is a plain member, outside the bot's channel.
	set_admins(&st, &["autre"]);
	online(&st, vec![arthur(2)]);
	let tok = "a1".repeat(32);
	open(&st, &tok, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let code = |res: Response| async move { (res.status(), body_json(res).await) };
	let mine = playlist_by(&st, "https://www.youtube.com/playlist?list=PLmine", "La mienne", Some(("u1", "Arthur")));
	let theirs_url = "https://www.youtube.com/playlist?list=PLtheirs";
	let theirs = playlist_by(&st, theirs_url, "Celle de Perceval", Some(("u2", "Perceval")));
	let legacy = playlist_by(&st, "https://www.youtube.com/playlist?list=PLold", "Ancienne", None);

	// Import: allowed, even outside the channel. A link to someone else's playlist is refused
	// without querying the site; so is a line that is not a link.
	let body = JsonBody(ImportBody { urls: vec![format!("{}&si=x", theirs_url), "pas un lien".into()], name: None });
	let (status, v) = code(playlists_import(State(st.clone()), cookie(&tok), body).await).await;
	assert_eq!((status, v["ok"].clone()), (StatusCode::OK, false.into()));
	let err = v["results"][0]["error"].as_str().unwrap();
	assert!(err.contains("« Celle de Perceval »") && err.contains("Perceval, qui l'a ajoutée"), "{}", err);
	assert_eq!(v["results"][1]["error"], "ce n'est pas un lien.");
	assert_eq!(st.library.get(&theirs).unwrap().tracks.len(), 2, "someone else's playlist untouched");
	// At most 5 links per import for a member.
	let six = JsonBody(ImportBody { urls: (0..6).map(|i| format!("https://youtu.be/v{}", i)).collect(), name: None });
	let (status, v) = code(playlists_import(State(st.clone()), cookie(&tok), six).await).await;
	assert_eq!((status, v["error"].clone()), (StatusCode::BAD_REQUEST, "5 liens maximum à la fois.".into()));
	// One import at a time per member (for instance one already started with !import).
	let by = Editor { uid: Some("u1".into()), name: "Arthur".into(), admin: false };
	let held = crate::library::import_guard(&st.library, &by, Lang::Fr).unwrap();
	let one = || JsonBody(ImportBody { urls: vec!["pas un lien".into()], name: None });
	let (status, v) = code(playlists_import(State(st.clone()), cookie(&tok), one()).await).await;
	assert_eq!((status, v["code"].clone()), (StatusCode::TOO_MANY_REQUESTS, "import_busy".into()));
	assert_eq!(v["error"], crate::library::msg_import_busy(Lang::Fr));
	let res = playlist_sync(State(st.clone()), cookie(&tok), axum::extract::Path(mine.clone())).await;
	assert_eq!(code(res).await.1["code"], "import_busy", "update from the link too");
	drop(held);
	// Another member's import too: one member import at a time.
	let held = crate::library::import_guard(
		&st.library,
		&Editor { uid: Some("u2".into()), name: "Perceval".into(), admin: false },
		Lang::Fr,
	);
	let (status, v) = code(playlists_import(State(st.clone()), cookie(&tok), one()).await).await;
	assert_eq!(
		(status, v["error"].clone()),
		(StatusCode::TOO_MANY_REQUESTS, crate::library::msg_import_running(Lang::Fr).into())
	);
	drop(held);
	// The administrators' slot does not block members (and vice versa).
	let admin_slot = st.import_slots.try_acquire().unwrap();
	assert_eq!(playlists_import(State(st.clone()), cookie(&tok), one()).await.status(), StatusCode::OK);
	drop(admin_slot);
	assert_eq!(playlists_import(State(st.clone()), cookie(&tok), one()).await.status(), StatusCode::OK);

	// Rename, delete, update: one's own playlist only.
	let rename = |id: &str, name: &str| {
		playlist_rename(
			State(st.clone()),
			cookie(&tok),
			axum::extract::Path(id.to_string()),
			JsonBody(RenameBody { name: name.into() }),
		)
	};
	let (status, v) = code(rename(&theirs, "Volée").await).await;
	assert_eq!((status, v["code"].clone()), (StatusCode::FORBIDDEN, "forbidden".into()));
	assert_eq!(v["error"], "Réservé aux administrateurs du bot et à Perceval, qui a ajouté cette playlist.");
	let (status, v) = code(rename(&legacy, "Volée").await).await;
	assert_eq!((status, v["error"].clone()), (StatusCode::FORBIDDEN, "Réservé aux administrateurs du bot.".into()));
	assert_eq!(rename(&mine, "Toujours la mienne").await.status(), StatusCode::OK);
	assert_eq!(st.library.get(&mine).unwrap().name, "Toujours la mienne");
	for id in [&theirs, &legacy] {
		let res = playlist_sync(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
		assert_eq!(res.status(), StatusCode::FORBIDDEN);
		let res = playlist_delete(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
		assert_eq!(res.status(), StatusCode::FORBIDDEN);
	}
	let res = playlist_delete(State(st.clone()), cookie(&tok), axum::extract::Path("ffffffffffff".into())).await;
	assert_eq!(res.status(), StatusCode::NOT_FOUND);
	assert_eq!(
		playlist_delete(State(st.clone()), cookie(&tok), axum::extract::Path(mine.clone())).await.status(),
		StatusCode::OK
	);
	assert!(st.library.get(&mine).is_none());
	// The author is returned with the list, without their UID; `mine` says whether it is the caller's.
	let mine2 = playlist_by(&st, "https://www.youtube.com/playlist?list=PLmine2", "Encore la mienne", Some(("u1", "Arthur")));
	let res = playlists_list(State(st.clone()), cookie(&tok)).await;
	let raw = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
	assert!(!raw.contains("\"u2\"") && !raw.contains("\"uid\""), "UID sent: {}", raw);
	let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
	let find = |id: &str| v.as_array().unwrap().iter().find(|p| p["id"] == id).unwrap().clone();
	assert_eq!(
		(find(&theirs)["added_by"].clone(), find(&theirs)["mine"].clone()),
		(serde_json::json!({ "name": "Perceval" }), false.into())
	);
	assert_eq!((find(&mine2)["added_by"]["name"].clone(), find(&mine2)["mine"].clone()), ("Arthur".into(), true.into()));
	assert_eq!((find(&legacy)["added_by"].clone(), find(&legacy)["mine"].clone()), (serde_json::Value::Null, false.into()));
	let res = playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(theirs.clone())).await;
	let raw = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
	assert!(
		!raw.contains("\"u2\"") && raw.contains("\"added_by\":{\"name\":\"Perceval\"}") && raw.contains("\"mine\":false"),
		"{}",
		raw
	);
	assert_eq!(body_json(playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(mine2)).await).await["mine"], true);
	// Perceval changed nickname since: shown under the one the bot sees now, still without a UID.
	st.people.observe([("u2", "Perceval le Gallois")], 1);
	let raw = String::from_utf8(
		axum::body::to_bytes(playlists_list(State(st.clone()), cookie(&tok)).await.into_body(), usize::MAX)
			.await
			.unwrap()
			.to_vec(),
	)
	.unwrap();
	assert!(!raw.contains("\"u2\"") && raw.contains("\"added_by\":{\"name\":\"Perceval le Gallois\"}"), "{}", raw);
	let v = body_json(playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(theirs.clone())).await).await;
	assert_eq!(v["added_by"]["name"], "Perceval le Gallois");

	// Saving the queue: passed to the bot, even outside the channel.
	let bot = answer_next(rx);
	let res = playlist_from_queue(State(st.clone()), cookie(&tok), JsonBody(SaveQueueBody { name: "Ma file".into() })).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert!(matches!(bot.await.unwrap(), Some(WebCmd::SaveQueue(n)) if n == "Ma file"));

	// Administrator: may edit every playlist, including older ones.
	set_admins(&st, &["u1"]);
	assert_eq!(rename(&theirs, "Renommée").await.status(), StatusCode::OK);
	assert_eq!(rename(&legacy, "Renommée aussi").await.status(), StatusCode::OK);
	assert_eq!(
		playlist_delete(State(st.clone()), cookie(&tok), axum::extract::Path(legacy.clone())).await.status(),
		StatusCode::OK
	);
}

// ---------- Blind test ----------

fn track(title: &str) -> crate::resolve::TrackInfo {
	crate::resolve::TrackInfo {
		title: title.into(),
		source: crate::resolve::Source::Url(format!("https://exemple.fr/{}.mp3", title.len())),
		duration: Some(240),
		link: None,
		meta: None,
	}
}

/// Playlist imported into the test library; returns its id.
fn playlist(st: &AppState, url: &str, titles: &[&str]) -> String {
	let res = crate::resolve::Resolved { tracks: titles.iter().map(|t| track(t)).collect(), collection: None, truncated: false };
	st.library.import(url, Some("Années 80"), res, &Editor::owner(), Lang::Fr).unwrap().0.id
}

/// The bot answers the next command successfully and hands it back to the test.
fn answer_next(mut rx: mpsc::UnboundedReceiver<Internal>) -> tokio::task::JoinHandle<Option<WebCmd>> {
	tokio::spawn(async move {
		match rx.recv().await {
			Some(Internal::Web(req, tx)) => {
				let _ = tx.send(Ok("Blind test lancé : 3 manches.".into()));
				Some(req.cmd)
			}
			_ => None,
		}
	})
}

fn start_body(v: serde_json::Value) -> JsonBody<BlindStartBody> {
	JsonBody(serde_json::from_value(v).unwrap())
}

#[tokio::test]
async fn blind_start_checks() {
	let (st, rx) = test_state("blind-start");
	let _ = std::fs::create_dir_all(std::env::temp_dir().join(format!("tsmb-web-blind-start-{}", std::process::id())));
	online(&st, vec![arthur(1), ClientInfo { clid: 8, uid: "u2".into(), name: "Lancelot".into(), channel: 2 }]);
	let tok = "c".repeat(64);
	open(&st, &tok, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let ok_id = playlist(&st, "https://open.spotify.com/playlist/abc?si=x", &["A - Un", "B - Deux", "C - Trois", "D - Quatre"]);
	let small = playlist(&st, "", &["A - Un", "A - Un", "B - Deux"]);
	let call = |v: serde_json::Value| blind_start(State(st.clone()), cookie(&tok), start_body(v));

	let res = call(serde_json::json!({ "playlists": [ok_id], "rounds": 2 })).await;
	assert_eq!(res.status(), StatusCode::BAD_REQUEST, "fewer than 3 rounds");
	assert_eq!(body_json(res).await["code"], "invalid");
	for bad in [
		serde_json::json!({ "playlists": [] }),
		serde_json::json!({ "playlists": ["pas-un-id"] }),
		serde_json::json!({ "playlists": [ok_id], "round_secs": 61 }),
		serde_json::json!({ "playlists": [ok_id], "reveal_secs": 2 }),
		serde_json::json!({ "playlists": [ok_id], "lobby_secs": 301 }),
		serde_json::json!({ "playlists": [ok_id], "name": "   " }),
	] {
		let res = call(bad.clone()).await;
		assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{}", bad);
	}
	let res = call(serde_json::json!({ "playlists": ["0123456789ab"] })).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::NOT_FOUND, "not_found".into()));
	// Nickname of another person connected to the server.
	let res = call(serde_json::json!({ "playlists": [ok_id], "name": "lancelot" })).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::CONFLICT, "name_taken".into()));
	// Duplicates removed: only 2 distinct tracks.
	let res = call(serde_json::json!({ "playlists": [small] })).await;
	assert_eq!(res.status(), StatusCode::BAD_REQUEST);
	// Bot's channel empty.
	st.snapshot.write().unwrap().listeners = Some(0);
	let res = call(serde_json::json!({ "playlists": [ok_id] })).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::CONFLICT, "channel_empty".into()));
	st.snapshot.write().unwrap().listeners = Some(1);
	// Start passed to the bot: settings, locked playlists, suggested name.
	let bot = answer_next(rx);
	let res = call(serde_json::json!({ "playlists": [ok_id, ok_id], "rounds": 3, "lobby_secs": 0 })).await;
	assert_eq!(res.status(), StatusCode::OK);
	let Some(WebCmd::BlindStart { settings, pool, key, name }) = bot.await.unwrap() else { panic!("no start") };
	assert_eq!((settings.rounds, settings.round_secs, settings.reveal_secs, settings.lobby_secs), (3, 30, 5, 0));
	assert_eq!(settings.playlists, vec![(ok_id.clone(), "Années 80".to_string())]);
	assert_eq!(settings.source_urls, vec![crate::library::canonical_url("https://open.spotify.com/playlist/abc?si=x")]);
	assert_eq!(pool.len(), 4);
	assert_eq!((key, name.as_str()), (PlayerKey::Uid("u1".into()), "Arthur"));
	// Outside the bot's channel: refused.
	online(&st, vec![arthur(2)]);
	let res = call(serde_json::json!({ "playlists": [ok_id] })).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::FORBIDDEN, "not_in_channel".into()));
}

#[test]
fn pool_draw_avoids_recent_titles() {
	let p = crate::library::Playlist {
		id: "0123456789ab".into(),
		name: "P".into(),
		source_url: String::new(),
		source: "file".into(),
		imported_at: 0,
		updated_at: 0,
		tracks: (0..20).map(|i| track(&format!("Artiste {} - Titre {}", i, i))).collect(),
		added_by: None,
		removed: Vec::new(),
	};
	let all = draw_pool(std::slice::from_ref(&p), &Default::default(), 10);
	assert_eq!(all.len(), 20);
	// 5 recent tracks: 15 ≥ 10 + 5 remain, so only those are used.
	let recent: std::collections::HashSet<String> = all.iter().take(5).map(|c| c.key.clone()).collect();
	let fresh = draw_pool(std::slice::from_ref(&p), &recent, 10);
	assert_eq!(fresh.len(), 15);
	assert!(fresh.iter().all(|c| !recent.contains(&c.key)));
	// Not enough fresh tracks: all of them are kept.
	assert_eq!(draw_pool(std::slice::from_ref(&p), &recent, 11).len(), 20);
}

/// Game running in the engine, started by Arthur (UID u1) on playlist `id`.
fn running_game(st: &AppState, id: &str, source: &str) {
	let pool = (0..5)
		.map(|i| Candidate {
			playlist_name: "Années 80".into(),
			info: track(&format!("A{} - T{}", i, i)),
			key: format!("t{}|a{}", i, i),
		})
		.collect();
	let settings = engine::Settings {
		playlists: vec![(id.into(), "Années 80".into())],
		source_urls: vec![crate::library::canonical_url(source)],
		rounds: 3,
		round_secs: 30,
		reveal_secs: 5,
		lobby_secs: 120,
	};
	let launcher = engine::Launcher { key: PlayerKey::Uid("u1".into()), name: "Arthur".into() };
	st.blind.lock().start(settings, pool, launcher, Instant::now(), now_ms(), Lang::Fr).unwrap();
}

#[tokio::test]
async fn refusals_during_game() {
	let (st, _rx) = test_state("blind-refusals");
	let _ = std::fs::create_dir_all(std::env::temp_dir().join(format!("tsmb-web-blind-refusals-{}", std::process::id())));
	online(&st, vec![arthur(1)]);
	let tok = "d".repeat(64);
	open(&st, &tok, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let url = "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M";
	let id = playlist(&st, url, &["A - Un", "B - Deux", "C - Trois"]);
	let other = playlist(&st, "https://www.youtube.com/playlist?list=PLx", &["D - Quatre"]);
	// No game: content visible, nothing is refused.
	let res = playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
	assert_eq!(res.status(), StatusCode::OK);
	let res = blind_skip(State(st.clone()), cookie(&tok), axum::body::Bytes::new()).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::CONFLICT, "no_game".into()));
	let res = blind_skip(State(st.clone()), cookie(&tok), axum::body::Bytes::from_static(br#"{"round":"un"}"#)).await;
	assert_eq!((res.status(), body_json(res).await["code"].clone()), (StatusCode::BAD_REQUEST, "invalid".into()));
	let res =
		blind_skip(State(st.clone()), cookie(&tok), axum::body::Bytes::from_static(br#"{"round":1,"phase":"round"}"#)).await;
	assert_eq!(res.status(), StatusCode::CONFLICT, "body recognised, still no game");

	running_game(&st, &id, url);
	let code = |res: Response| async move { (res.status(), body_json(res).await["code"].clone()) };
	let res = playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
	assert_eq!(code(res).await, (StatusCode::LOCKED, "locked".into()));
	let res = playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(other.clone())).await;
	assert_eq!(res.status(), StatusCode::OK, "other playlist readable");
	let res = lyrics_handler(State(st.clone()), cookie(&tok)).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()));
	let body = JsonBody(ImportBody { urls: vec![format!("{}?si=abc", url)], name: None });
	let res = playlists_import(State(st.clone()), cookie(&tok), body).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()), "same canonical link");
	let res = playlist_delete(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()));
	let res = playlist_sync(State(st.clone()), cookie(&tok), axum::extract::Path(id.clone())).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()), "resync refused");
	let res = playlist_sync(State(st.clone()), cookie(&tok), axum::extract::Path("ffffffffffff".into())).await;
	assert_eq!(res.status(), StatusCode::NOT_FOUND);
	for a in [
		serde_json::json!({ "action": "pause" }),
		serde_json::json!({ "action": "skip" }),
		serde_json::json!({ "action": "seek", "id": 1, "position": 30 }),
	] {
		let res = action(State(st.clone()), cookie(&tok), JsonBody(serde_json::from_value(a).unwrap())).await;
		assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()));
	}
	let res = blind_leaderboard_reset(State(st.clone()), cookie(&tok)).await;
	assert_eq!(res.status(), StatusCode::FORBIDDEN, "reserved for the password");
	let pw = "e".repeat(64);
	open(&st, &pw, SessionKind::Password);
	let res = blind_leaderboard_reset(State(st.clone()), cookie(&pw)).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "blindtest_running".into()));

	// Game view: the starter is registered and can control the game.
	let v = body_json(blind_get(State(st.clone()), cookie(&tok)).await).await;
	assert_eq!((v["phase"].clone(), v["can_play"].clone(), v["can_control"].clone()), ("lobby".into(), true.into(), true.into()));
	assert_eq!(v["me"]["name"], "Arthur");
	// Guess while in the lobby.
	let res = blind_guess(State(st.clone()), cookie(&tok), JsonBody(GuessBody { text: "un".into() })).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "not_round".into()));
	// Joining from the password session.
	let res = blind_join(State(st.clone()), cookie(&pw), JsonBody(JoinBody { name: "Merlin".into() })).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert_eq!(body_json(res).await["message"], "Tu joues sous le nom « Merlin ».");
	let res = blind_join(State(st.clone()), cookie(&pw), JsonBody(JoinBody { name: "arthur".into() })).await;
	assert_eq!(code(res).await, (StatusCode::CONFLICT, "name_taken".into()));
	// Summary in /api/state.
	st.snapshot.write().unwrap().blindtest = st.blind.lock().brief();
	let v = body_json(state_handler(State(st.clone()), cookie(&tok)).await).await;
	assert_eq!(v["blindtest"]["phase"], "lobby");
	assert_eq!(v["blindtest"]["playlists"], serde_json::json!([id]));
	assert!(v["blindtest"].get("round_secs").is_none());
}

#[tokio::test]
async fn video_controls_in_channel() {
	let (st, rx) = test_state("video-controls");
	*st.cfg.write().unwrap() = Arc::new(Config {
		bot: crate::config::BotConfig { admins: vec!["another".into()], ..Default::default() },
		..Default::default()
	});
	let ts = "b".repeat(64);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let pause = || JsonBody(serde_json::from_value(serde_json::json!({"action":"pause","session":"a"})).unwrap());
	online(&st, vec![arthur(2)]);
	let res = video_control(State(st.clone()), cookie(&ts), pause()).await;
	assert_eq!(body_json(res).await["code"], "not_in_channel");
	online(&st, vec![arthur(1)]);
	let bot = answer_next(rx);
	assert_eq!(video_control(State(st.clone()), cookie(&ts), pause()).await.status(), StatusCode::OK);
	assert!(matches!(bot.await.unwrap(),Some(WebCmd::VideoControl{session:Some(s),action:VideoAction::Pause}) if s=="a"));
	for (starter, allowed) in [("u1", true), ("another", false)] {
		st.snapshot.write().unwrap().video = Some(VideoStatus { starter: Some(starter.into()), ..Default::default() });
		let v = body_json(state_handler(State(st.clone()), cookie(&ts)).await).await;
		assert_eq!(v["video"]["can_manage"], allowed);
		assert!(v["video"].get("starter").is_none());
	}
	for bad in [
		serde_json::json!({"action":"seek","position_ms":10}),
		serde_json::json!({"action":"seek","session":"a","position_ms":-1}),
	] {
		assert!(serde_json::from_value::<VideoControl>(bad).is_err());
	}
}

/// Seek: passed to the bot with the target track; rights follow the channel rule.
#[tokio::test]
async fn seek_action() {
	let (st, rx) = test_state("seek");
	online(&st, vec![arthur(2)]);
	let pw = "a".repeat(64);
	open(&st, &pw, SessionKind::Password);
	let bot = answer_next(rx);
	let a = serde_json::json!({ "action": "seek", "id": 7, "position": 83 });
	let res = action(State(st.clone()), cookie(&pw), JsonBody(serde_json::from_value(a.clone()).unwrap())).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert!(matches!(bot.await.unwrap(), Some(WebCmd::Seek { id: 7, secs: 83 })));
	// Outside the bot's channel: refused before reaching the bot.
	let ts = "b".repeat(64);
	open(&st, &ts, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let res = action(State(st.clone()), cookie(&ts), JsonBody(serde_json::from_value(a).unwrap())).await;
	assert_eq!(body_json(res).await["code"], "not_in_channel");
	assert!(serde_json::from_value::<Action>(serde_json::json!({ "action": "seek", "id": 7, "position": -3 })).is_err());
}

#[tokio::test]
async fn leaderboard_route() {
	let (st, _rx) = test_state("blind-leader");
	let tok = "f".repeat(64);
	open(&st, &tok, SessionKind::Password);
	let res = blind_leaderboard(State(st.clone()), cookie(&tok), axum::extract::Query(StatsQuery { days: Some(0) })).await;
	assert_eq!(res.status(), StatusCode::OK);
	let v = body_json(res).await;
	assert_eq!((v["days"].clone(), v["games"].clone()), (1.into(), 0.into()));
	let res = blind_leaderboard_reset(State(st.clone()), cookie(&tok)).await;
	assert_eq!(body_json(res).await["message"], "Classement remis à zéro (une copie est gardée).");
}

/// Load: 8 tasks poll the game and the state while another one plays the bot loop (engine tick,
/// then publication): no request waits more than 100 ms.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn polling_under_load() {
	let (st, _rx) = test_state("blind-load");
	online(&st, vec![arthur(1)]);
	let tok = "a1".repeat(32);
	open(&st, &tok, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	running_game(&st, "0123456789ab", "");
	let until = Instant::now() + Duration::from_secs(2);
	let bot = {
		let st = st.clone();
		tokio::task::spawn_blocking(move || {
			let uids: std::collections::HashSet<String> = ["u1".to_string()].into_iter().collect();
			while Instant::now() < until {
				let input =
					engine::TickInput { connected: true, listeners: Some(1), uids_in_channel: &uids, excerpt_events: vec![] };
				let _ = st.blind.lock().tick(Instant::now(), now_ms(), input);
				let brief = st.blind.lock().brief();
				let mut snap = st.snapshot.read().unwrap().clone();
				snap.blindtest = brief;
				*st.snapshot.write().unwrap() = snap;
				std::thread::sleep(Duration::from_millis(20));
			}
		})
	};
	let mut pollers = Vec::new();
	for i in 0..8 {
		let st = st.clone();
		let tok = tok.clone();
		pollers.push(tokio::spawn(async move {
			let mut worst = Duration::ZERO;
			let mut n = 0;
			while Instant::now() < until {
				let t = Instant::now();
				let res = if i % 2 == 0 {
					blind_get(State(st.clone()), cookie(&tok)).await
				} else {
					state_handler(State(st.clone()), cookie(&tok)).await
				};
				assert_eq!(res.status(), StatusCode::OK);
				worst = worst.max(t.elapsed());
				n += 1;
				tokio::task::yield_now().await;
			}
			(worst, n)
		}));
	}
	for p in pollers {
		let (worst, n) = p.await.unwrap();
		assert!(n > 10, "too few requests ({})", n);
		assert!(worst < Duration::from_millis(100), "request took {:?}", worst);
	}
	bot.await.unwrap();
}

/// The real router, served over HTTP: path parameters reach their handlers, other paths fall
/// back to the dashboard pages (route syntax errors would panic when the router is built).
#[tokio::test]
async fn router_paths() {
	let (st, _rx) = test_state("router");
	let tok = "e".repeat(64);
	open(&st, &tok, SessionKind::Password);
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let base = format!("http://{}", listener.local_addr().unwrap());
	let app = router(st.clone()).into_make_service_with_connect_info::<SocketAddr>();
	let server = tokio::spawn(async move { axum::serve(listener, app).await });
	let http = reqwest::Client::builder().no_proxy().build().unwrap();
	let auth = format!("{}={}", COOKIE, tok);
	let get = |path: &str| http.get(format!("{}{}", base, path)).header("cookie", &auth).send();

	// No Accept-Language: the bot language (English by default).
	let res = get("/api/playlists/ffffffffffff").await.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::NOT_FOUND);
	assert_eq!(res.json::<serde_json::Value>().await.unwrap()["error"], "Playlist not found.");
	let res = http
		.post(format!("{}/api/playlists/ffffffffffff/rename", base))
		.header("cookie", &auth)
		.json(&serde_json::json!({ "name": "x" }))
		.send()
		.await
		.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::NOT_FOUND);
	assert_eq!(res.json::<serde_json::Value>().await.unwrap()["ok"], false);
	// Data after the JSON document is ignored, as before axum 0.8.
	let res = http
		.post(format!("{}/api/playlists/ffffffffffff/rename", base))
		.header("cookie", &auth)
		.header("accept-language", "fr-CH, fr;q=0.9, en;q=0.8")
		.header("content-type", "application/json")
		.body(r#"{"name":"x"} x"#)
		.send()
		.await
		.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::NOT_FOUND);
	assert_eq!(res.json::<serde_json::Value>().await.unwrap()["error"], "Playlist introuvable.");
	let res = http
		.post(format!("{}/api/playlists/ffffffffffff/restore", base))
		.header("cookie", &auth)
		.json(&serde_json::json!({ "key": "url:x" }))
		.send()
		.await
		.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::NOT_FOUND);
	// Wrong method on a route with a parameter.
	assert_eq!(get("/api/playlists/ffffffffffff/sync").await.unwrap().status(), reqwest::StatusCode::METHOD_NOT_ALLOWED);
	// No route: the dashboard fallback answers with an empty 404 for the API.
	let res = get("/api/playlists/a/b").await.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::NOT_FOUND);
	assert_eq!(res.text().await.unwrap(), "");
	let res = get("/").await.unwrap();
	assert_eq!(res.status(), reqwest::StatusCode::OK);
	assert_eq!(res.headers()["x-frame-options"], "DENY");
	assert_eq!(get("/api/stats?days=7").await.unwrap().status(), reqwest::StatusCode::OK);
	// Merging members: wired, and refused from another site.
	let merge = |origin: &str| {
		http.post(format!("{}/api/stats/merge", base))
			.header("cookie", &auth)
			.header("origin", origin)
			.json(&serde_json::json!({ "from": "x", "into": "y" }))
			.send()
	};
	assert_eq!(merge(&base).await.unwrap().status(), reqwest::StatusCode::BAD_REQUEST);
	assert_eq!(merge("http://ailleurs.example").await.unwrap().status(), reqwest::StatusCode::FORBIDDEN);
	// The merge tools of the Settings page, and accepting suggestions.
	assert_eq!(get("/api/stats/members").await.unwrap().status(), reqwest::StatusCode::OK);
	let accept = |origin: &str| {
		http.post(format!("{}/api/stats/suggestions/accept", base))
			.header("cookie", &auth)
			.header("origin", origin)
			.json(&serde_json::json!({ "pairs": [{ "from": "x", "into": "y" }] }))
			.send()
	};
	assert_eq!(accept(&base).await.unwrap().status(), reqwest::StatusCode::BAD_REQUEST);
	assert_eq!(accept("http://ailleurs.example").await.unwrap().status(), reqwest::StatusCode::FORBIDDEN);
	server.abort();
}

/// Merging two members of the statistics, and undoing it: password session and listed
/// administrators only, by opaque identifiers; no TeamSpeak identity ever reaches the page.
#[tokio::test]
async fn stats_merge_routes() {
	const U1: &str = "QXJ0aHVyU2VjcmV0SWRlbnRpdHk9";
	let dir = std::env::temp_dir().join(format!("tsmb-web-{}-{}", "merge", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap();
	let (st, _rx) = test_state("merge");
	let entry = |t: u64, by: &str, uid: Option<&str>| crate::stats::Entry {
		skipped_ms: 0,
		skipped_segments: 0,
		video: None,
		t,
		title: format!("Titre {}", t),
		link: None,
		src: "youtube".into(),
		by: by.into(),
		secs: 60,
		dur: Some(100),
		end: "fini".into(),
		listeners: Some(1),
		heard: [(by.to_string(), 60)].into(),
		skipped_by: None,
		by_uid: uid.map(str::to_string),
		heard_uid: uid.map(|u| (by.to_string(), u.to_string())).into_iter().collect(),
		skipped_uid: None,
	};
	let now = crate::library::now();
	st.history.append(&[entry(now - 300, "Vieux", None), entry(now - 200, "Arthur", Some(U1))]);
	let (pw, member) = ("a".repeat(64), "b".repeat(64));
	open(&st, &pw, SessionKind::Password);
	open(&st, &member, SessionKind::Ts { uid: "u-merlin".into(), name: "Merlin".into() });
	online(&st, vec![arthur(1)]);
	let stats = |tok: &str| {
		let st = st.clone();
		let h = cookie(tok);
		async move {
			let res = stats_get(State(st), h, axum::extract::Query(StatsQuery { days: Some(30) })).await;
			let text = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
			assert!(!text.contains(U1) && !text.contains("u-merlin"), "no identity in {}", text);
			serde_json::from_str::<serde_json::Value>(&text).unwrap()
		}
	};
	// The merge tools: for those who may merge, without any identity either.
	let members = |tok: &str| {
		let st = st.clone();
		let h = cookie(tok);
		async move {
			let res = stats_members(State(st), h).await;
			let status = res.status();
			let text = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
			// A refusal names the member's own identifier, to add it to the administrators.
			assert!(!text.contains(U1) && (status != StatusCode::OK || !text.contains("u-merlin")), "no identity in {}", text);
			(status, serde_json::from_str::<serde_json::Value>(&text).unwrap())
		}
	};
	let v = stats(&pw).await;
	assert_eq!(v["suggestions"], 0, "for those who may merge");
	assert!(v.get("merges").is_none(), "the merges are in the Settings page");
	assert!(stats(&member).await.get("suggestions").is_none(), "not for the others");
	assert_eq!(members(&member).await.0, StatusCode::FORBIDDEN);
	let (code, m) = members(&pw).await;
	assert_eq!((code, &m["merges"], &m["suggestions"]), (StatusCode::OK, &serde_json::json!([]), &serde_json::json!([])));
	assert_eq!(m["members"].as_array().unwrap().len(), 2);
	let id = |v: &serde_json::Value, name: &str| {
		v["users"].as_array().unwrap().iter().find(|u| u["name"] == name).unwrap()["id"].as_str().unwrap().to_string()
	};
	let (old, arthur_id) = (id(&v, "Vieux"), id(&v, "Arthur"));
	assert_eq!(v["users"].as_array().unwrap().len(), 2);
	let merge = |tok: &str, from: &str, into: &str| {
		let body = JsonBody(MergeBody { from: from.into(), into: into.into() });
		let st = st.clone();
		let h = cookie(tok);
		async move {
			let res = stats_merge(State(st), h, body).await;
			(res.status(), body_json(res).await)
		}
	};
	// A member (even with an empty administrator list) may not.
	assert_eq!(merge(&member, &old, &arthur_id).await.0, StatusCode::FORBIDDEN);
	assert_eq!(merge(&pw, "XYZ", &arthur_id).await.0, StatusCode::BAD_REQUEST);
	assert_eq!(
		merge(&pw, &old, &old).await,
		(StatusCode::BAD_REQUEST, serde_json::json!({ "ok": false, "error": "C'est déjà le même membre." }))
	);
	let (code, v) = merge(&pw, "0123456789abcdef", &arthur_id).await;
	assert_eq!(
		(code, v["error"].as_str()),
		(StatusCode::NOT_FOUND, Some("Ce membre n'est plus dans les statistiques : recharge la page."))
	);
	let (code, v) = merge(&pw, &old, &arthur_id).await;
	assert_eq!(
		(code, v["message"].as_str()),
		(StatusCode::OK, Some("« Vieux » et « Arthur » ne font plus qu'un, sous le nom « Arthur »."))
	);
	let v = stats(&pw).await;
	let users = v["users"].as_array().unwrap();
	assert_eq!(users.len(), 1);
	assert_eq!((users[0]["name"].clone(), users[0]["requested"].clone()), ("Arthur".into(), 2.into()));
	assert_eq!(users[0]["aka"], serde_json::json!(["Vieux"]));
	let m = members(&pw).await.1;
	let merges = m["merges"].as_array().unwrap();
	assert_eq!((merges[0]["from"].clone(), merges[0]["into"].clone()), ("Vieux".into(), "Arthur".into()));
	assert_eq!((merges[0]["from_linked"].clone(), merges[0]["into_linked"].clone()), (false.into(), true.into()));
	assert_eq!(merges[0]["shown"], "Arthur");
	assert_eq!(merges[0]["id"], old.as_str(), "undone by the identifier of the merged member");
	// Merged already: no longer a member of its own.
	assert_eq!(merge(&pw, &old, &arthur_id).await.0, StatusCode::NOT_FOUND);
	// Undo, in English.
	let unmerge = |tok: &str, id: &str, h: Option<HeaderMap>| {
		let body = JsonBody(UnmergeBody { id: id.into() });
		let st = st.clone();
		let h = h.unwrap_or_else(|| cookie(tok));
		async move {
			let res = stats_unmerge(State(st), h, body).await;
			(res.status(), body_json(res).await)
		}
	};
	assert_eq!(unmerge(&member, &old, None).await.0, StatusCode::FORBIDDEN);
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, pw)), ("accept-language", "en")]);
	let (code, v) = unmerge(&pw, &old, Some(en.clone())).await;
	assert_eq!((code, v["message"].as_str()), (StatusCode::OK, Some("\"Vieux\" counts separately again.")));
	let (code, v) = unmerge(&pw, &old, Some(en)).await;
	assert_eq!(
		(code, v["error"].as_str()),
		(StatusCode::NOT_FOUND, Some("This member is no longer in the statistics: reload the page."))
	);
	assert_eq!(stats(&pw).await["users"].as_array().unwrap().len(), 2);
	assert!(crate::people::People::load(&dir).directory().merge_list.is_empty(), "saved");
	// The identity into the nickname this time, then the statistics are reset: the merge is kept,
	// named as it was made.
	let (code, v) = merge(&pw, &arthur_id, &old).await;
	assert_eq!(
		(code, v["message"].as_str()),
		(StatusCode::OK, Some("« Arthur » et « Vieux » ne font plus qu'un, sous le nom « Arthur »."))
	);
	assert_eq!(stats_reset(State(st.clone()), cookie(&pw)).await.status(), StatusCode::OK);
	assert_eq!(stats(&pw).await["users"], serde_json::json!([]));
	let v = members(&pw).await.1;
	let m = &v["merges"][0];
	assert_eq!((m["from"].as_str(), m["into"].as_str(), m["shown"].as_str()), (Some("Arthur"), Some("Vieux"), Some("Vieux")));
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, pw)), ("accept-language", "en")]);
	let (code, v) = unmerge(&pw, &arthur_id, Some(en)).await;
	assert_eq!((code, v["message"].as_str()), (StatusCode::OK, Some("\"Arthur\" counts separately again.")));
	// The same nickname on both sides (two identities used it, and older plays): the older plays
	// are marked, when merged and when undone.
	const U2: &str = "R2F1dmFpblNlY29uZElkZW50aXR5";
	const U3: &str = "R2F1dmFpblRoaXJkSWRlbnRpdHk9";
	st.history.append(&[
		entry(now - 100, "Gauvain", None),
		entry(now - 90, "Gauvain", Some(U2)),
		entry(now - 80, "Gauvain", Some(U3)),
	]);
	let v = stats(&pw).await;
	let gauvain = |linked: bool| {
		v["users"].as_array().unwrap().iter().find(|u| u["name"] == "Gauvain" && u["linked"] == linked).unwrap()["id"]
			.as_str()
			.unwrap()
			.to_string()
	};
	let (old, ident) = (gauvain(false), gauvain(true));
	let (code, v) = merge(&pw, &old, &ident).await;
	assert_eq!(
		(code, v["message"].as_str()),
		(StatusCode::OK, Some("« Gauvain (anciennes écoutes) » et « Gauvain » ne font plus qu'un, sous le nom « Gauvain »."))
	);
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, pw)), ("accept-language", "en")]);
	let (code, v) = unmerge(&pw, &old, Some(en)).await;
	assert_eq!((code, v["message"].as_str()), (StatusCode::OK, Some("\"Gauvain (older plays)\" counts separately again.")));
	// Older plays of a nickname one identity uses now: suggested, never merged by themselves.
	const U4: &str = "Qm9ob3J0SWRlbnRpdHlRdWF0cmU9";
	const U5: &str = "WXZhaW5JZGVudGl0eUNpbnE9PT0=";
	st.history.append(&[entry(now - 70, "Bohort", None), entry(now - 60, "Bohort", None), entry(now - 50, "Bohort", Some(U4))]);
	assert_eq!(stats(&pw).await["suggestions"], 1);
	let m = members(&pw).await.1;
	let s = &m["suggestions"][0];
	assert_eq!(
		(s["from"]["name"].as_str(), s["from"]["linked"].as_bool(), s["from"]["requested"].as_u64()),
		(Some("Bohort"), Some(false), Some(2))
	);
	assert_eq!((s["into"]["name"].as_str(), s["into"]["linked"].as_bool()), (Some("Bohort"), Some(true)));
	// When the older plays end and since when the member uses the nickname: told to the admin.
	assert_eq!((s["from"]["first_seen"].as_u64(), s["from"]["last_seen"].as_u64()), (Some(now - 70), Some(now - 60)));
	assert_eq!(s["since"].as_u64(), Some(now - 50));
	assert!(!m.to_string().contains(U4));
	let (old, ident) = (s["from"]["id"].as_str().unwrap().to_string(), s["into"]["id"].as_str().unwrap().to_string());
	let accept = |tok: &str, pairs: serde_json::Value| {
		let body = JsonBody(serde_json::from_value::<AcceptBody>(serde_json::json!({ "pairs": pairs })).unwrap());
		let st = st.clone();
		let h = cookie(tok);
		async move {
			let res = stats_suggestions_accept(State(st), h, body).await;
			(res.status(), body_json(res).await)
		}
	};
	let pair = serde_json::json!([{ "from": old, "into": ident }]);
	assert_eq!(accept(&member, pair.clone()).await.0, StatusCode::FORBIDDEN);
	assert_eq!(accept(&pw, serde_json::json!([])).await.0, StatusCode::BAD_REQUEST);
	assert_eq!(accept(&pw, serde_json::json!([{ "from": "XYZ", "into": ident }])).await.0, StatusCode::BAD_REQUEST);
	let (code, v) = accept(&pw, serde_json::json!([{ "from": old, "into": arthur_id }])).await;
	assert_eq!(
		(code, v["error"].as_str()),
		(StatusCode::NOT_FOUND, Some("Ces suggestions ont changé entre-temps : recharge la page.")),
		"not as the page showed it"
	);
	// One pair no longer suggested among valid ones: nothing is merged, the page is to be reloaded.
	let stale = serde_json::json!([{ "from": old, "into": ident }, { "from": "0123456789abcdef", "into": "fedcba9876543210" }]);
	let (code, v) = accept(&pw, stale).await;
	assert_eq!(
		(code, v["error"].as_str()),
		(StatusCode::NOT_FOUND, Some("Ces suggestions ont changé entre-temps : recharge la page.")),
		"all or nothing"
	);
	assert_eq!(stats(&pw).await["suggestions"], 1, "nothing merged");
	// More than can ever be merged: told so, not an unexplained refusal.
	let many: Vec<serde_json::Value> =
		(0..=crate::people::MAX_MERGES).map(|i| serde_json::json!({ "from": format!("{:016x}", i), "into": ident })).collect();
	let (code, v) = accept(&pw, serde_json::Value::Array(many)).await;
	assert_eq!(
		(code, v["error"].as_str()),
		(StatusCode::CONFLICT, Some("Trop de membres fusionnés (10\u{202f}000 au maximum) : sépare-en d'abord."))
	);
	let (code, v) = accept(&pw, pair.clone()).await;
	assert_eq!(
		(code, v["message"].as_str()),
		(StatusCode::OK, Some("Les anciennes écoutes de « Bohort » comptent maintenant pour « Bohort »."))
	);
	assert_eq!(stats(&pw).await["suggestions"], 0);
	let m = members(&pw).await.1;
	let bohort: Vec<_> = m["members"].as_array().unwrap().iter().filter(|u| u["name"] == "Bohort").collect();
	assert_eq!((bohort.len(), bohort[0]["requested"].as_u64(), bohort[0]["linked"].as_bool()), (1, Some(3), Some(true)));
	assert_eq!(m["merges"].as_array().unwrap().last().unwrap()["id"], old.as_str(), "an ordinary merge");
	assert_eq!(accept(&pw, pair).await.0, StatusCode::NOT_FOUND, "accepted already");
	// Undone like any merge; then two at once.
	let (code, v) = unmerge(&pw, &old, None).await;
	assert_eq!((code, v["message"].as_str()), (StatusCode::OK, Some("« Bohort (anciennes écoutes) » compte de nouveau à part.")));
	st.history.append(&[entry(now - 40, "Yvain", None), entry(now - 30, "Yvain", Some(U5))]);
	let m = members(&pw).await.1;
	let pairs: Vec<serde_json::Value> = m["suggestions"]
		.as_array()
		.unwrap()
		.iter()
		.map(|s| serde_json::json!({ "from": s["from"]["id"], "into": s["into"]["id"] }))
		.collect();
	assert_eq!(pairs.len(), 2);
	let en = headers(&[("cookie", &format!("{}={}", COOKIE, pw)), ("accept-language", "en")]);
	let body = JsonBody(serde_json::from_value::<AcceptBody>(serde_json::json!({ "pairs": pairs })).unwrap());
	let res = stats_suggestions_accept(State(st.clone()), en, body).await;
	assert_eq!(
		(res.status(), body_json(res).await["message"].clone()),
		(StatusCode::OK, "2 older nicknames merged with their member.".into())
	);
	assert_eq!(members(&pw).await.1["suggestions"], serde_json::json!([]));
	assert_eq!(crate::people::People::load(&dir).directory().merge_list.len(), 2, "saved");
	let _ = std::fs::remove_dir_all(&dir);
}

/// Taking the playing track out of its playlist: the viewer sees which playlist it comes from
/// (author's nickname only), the action needs the channel and the right to edit that playlist, and
/// those who may edit it can put the track back. Nothing of it shows during a blind test.
#[tokio::test]
async fn dislike_and_restore() {
	let (st, rx) = test_state("dislike");
	let _ = std::fs::create_dir_all(std::env::temp_dir().join(format!("tsmb-web-dislike-{}", std::process::id())));
	set_admins(&st, &["autre"]);
	online(&st, vec![arthur(1)]);
	let tok = "a1".repeat(32);
	open(&st, &tok, SessionKind::Ts { uid: "u1".into(), name: "Arthur".into() });
	let mine_url = "https://www.youtube.com/playlist?list=PLdislike";
	let mine = playlist_by(&st, mine_url, "La mienne", Some(("u1", "Arthur")));
	let theirs = playlist_by(&st, "https://www.youtube.com/playlist?list=PLother", "Celle de Perceval", Some(("u2", "Perceval")));
	let set_current = |playlist: Option<&str>| {
		st.snapshot.write().unwrap().current =
			Some(TrackView { id: 5, title: "A - Un".into(), playlist: playlist.map(str::to_string), ..Default::default() });
	};
	let state = || async { body_json(state_handler(State(st.clone()), cookie(&tok)).await).await };
	let dislike = || JsonBody(serde_json::from_value::<Action>(serde_json::json!({ "action": "dislike", "id": 5 })).unwrap());
	let code = |res: Response| async move {
		let status = res.status();
		let v = body_json(res).await;
		(status, v["code"].clone(), v["error"].clone())
	};

	// Someone else's playlist: shown, without any UID; refused before reaching the bot.
	set_current(Some(&theirs));
	let res = state_handler(State(st.clone()), cookie(&tok)).await;
	let raw = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
	assert!(!raw.contains("\"u2\""), "UID sent: {}", raw);
	let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
	assert_eq!(
		v["origin"],
		serde_json::json!({ "id": theirs, "name": "Celle de Perceval", "added_by": { "name": "Perceval" }, "mine": false })
	);
	assert_eq!(v["current"]["playlist"], theirs.as_str());
	let (status, c, e) = code(action(State(st.clone()), cookie(&tok), dislike()).await).await;
	assert_eq!((status, c), (StatusCode::FORBIDDEN, "forbidden".into()));
	assert_eq!(e, "Réservé aux administrateurs du bot et à Perceval, qui a ajouté cette playlist.");
	// Their own playlist: passed to the bot with the track id they saw.
	set_current(Some(&mine));
	assert_eq!(state().await["origin"]["mine"], true);
	let bot = answer_next(rx);
	assert_eq!(action(State(st.clone()), cookie(&tok), dislike()).await.status(), StatusCode::OK);
	assert!(matches!(bot.await.unwrap(), Some(WebCmd::Dislike { id: 5 })));
	// Outside the bot's channel: like skipping.
	online(&st, vec![arthur(2)]);
	assert_eq!(code(action(State(st.clone()), cookie(&tok), dislike()).await).await.1, "not_in_channel");
	online(&st, vec![arthur(1)]);
	// A track not queued from a saved playlist: no origin.
	set_current(None);
	assert!(state().await["origin"].is_null());
	assert!(state().await["current"].get("playlist").is_none());

	// Removed tracks: listed with the playlist (nickname only), put back by those who may edit it.
	for id in [&mine, &theirs] {
		st.library.remove_track(id, &track("A - Un"), "Perceval", Lang::Fr).unwrap();
	}
	let key = crate::library::track_key(&track("A - Un"));
	let v = body_json(playlist_get(State(st.clone()), cookie(&tok), axum::extract::Path(mine.clone())).await).await;
	assert_eq!((v["tracks"].as_array().unwrap().len(), v["removed"][0]["key"].clone()), (1, key.clone().into()));
	assert_eq!((v["removed"][0]["by"].clone(), v["removed"][0]["track"]["title"].clone()), ("Perceval".into(), "A - Un".into()));
	let restore = |id: &str, key: &str| {
		playlist_restore(
			State(st.clone()),
			cookie(&tok),
			axum::extract::Path(id.to_string()),
			JsonBody(RestoreBody { key: key.into() }),
		)
	};
	let (status, c, _) = code(restore(&theirs, &key).await).await;
	assert_eq!((status, c), (StatusCode::FORBIDDEN, "forbidden".into()));
	assert_eq!(st.library.get(&theirs).unwrap().removed.len(), 1);
	let (status, _, e) = code(restore(&mine, "url:https://exemple.fr/autre.mp3").await).await;
	assert_eq!((status, e), (StatusCode::BAD_REQUEST, "Ce titre n'est plus dans la liste des titres retirés.".into()));
	assert_eq!(restore(&mine, &"x".repeat(3000)).await.status(), StatusCode::BAD_REQUEST);
	assert_eq!(restore("ffffffffffff", &key).await.status(), StatusCode::NOT_FOUND);
	let res = restore(&mine, &key).await;
	assert_eq!(res.status(), StatusCode::OK);
	assert_eq!(body_json(res).await["message"], "« A - Un » est de nouveau dans « La mienne ».");
	assert_eq!(st.library.get(&mine).unwrap().tracks[0].title, "A - Un");

	// Blind test running on that playlist: no origin, action and restoring refused.
	st.library.remove_track(&mine, &track("A - Un"), "Arthur", Lang::Fr).unwrap();
	set_current(Some(&mine));
	running_game(&st, &mine, mine_url);
	st.snapshot.write().unwrap().blindtest = st.blind.lock().brief();
	assert!(state().await["origin"].is_null());
	let (status, c, _) = code(action(State(st.clone()), cookie(&tok), dislike()).await).await;
	assert_eq!((status, c), (StatusCode::CONFLICT, "blindtest_running".into()));
	let (status, c, _) = code(restore(&mine, &key).await).await;
	assert_eq!((status, c), (StatusCode::CONFLICT, "blindtest_running".into()));
}
