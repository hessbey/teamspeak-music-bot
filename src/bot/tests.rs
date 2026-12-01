use super::*;
use crate::config::BotConfig;
use axum::http::StatusCode;

const BOT_CHAN: u64 = 1;
const OTHER_CHAN: u64 = 2;

fn member(uid: &str) -> Requester {
	Requester { name: "Arthur".into(), uid: Some(uid.into()), notify: Some(Notify { clid: 7, uid: Some(uid.into()) }) }
}

/// Live state: the requester has a client in each of the given channels.
fn live(channels: &[u64]) -> Live {
	Live { channel: BOT_CHAN, channel_name: "Taverne".into(), requester_channels: channels.to_vec() }
}

/// TeamSpeak UIDs use the standard alphabet with padding: the stored UIDs (sessions, playlists,
/// statistics, admin list) must keep matching.
#[test]
fn uid_encoding() {
	let uid: Vec<u8> = (0u8..20).map(|i| i.wrapping_mul(37).wrapping_add(0xf8)).collect();
	assert_eq!(B64.encode(&uid), "+B1CZ4yx1vsgRWqPtNn+I0htkrc=");
	assert_eq!(B64.encode([0xfb, 0xff, 0xbf]), "+/+/");
	assert_eq!(B64.encode(b"ab"), "YWI=");
}

#[test]
fn who_hears_the_bot() {
	let all = Listening::default();
	assert!(all.hears(true), "sound on, present: counts");
	assert!(!all.hears(false), "bot without talk power: nobody hears it");
	assert!(!Listening { output_muted: true, ..all }.hears(true), "sound muted");
	assert!(!Listening { output_disabled: true, ..all }.hears(true), "audio output disabled");
	assert!(!Listening { away: true, ..all }.hears(true), "absent");
	assert!(!Listening { output_muted: true, output_disabled: true, away: true }.hears(true));
}

fn admins(list: &[&str]) -> BotConfig {
	BotConfig { admins: list.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

fn code(r: std::result::Result<(), WebError>) -> Option<&'static str> {
	match r {
		Ok(()) => None,
		Err(e) => Some(e.code.expect("error without a code")),
	}
}

#[test]
fn channel_rule_for_every_alias() {
	for list in [
		CMD_PLAY,
		CMD_PLAYNEXT,
		CMD_SKIP,
		CMD_PAUSE,
		CMD_RESUME,
		CMD_STOP,
		CMD_CLEAR,
		CMD_SHUFFLE,
		CMD_REMOVE,
		CMD_LOOP,
		CMD_PLAYLIST,
	] {
		for &alias in list {
			assert!(channel_rule_applies(alias, ""), "{} without argument", alias);
			assert!(channel_rule_applies(alias, "3"), "{} with argument", alias);
		}
	}
	for &alias in CMD_VOLUME {
		assert!(channel_rule_applies(alias, "50"), "{} 50", alias);
		assert!(channel_rule_applies(alias, "+10"), "{} +10", alias);
		// Without an argument: shows the volume, outside the rule.
		assert!(!channel_rule_applies(alias, ""), "{} without argument", alias);
		assert!(!channel_rule_applies(alias, "   "), "{} with spaces", alias);
	}
	for list in [CMD_NP, CMD_QUEUE, CMD_LYRICS, CMD_PLAYLISTS, CMD_STATS, CMD_UID, CMD_HELP, CMD_JOIN, CMD_IMPORT, CMD_LOGIN] {
		for &alias in list {
			assert!(!channel_rule_applies(alias, ""), "{} outside the rule", alias);
			assert!(!channel_rule_applies(alias, "x"), "{} x outside the rule", alias);
		}
	}
	assert!(!channel_rule_applies("inconnue", ""));
}

#[test]
fn aliases_are_unique() {
	let lists = [
		CMD_PLAY,
		CMD_PLAYNEXT,
		CMD_SKIP,
		CMD_PAUSE,
		CMD_RESUME,
		CMD_SHUFFLE,
		CMD_REMOVE,
		CMD_LOOP,
		CMD_PLAYLIST,
		CMD_STOP,
		CMD_CLEAR,
		CMD_VOLUME,
		CMD_JOIN,
		CMD_IMPORT,
		CMD_LOGIN,
		CMD_NP,
		CMD_QUEUE,
		CMD_LYRICS,
		CMD_PLAYLISTS,
		CMD_STATS,
		CMD_UID,
		CMD_HELP,
	];
	let mut seen = std::collections::HashSet::new();
	for list in lists {
		for &alias in list {
			assert!(seen.insert(alias), "duplicate alias: {}", alias);
			// Commands are compared in lowercase.
			assert_eq!(alias, alias.to_lowercase());
		}
	}
}

#[test]
fn admin_and_heavy_lists() {
	for c in ["stop", "arrêt", "vider", "vol", "summon"] {
		assert!(is_cmd(ADMIN_CMDS, c), "{}", c);
	}
	// Importing a playlist: open to everyone (updating it stays with its author and administrators).
	for c in ["play", "skip", "connexion", "np", "import", "importer"] {
		assert!(!is_cmd(ADMIN_CMDS, c), "{}", c);
	}
	for c in ["lyrics", "paroles", "stat", "q", "liste", "?", "commandes", "lib", "bibliothèque", "import"] {
		assert!(is_cmd(HEAVY_CMDS, c), "{}", c);
	}
	assert!(!is_cmd(HEAVY_CMDS, "play"));
}

#[test]
fn refusal_texts() {
	assert_eq!(
		channel_refusal("Taverne", true, "!"),
		"[color=red]Tu dois être dans mon canal « Taverne » pour contrôler la musique.[/color] Tape !join pour me \
		 faire venir dans le tien."
	);
	assert_eq!(
		channel_refusal("Taverne", false, "!"),
		"[color=red]Tu dois être dans mon canal « Taverne » pour contrôler la musique.[/color] Rejoins-le dans \
		 TeamSpeak."
	);
	// Configured prefix, and escaped channel name (no injected BBCode).
	let msg = channel_refusal("[b]Salle[/b]", true, ".");
	assert!(msg.contains("Tape .join"));
	assert!(!msg.contains("[b]Salle"));
	assert!(msg.contains(&escape("[b]Salle[/b]")));
}

#[test]
fn help_mentions_channel_rule_and_login() {
	let h = help_text("!");
	assert!(h.contains("Pour contrôler la musique, il faut être dans le canal du bot."));
	assert!(h.contains("!connexion — reçois en privé un code de connexion au tableau de bord"));
	assert!(h.contains("Blind test : sur le tableau de bord, page « Blind test »."));
}

#[test]
fn require_channel_rules() {
	// Password session: exempt, even with the bot offline.
	let owner = Requester::dashboard();
	assert_eq!(code(require_channel(&owner, None, Lang::Fr)), None);
	assert_eq!(code(require_channel(&owner, Some(&live(&[OTHER_CHAN])), Lang::Fr)), None);
	let m = member("u1");
	assert_eq!(code(require_channel(&m, None, Lang::Fr)), Some("bot_offline"));
	assert_eq!(code(require_channel(&m, Some(&live(&[])), Lang::Fr)), Some("not_in_channel"));
	assert_eq!(code(require_channel(&m, Some(&live(&[OTHER_CHAN])), Lang::Fr)), Some("not_in_channel"));
	assert_eq!(code(require_channel(&m, Some(&live(&[BOT_CHAN])), Lang::Fr)), None);
	// Identity connected twice: one client in the channel is enough.
	assert_eq!(code(require_channel(&m, Some(&live(&[OTHER_CHAN, BOT_CHAN])), Lang::Fr)), None);
	let e = require_channel(&m, Some(&live(&[OTHER_CHAN])), Lang::Fr).unwrap_err();
	assert_eq!(e.status, StatusCode::FORBIDDEN);
	assert!(e.message.contains("« Taverne »"), "{}", e.message);
}

/// Settings whose administrator list contains "u1" (the test administrator).
fn config_edit() -> crate::panel_config::ConfigEdit {
	config_edit_with(&["u1"])
}

fn config_edit_with(admins: &[&str]) -> crate::panel_config::ConfigEdit {
	serde_json::from_value(serde_json::json!({
		"server": { "address": "ts.exemple.fr", "nickname": "Barde", "channel": "" },
		"bot": { "admins": admins }, "audio": {}, "idle": {},
		"tools": { "cookies_file": "", "ytdlp_args": [], "proxy": "", "soundcloud_fallback": false, "youtube_music": true },
		"spotify": { "client_id": "" },
		"dashboard": { "allowed_networks": [], "session_hours": 24 },
	}))
	.unwrap()
}

fn sample_cmds() -> Vec<(&'static str, WebCmd)> {
	let tracks = || crate::resolve::Resolved::default();
	let play = |mode| WebCmd::PlayTracks { name: "P".into(), tracks: vec![], mode, shuffle: false };
	vec![
		("add", WebCmd::Add { tracks: tracks(), front: false }),
		("pause", WebCmd::Pause),
		("resume", WebCmd::Resume),
		("skip", WebCmd::Skip),
		("seek", WebCmd::Seek { id: 1, secs: 30 }),
		("stop", WebCmd::Stop),
		("clear", WebCmd::Clear),
		("shuffle", WebCmd::Shuffle),
		("volume", WebCmd::Volume(40)),
		("loop", WebCmd::Loop(LoopMode::Queue)),
		("remove", WebCmd::Remove(3)),
		("move", WebCmd::Move { id: 3, to: 0 }),
		("join_own", WebCmd::JoinChannel(OTHER_CHAN)),
		("join_elsewhere", WebCmd::JoinChannel(9)),
		("settings", WebCmd::Settings(crate::config::IdleConfig::default())),
		("theme", WebCmd::Ui(crate::config::UiConfig { christmas: true })),
		("apply_config", WebCmd::ApplyConfig(Box::new(config_edit()))),
		("password", WebCmd::SetPasswordHash("x".into())),
		("play_append", play(crate::web::PlayMode::Append)),
		("play_next", play(crate::web::PlayMode::Next)),
		("play_replace", play(crate::web::PlayMode::Replace)),
		("save_queue", WebCmd::SaveQueue("Ma file".into())),
		("send_private", WebCmd::SendPrivate { clid: 7, uid: "u1".into(), text: "x".into() }),
		(
			"blind_start",
			WebCmd::BlindStart {
				settings: blind::Settings::default(),
				pool: vec![],
				key: blind::PlayerKey::Uid("u2".into()),
				name: "Arthur".into(),
			},
		),
		(
			"blind_skip",
			WebCmd::BlindSkip { key: blind::PlayerKey::Uid("u2".into()), name: "Arthur".into(), round: None, phase: None },
		),
		("blind_stop", WebCmd::BlindStop { key: blind::PlayerKey::Uid("u2".into()), name: "Arthur".into() }),
	]
}

/// Command, administrator requester, then expected code in the channel, outside the channel
/// and with the bot offline.
type Row = (&'static str, bool, Option<&'static str>, Option<&'static str>, Option<&'static str>);

/// Re-check by the bot against its live state.
#[test]
fn authorize_matrix() {
	let bot_admin = admins(&["u1"]);
	// Requester in another channel than the bot.
	let away = Some(live(&[OTHER_CHAN]));
	// Requester in the bot's channel, with a second client elsewhere.
	let here = Some(live(&[BOT_CHAN, OTHER_CHAN]));
	let nic = Some("not_in_channel");
	let fb = Some("forbidden");
	let off = Some("bot_offline");
	#[rustfmt::skip]
	let table: &[Row] = &[
		// command, admin, in the channel, outside the channel, bot offline
		("add", false, None, nic, off),
		("pause", false, None, nic, off),
		("resume", false, None, nic, off),
		("skip", false, None, nic, off),
		("seek", false, None, nic, off),
		("shuffle", false, None, nic, off),
		("loop", false, None, nic, off),
		("remove", false, None, nic, off),
		("move", false, None, nic, off),
		("play_append", false, None, nic, off),
		("play_next", false, None, nic, off),
		("stop", false, fb, fb, fb),
		("stop", true, None, nic, off),
		("clear", false, fb, fb, fb),
		("clear", true, None, nic, off),
		("volume", false, fb, fb, fb),
		("volume", true, None, nic, off),
		("play_replace", false, fb, fb, fb),
		("play_replace", true, None, nic, off),
		// `join`: no channel rule, but only to the channel of one of their clients.
		("join_own", false, fb, fb, fb),
		("join_own", true, None, None, off),
		("join_elsewhere", true, fb, fb, off),
		// Saving the queue: everyone, without the channel rule.
		("save_queue", false, None, None, None),
		("save_queue", true, None, None, None),
		// Settings: listed administrators, without the channel rule; dashboard password never.
		("settings", false, fb, fb, fb),
		("settings", true, None, None, None),
		("theme", false, fb, fb, fb),
		("theme", true, None, None, None),
		("apply_config", false, fb, fb, fb),
		("apply_config", true, None, None, None),
		("password", true, fb, fb, fb),
		("send_private", false, None, None, None),
		// Blind test: playing and controlling the game is done from the bot's channel.
		("blind_start", false, None, nic, off),
		("blind_skip", false, None, nic, off),
		("blind_stop", false, None, nic, off),
	];
	let cmds = sample_cmds();
	let cmd = |name: &str| &cmds.iter().find(|(n, _)| *n == name).unwrap().1;
	for &(name, is_admin, inside, outside, offline) in table {
		let by = member(if is_admin { "u1" } else { "u2" });
		let c = cmd(name);
		assert_eq!(
			code(authorize(c, &by, here.as_ref(), &bot_admin, Lang::Fr)),
			inside,
			"{} (admin: {}) in the channel",
			name,
			is_admin
		);
		assert_eq!(
			code(authorize(c, &by, away.as_ref(), &bot_admin, Lang::Fr)),
			outside,
			"{} (admin: {}) outside the channel",
			name,
			is_admin
		);
		assert_eq!(code(authorize(c, &by, None, &bot_admin, Lang::Fr)), offline, "{} (admin: {}) bot offline", name, is_admin);
	}
	// Password session: everything is allowed, everywhere, even with the bot offline.
	let owner = Requester::dashboard();
	for (name, c) in &cmds {
		assert_eq!(code(authorize(c, &owner, away.as_ref(), &bot_admin, Lang::Fr)), None, "{} with the password", name);
		assert_eq!(code(authorize(c, &owner, None, &bot_admin, Lang::Fr)), None, "{} with the password, bot offline", name);
	}
}

/// During a game, commands touching playback or the queue are refused; volume, settings and
/// controlling the game remain allowed.
#[test]
fn refused_while_blind_test_runs() {
	let refused = [
		"add",
		"pause",
		"resume",
		"skip",
		"seek",
		"stop",
		"clear",
		"shuffle",
		"loop",
		"remove",
		"move",
		"join_own",
		"join_elsewhere",
		"play_append",
		"play_next",
		"play_replace",
		"save_queue",
	];
	for (name, cmd) in sample_cmds() {
		let expected = if name == "blind_start" {
			Some(blind::msg_already(Lang::Fr))
		} else if refused.contains(&name) {
			Some(blind::msg_running(Lang::Fr))
		} else {
			None
		};
		assert_eq!(refused_during_game(&cmd, Lang::Fr), expected, "{}", name);
	}
	let e = WebError::blindtest_running(blind::msg_running(Lang::Fr));
	assert_eq!((e.status, e.code), (StatusCode::CONFLICT, Some("blindtest_running")));
}

fn brief(phase: &'static str, round: u32) -> Brief {
	Brief { phase, round, rounds: 10, launcher: "Arthur".into(), players: 2, playlists: vec![], round_secs: 30 }
}

#[test]
fn ts_commands_during_blind_test() {
	let b = brief("round", 3);
	let reply = |cmd: &str| blind_command_reply(cmd, &b, 12, Lang::Fr);
	let ask = "[color=orange]Blind test en cours[/color] (manche 3/10) : les demandes reprendront à la fin de la partie.";
	for c in CMD_PLAY.iter().chain(CMD_PLAYNEXT).chain(CMD_PLAYLIST) {
		assert_eq!(reply(c).as_deref(), Some(ask), "{}", c);
	}
	let pilot = "[color=orange]Blind test en cours[/color] : la partie se pilote depuis le tableau de bord (page Blind test).";
	for list in [CMD_SKIP, CMD_PAUSE, CMD_RESUME, CMD_STOP, CMD_CLEAR, CMD_SHUFFLE, CMD_REMOVE, CMD_LOOP, CMD_JOIN] {
		for c in list {
			assert_eq!(reply(c).as_deref(), Some(pilot), "{}", c);
		}
	}
	for c in CMD_NP {
		assert_eq!(reply(c).unwrap(), "Blind test en cours : manche 3/10. Réponds sur le tableau de bord (page Blind test).");
	}
	for c in CMD_QUEUE {
		assert_eq!(reply(c).unwrap(), "Blind test en cours (manche 3/10) : 12 titre(s) reprendront ensuite.");
	}
	for c in CMD_LYRICS {
		assert_eq!(reply(c).unwrap(), "Pas de paroles pendant un blind test.");
	}
	// Unchanged during the game.
	for list in [CMD_VOLUME, CMD_IMPORT, CMD_STATS, CMD_PLAYLISTS, CMD_UID, CMD_HELP, CMD_LOGIN] {
		for c in list {
			assert_eq!(reply(c), None, "{}", c);
		}
	}
	// Lobby.
	let lobby = brief("lobby", 0);
	assert_eq!(
		blind_command_reply("play", &lobby, 0, Lang::Fr).unwrap(),
		"[color=orange]Blind test en cours[/color] (salle d'attente) : les demandes reprendront à la fin de la partie."
	);
}

/// A failing connection returns an error; reading stops there instead of polling the finished
/// attempt again (tsclientlib panic).
#[tokio::test]
async fn drain_stops_at_first_error() {
	// Local UDP port with no server: the attempt fails.
	let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
	let mut con = Connection::build(format!("127.0.0.1:{}", port))
		.identity(tsclientlib::Identity::create())
		.logger(crate::tslog::logger())
		.connect()
		.unwrap();
	time::timeout(Duration::from_secs(60), drain_events(&mut con)).await.expect("reading never finished");
	// Not connected: nobody to notify, immediate return.
	let t0 = Instant::now();
	leave(&mut con, DisconnectOptions::new(), Duration::from_secs(3)).await;
	assert!(t0.elapsed() < Duration::from_secs(1));
}

/// The Christmas theme is saved and published without affecting playback: a manual resume
/// while the bot is alone is kept, the volume does not move.
#[test]
fn theme_leaves_playback_alone() {
	let dir = std::env::temp_dir().join(format!("bot-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	let path = dir.join("settings.json");
	let base = Config::default();
	let layer = Settings { volume: Some(37), ..Default::default() };
	let cfg = Config::compose(&base, &layer).unwrap();
	let mut bot = Bot::new(base, layer, path.clone(), cfg, Identity::create(), None).unwrap();
	bot.alone = true;
	bot.set_paused(false);
	assert!(bot.alone_override);
	let req = |christmas| WebRequest {
		cmd: WebCmd::Ui(crate::config::UiConfig { christmas }),
		by: crate::web::Requester::dashboard(),
		lang: Lang::Fr,
	};
	assert_eq!(bot.handle_web(req(true), None).unwrap(), "Thème de Noël activé pour tout le monde.");
	assert!(bot.alone_override, "manual resume kept");
	assert_eq!(bot.player.volume(), 37);
	assert!(bot.cfg.ui.christmas && bot.config_handle().read().unwrap().ui.christmas);
	bot.publish(None);
	assert!(bot.snapshot_handle().read().unwrap().christmas, "published in the state");
	let saved = crate::settings::load(&path);
	assert_eq!((saved.ui.map(|u| u.christmas), saved.volume), (Some(true), Some(37)));
	bot.handle_web(req(false), None).unwrap();
	assert!(bot.alone_override && !bot.cfg.ui.christmas);
	assert!(crate::settings::load(&path).ui.is_none(), "back to the base value: section removed");
	let _ = std::fs::remove_dir_all(&dir);
}

/// During a game, the published state contains neither the excerpt nor the set-aside queue.
#[test]
fn snapshot_hides_the_game() {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut player = Player::new(crate::config::AudioConfig::default(), crate::config::ToolsConfig::default(), tx).unwrap();
	let info = |title: &str| crate::resolve::TrackInfo {
		title: title.into(),
		source: crate::resolve::Source::Url(format!("https://youtu.be/{}", title.len())),
		duration: Some(200),
		link: Some("https://youtu.be/secret".into()),
		meta: None,
	};
	for title in ["Daft Punk - Get Lucky", "Stromae - Papaoutai"] {
		player.queue.push_back(crate::player::Track { id: 1, info: info(title), requested_by: "Arthur".into(), notify: None });
	}
	player.loop_mode = LoopMode::Queue;
	player.begin_blind();
	let mut s = Snapshot::default();
	mask_for_blind(&mut s, Some(&brief("round", 3)), &player);
	let json = serde_json::to_string(&s).unwrap();
	for secret in ["Get Lucky", "Papaoutai", "secret", "Arthur"] {
		assert!(!json.contains(secret), "{} visible: {}", secret, json);
	}
	let cur = s.current.as_ref().unwrap();
	assert_eq!((cur.id, cur.title.as_str(), cur.link.as_deref()), (0, "Blind test — manche 3/10", None));
	assert_eq!((cur.duration, cur.requested_by.as_str()), (Some(30), "Blind test"));
	assert!(s.queue.is_empty() && s.queue_hidden);
	assert_eq!((s.queue_len, s.queue_duration, s.loop_mode, s.paused), (2, 400, "queue", false));
	mask_for_blind(&mut s, Some(&brief("lobby", 0)), &player);
	assert_eq!(s.current.unwrap().title, "Blind test — salle d'attente");
	assert_eq!(s.position, 0);
}

#[test]
fn seek_refusals() {
	let e = seek_error(SeekError::Changed, Lang::Fr);
	assert_eq!((e.status, e.code), (axum::http::StatusCode::CONFLICT, Some("track_changed")));
	assert_eq!(e.message, "Le titre a changé entre-temps : la lecture n'a pas été déplacée.");
	let e = seek_error(SeekError::Live, Lang::Fr);
	assert_eq!(e.code, Some("not_seekable"));
	assert!(e.message.contains("direct"), "{}", e.message);
	assert_eq!(seek_error(SeekError::Blind, Lang::Fr).code, Some("blindtest_running"));
	assert_eq!(seek_error(SeekError::Idle, Lang::Fr).message, "Rien en cours de lecture.");
}

#[test]
fn authorize_reads_current_admin_list() {
	let by = member("u2");
	let here = live(&[BOT_CHAN]);
	// Empty list: everyone is an administrator.
	assert_eq!(code(authorize(&WebCmd::Stop, &by, Some(&here), &admins(&[]), Lang::Fr)), None);
	assert_eq!(code(authorize(&WebCmd::Stop, &by, Some(&here), &admins(&["u1"]), Lang::Fr)), Some("forbidden"));
	// Spaces around a UID in the list are ignored.
	assert_eq!(code(authorize(&WebCmd::Stop, &by, Some(&here), &admins(&[" u2 "]), Lang::Fr)), None);
}

/// Settings: empty list → password only (with the identifier in the message); listed
/// administrator → allowed, unless removing themselves from the list.
#[test]
fn authorize_settings() {
	let by = member("u1");
	let apply = |list: &[&str]| WebCmd::ApplyConfig(Box::new(config_edit_with(list)));
	let e = authorize(&apply(&["u1"]), &by, None, &admins(&[]), Lang::Fr).unwrap_err();
	assert_eq!(e.code, Some("forbidden"));
	assert!(e.message.contains("(u1)"), "{}", e.message);
	let e = authorize(&WebCmd::Settings(Default::default()), &by, None, &admins(&["u2"]), Lang::Fr).unwrap_err();
	assert_eq!(e.message, crate::access::msg_settings_member(Lang::Fr));
	// Christmas theme: like the other settings (empty list: password only).
	let christmas = WebCmd::Ui(crate::config::UiConfig { christmas: true });
	assert_eq!(
		authorize(&christmas, &by, None, &admins(&["u2"]), Lang::Fr).unwrap_err().message,
		crate::access::msg_settings_member(Lang::Fr)
	);
	assert_eq!(code(authorize(&christmas, &by, None, &admins(&[]), Lang::Fr)), Some("forbidden"));
	assert_eq!(code(authorize(&christmas, &by, None, &admins(&["u2", "u1"]), Lang::Fr)), None);
	assert_eq!(code(authorize(&christmas, &Requester::dashboard(), None, &admins(&[]), Lang::Fr)), None);
	assert_eq!(code(authorize(&apply(&["u2", " u1 "]), &by, None, &admins(&["u2", "u1"]), Lang::Fr)), None);
	for list in [&["u2"][..], &[][..]] {
		let e = authorize(&apply(list), &by, None, &admins(&["u2", "u1"]), Lang::Fr).unwrap_err();
		assert_eq!((e.code, e.message.as_str()), (Some("forbidden"), crate::access::msg_keep_self(Lang::Fr)));
	}
	// The password can empty the list.
	assert_eq!(code(authorize(&apply(&[]), &Requester::dashboard(), None, &admins(&["u1"]), Lang::Fr)), None);
	// Dashboard password: never through TeamSpeak.
	let e = authorize(&WebCmd::SetPasswordHash("x".into()), &by, None, &admins(&["u1"]), Lang::Fr).unwrap_err();
	assert_eq!(e.message, crate::access::msg_owner_only(Lang::Fr));
}

/// Each bot error → stable HTTP status and code.
#[test]
fn error_table() {
	let cases: Vec<(WebError, StatusCode, Option<&str>)> = vec![
		(WebError::bot_offline(Lang::Fr), StatusCode::SERVICE_UNAVAILABLE, Some("bot_offline")),
		(WebError::bot_unreachable(Lang::Fr), StatusCode::SERVICE_UNAVAILABLE, Some("bot_offline")),
		(private_unconfirmed(Lang::Fr), StatusCode::SERVICE_UNAVAILABLE, Some("bot_offline")),
		(WebError::not_in_channel("Taverne", Lang::Fr), StatusCode::FORBIDDEN, Some("not_in_channel")),
		(WebError::forbidden(crate::access::msg_admin_only(Lang::Fr)), StatusCode::FORBIDDEN, Some("forbidden")),
		(WebError::forbidden(crate::access::msg_own_channel(Lang::Fr)), StatusCode::FORBIDDEN, Some("forbidden")),
		(WebError::blindtest_running("Partie en cours."), StatusCode::CONFLICT, Some("blindtest_running")),
		(recipient_gone(Lang::Fr), StatusCode::NOT_FOUND, Some("not_found")),
		(send_failed("refus", Lang::Fr), StatusCode::BAD_GATEWAY, Some("send_failed")),
		(WebError::from("Rien à passer."), StatusCode::BAD_REQUEST, None),
		(WebError::from(String::from("Ce canal n'existe pas.")), StatusCode::BAD_REQUEST, None),
	];
	for (e, status, code) in cases {
		assert_eq!((e.status, e.code), (status, code), "{}", e.message);
		assert!(!e.message.is_empty());
	}
	assert_eq!(send_failed("refus", Lang::Fr).message, "TeamSpeak a refusé le message : refus");
}

/// Dashboard answers built by the bot follow the language of the request.
#[test]
fn english_dashboard_errors() {
	use crate::i18n::tests::assert_english;
	let texts = [
		seek_error(SeekError::Idle, Lang::En).message,
		seek_error(SeekError::Blind, Lang::En).message,
		seek_error(SeekError::Changed, Lang::En).message,
		recipient_gone(Lang::En).message,
		private_unconfirmed(Lang::En).message,
		send_failed("refused", Lang::En).message,
		refused_during_game(&WebCmd::Pause, Lang::En).unwrap().to_string(),
	];
	for t in &texts {
		assert_english(t);
	}
	assert_eq!(seek_error(SeekError::Idle, Lang::Fr).message, "Rien en cours de lecture.");
	assert_eq!(seek_error(SeekError::Idle, Lang::En).message, "Nothing is playing.");
}
