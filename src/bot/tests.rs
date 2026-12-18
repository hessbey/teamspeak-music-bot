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
		CMD_LIVE,
		CMD_LIVESTOP,
		CMD_PLAYBACK,
		CMD_PLAY,
		CMD_PLAYNEXT,
		CMD_SKIP,
		CMD_DISLIKE,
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
		CMD_LIVE,
		CMD_LIVESTOP,
		CMD_PLAYBACK,
		CMD_PLAY,
		CMD_PLAYNEXT,
		CMD_SKIP,
		CMD_DISLIKE,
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
	for c in ["play", "skip", "connexion", "np", "import", "importer", "live", "livestop", "livepause", "liveresume", "liveseek"]
	{
		assert!(!is_cmd(ADMIN_CMDS, c), "{}", c);
	}
	for c in ["lyrics", "paroles", "stat", "q", "liste", "?", "commandes", "lib", "bibliothèque", "import"] {
		assert!(is_cmd(HEAVY_CMDS, c), "{}", c);
	}
	assert!(!is_cmd(HEAVY_CMDS, "play"));
	assert!(is_cmd(HEAVY_CMDS, "live"));
	assert!(!is_cmd(HEAVY_CMDS, "livestop"));
}

#[test]
fn refusal_texts() {
	assert_eq!(
		channel_refusal("Taverne", true, "!", Lang::Fr),
		"[color=red]Tu dois être dans mon canal « Taverne » pour contrôler la musique.[/color] Tape !join pour me \
		 faire venir dans le tien."
	);
	assert_eq!(
		channel_refusal("Taverne", false, "!", Lang::Fr),
		"[color=red]Tu dois être dans mon canal « Taverne » pour contrôler la musique.[/color] Rejoins-le dans \
		 TeamSpeak."
	);
	// Configured prefix, and escaped channel name (no injected BBCode).
	let msg = channel_refusal("[b]Salle[/b]", true, ".", Lang::Fr);
	assert!(msg.contains("Tape .join"));
	assert!(!msg.contains("[b]Salle"));
	assert!(msg.contains(&escape("[b]Salle[/b]")));
	// English.
	assert_eq!(
		channel_refusal("Tavern", true, "!", Lang::En),
		"[color=red]You must be in my channel \"Tavern\" to control the music.[/color] Type !join to bring me to \
		 yours."
	);
	assert_eq!(
		channel_refusal("Tavern", false, "!", Lang::En),
		"[color=red]You must be in my channel \"Tavern\" to control the music.[/color] Join it in TeamSpeak."
	);
	let msg = channel_refusal("[b]Room[/b]", true, ".", Lang::En);
	assert!(msg.contains("Type .join") && msg.contains(&escape("[b]Room[/b]")), "{}", msg);
}

#[test]
fn help_mentions_channel_rule_and_login() {
	let h = help_text("!", Lang::Fr);
	assert!(h.starts_with("[b]Commandes du bot musique[/b]\n!play <lien ou recherche> — joue / ajoute à la file"));
	assert!(h.contains("!loop [off|titre|file] — répétition"));
	assert!(h.contains("Pour contrôler la musique, il faut être dans le canal du bot."));
	assert!(h.contains("!connexion — reçois en privé un code de connexion au tableau de bord"));
	assert!(h.contains("\n!jaimepas — retire le titre en cours de sa playlist enregistrée et le passe\n"));
	assert!(h.contains("Blind test : sur le tableau de bord, page « Blind test »."));
	assert!(h.ends_with("Astuce : en message privé, colle simplement un lien."));
	let h = help_text(".", Lang::En);
	assert!(h.starts_with("[b]Music bot commands[/b]\n.play <link or search>"), "{}", h);
	assert!(h.contains(".loop [off|track|queue] — repeat"));
	assert!(h.contains(".login — get a dashboard login code privately"));
	assert!(h.contains("\n.dislike — remove the current track from its saved playlist and skip it\n"));
	assert!(!h.contains("jaimepas"));
	assert!(h.contains(".playlist <n> [shuffle] — play one"));
	assert!(h.contains("To control the music, you must be in the bot's channel."));
	assert!(!h.contains("connexion"));
	// Same commands, one per line, in both languages.
	assert_eq!(h.lines().count(), help_text(".", Lang::Fr).lines().count());
}

#[test]
fn login_is_the_primary_spelling() {
	assert_eq!(CMD_LOGIN[0], "login");
	for alias in ["login", "connexion", "code"] {
		assert!(CMD_LOGIN.contains(&alias), "{}", alias);
	}
}

#[test]
fn loop_and_shuffle_arguments_in_both_languages() {
	for (arg, mode) in [
		("off", LoopMode::Off),
		("none", LoopMode::Off),
		("aucun", LoopMode::Off),
		("non", LoopMode::Off),
		("0", LoopMode::Off),
		("track", LoopMode::Track),
		("TITRE", LoopMode::Track),
		("one", LoopMode::Track),
		("on", LoopMode::Track),
		("queue", LoopMode::Queue),
		("file", LoopMode::Queue),
		("all", LoopMode::Queue),
		("tout", LoopMode::Queue),
	] {
		assert_eq!(parse_loop_arg(arg), Some(mode), "{}", arg);
	}
	assert_eq!(parse_loop_arg("maybe"), None);
	for w in ["shuffle", "Shuffle", "random", "mélange", "melange", "MÉLANGE", "aleatoire", "aléatoire"] {
		assert!(is_shuffle_flag(w), "{}", w);
	}
	assert!(!is_shuffle_flag("rock"));
	assert_eq!(loop_set(LoopMode::Off, Lang::Fr), "Répétition désactivée.");
	assert_eq!(loop_set(LoopMode::Track, Lang::Fr), "🔂 Répétition du titre en cours.");
	assert_eq!(loop_set(LoopMode::Queue, Lang::Fr), "🔁 Répétition de toute la file.");
	assert_eq!(loop_set(LoopMode::Queue, Lang::En), "🔁 Repeating the whole queue.");
}

fn summary(name: &str, count: usize) -> crate::library::Summary {
	crate::library::Summary {
		id: name.into(),
		name: name.into(),
		source_url: String::new(),
		source: "youtube".into(),
		imported_at: 0,
		updated_at: 0,
		count,
		duration: 0,
		with_meta: 0,
		added_by: None,
		mine: false,
		removed_count: 0,
	}
}

#[test]
fn playlist_list_texts() {
	assert_eq!(
		playlists_text(&[], "!", Lang::Fr),
		"Aucune playlist enregistrée. Importe-en une avec !import <lien> ou depuis le tableau de bord."
	);
	assert_eq!(playlists_text(&[], "!", Lang::En), "No saved playlists. Import one with !import <link> or from the dashboard.");
	let list = [summary("Rock", 1), summary("[b]Pop[/b]", 12)];
	assert_eq!(
		playlists_text(&list, "!", Lang::Fr),
		"[b]Playlists enregistrées[/b] (!playlist <numéro> pour la jouer) :\n1. Rock — 1 titre(s) (youtube)\n2. (b)Pop(/b) — \
		 12 titre(s) (youtube)"
	);
	assert_eq!(
		playlists_text(&list, "!", Lang::En),
		"[b]Saved playlists[/b] (!playlist <number> to play one):\n1. Rock — 1 track (YouTube)\n2. (b)Pop(/b) — 12 tracks \
		 (YouTube)"
	);
	// Source ids are stored data: printed as they are in French, as a label in English.
	let mut odd = [summary("Mix", 2), summary("Saved", 3)];
	odd[0].source = "autre".into();
	odd[1].source = "file".into();
	assert!(playlists_text(&odd, "!", Lang::Fr).ends_with("Mix — 2 titre(s) (autre)\n2. Saved — 3 titre(s) (file)"));
	let en = playlists_text(&odd, "!", Lang::En);
	assert!(en.ends_with("Mix — 2 tracks (other)\n2. Saved — 3 tracks (queue)"), "{}", en);
	crate::i18n::tests::assert_english(&en);
	let many: Vec<_> = (0..27).map(|i| summary(&format!("P{}", i), 0)).collect();
	assert!(playlists_text(&many, "!", Lang::Fr).ends_with("\n… et 2 autre(s)."));
	assert!(playlists_text(&many, "!", Lang::En).ends_with("\n… and 2 more."));
	assert!(playlists_text(&many, "!", Lang::En).contains("P0 — 0 tracks"));
}

#[test]
fn login_code_message() {
	assert_eq!(
		login_code_text("048291", "Arthur [x]", Lang::Fr),
		"[b]Code de connexion au tableau de bord : 048291[/b]\nSur la page de connexion, choisis « J'ai reçu un code par \
		 !connexion », tape ton pseudo « Arthur (x) » puis ce code. Valable 5 minutes."
	);
	let en = login_code_text("048291", "Arthur", Lang::En);
	assert!(en.starts_with("[b]Dashboard login code: 048291[/b]\n"), "{}", en);
	assert!(en.contains("\"Arthur\"") && en.contains("!login") && en.ends_with("Valid for 5 minutes."), "{}", en);
}

#[test]
fn lyrics_replies() {
	let found = |text: Option<&str>| crate::lyrics::Lyrics {
		artist: "Daft Punk".into(),
		title: "One More Time".into(),
		text: text.map(str::to_string),
		synced: None,
	};
	assert_eq!(
		lyrics_message(Ok(found(Some("One more time"))), Lang::Fr),
		"[b]Paroles — Daft Punk - One More Time[/b]\n\nOne more time\n\n(source : lrclib.net)"
	);
	assert_eq!(
		lyrics_message(Ok(found(Some("One more time"))), Lang::En),
		"[b]Lyrics — Daft Punk - One More Time[/b]\n\nOne more time\n\n(source: lrclib.net)"
	);
	assert_eq!(lyrics_message(Ok(found(None)), Lang::Fr), "« Daft Punk - One More Time » est un morceau instrumental.");
	assert_eq!(lyrics_message(Ok(found(None)), Lang::En), "\"Daft Punk - One More Time\" is an instrumental track.");
	assert_eq!(lyrics_message(Err("introuvable".into()), Lang::Fr), "[color=red]Paroles :[/color] introuvable");
	assert_eq!(lyrics_message(Err("not found".into()), Lang::En), "[color=red]Lyrics:[/color] not found");
}

#[test]
fn chat_texts_keep_their_french() {
	assert_eq!(msg_nothing_playing(Lang::Fr), "Rien en cours de lecture.");
	assert_eq!(move_failed("refus", Lang::Fr), "[color=red]Déplacement impossible :[/color] refus");
	assert_eq!(
		request_failed("la file d'attente est pleine.", Lang::Fr),
		"[color=red]Erreur :[/color] la file d'attente est pleine."
	);
	assert_eq!(
		youtube_blocked_notice(true, Lang::Fr),
		"[color=orange]YouTube refuse ce serveur[/color] (détection de bot) : pendant les 30 prochaines minutes, les \
		 titres sont cherchés et joués via SoundCloud."
	);
	assert_eq!(
		youtube_blocked_notice(false, Lang::Fr),
		"[color=orange]YouTube refuse l'adresse IP de ce serveur[/color] (détection de bot). Solution : faire passer \
		 YouTube par une connexion « maison » (option tools.proxy, voir le README)."
	);
}

/// English chat texts contain no French.
#[test]
fn english_chat_texts() {
	use crate::i18n::tests::assert_english;
	let l = Lang::En;
	let list = [summary("Rock", 1), summary("Pop", 3)];
	let many: Vec<_> = (0..30).map(|i| summary(&format!("P{}", i), 2)).collect();
	let mut texts: Vec<String> = vec![
		channel_refusal("Tavern", true, "!", l),
		channel_refusal("Tavern", false, "!", l),
		help_text("!", l),
		msg_nothing_playing(l).into(),
		msg_resumed(l).into(),
		msg_admin_command(l).into(),
		move_failed("denied", l),
		request_failed("the queue is full.", l),
		playlists_text(&[], "!", l),
		playlists_text(&list, "!", l),
		playlists_text(&many, "!", l),
		login_code_text("123456", "Arthur", l),
		youtube_blocked_notice(true, l).into(),
		youtube_blocked_notice(false, l).into(),
		lyrics_message(Err("not found".into()), l),
		lyrics_message(Ok(crate::lyrics::Lyrics { artist: "A".into(), title: "B".into(), text: None, synced: None }), l),
	];
	for mode in [LoopMode::Off, LoopMode::Track, LoopMode::Queue] {
		texts.push(loop_set(mode, l).into());
	}
	for t in &texts {
		assert_english(t);
	}
	assert_eq!(msg_nothing_playing(l), "Nothing is playing.");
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
	let play = |mode| WebCmd::PlayTracks { id: "0123456789ab".into(), name: "P".into(), tracks: vec![], mode, shuffle: false };
	vec![
		("add", WebCmd::Add { tracks: tracks(), front: false }),
		("pause", WebCmd::Pause),
		("resume", WebCmd::Resume),
		("skip", WebCmd::Skip),
		("dislike", WebCmd::Dislike { id: 1 }),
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
		// The right to edit the playlist is checked when the command runs (`dislike_current`).
		("dislike", false, None, nic, off),
		("dislike", true, None, nic, off),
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
		"dislike",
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

/// `!np` shows the stored dashboard requester translated in English, unchanged in French.
#[test]
fn now_playing_translates_the_dashboard_requester() {
	let dir = std::env::temp_dir().join(format!("bot-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	for (l, expected) in [
		(Lang::En, "[b]▶ Playing:[/b] Song — 0:00 / 3:20 — requested by Dashboard — 0 tracks queued"),
		(Lang::Fr, "[b]▶ En cours :[/b] Song — 0:00 / 3:20 — demandé par Tableau de bord — 0 titre(s) en attente"),
	] {
		let base = Config::default();
		let layer = Settings { language: Some(l), ..Default::default() };
		let cfg = Config::compose(&base, &layer).unwrap();
		let mut bot = Bot::new(base, layer, dir.join("settings.json"), cfg, Identity::create(), None).unwrap();
		let info = crate::resolve::TrackInfo {
			title: "Song".into(),
			source: crate::resolve::Source::Url("https://youtu.be/x".into()),
			duration: Some(200),
			link: None,
			meta: None,
		};
		let by = crate::stats::DASHBOARD_REQUESTER.to_string();
		bot.player.current =
			Some(crate::player::Track { id: 1, info, requested_by: by, requested_uid: None, notify: None, playlist: None });
		let text = bot.now_playing_text();
		assert_eq!(text, expected);
		if l == Lang::En {
			crate::i18n::tests::assert_english(&text);
		}
	}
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
		player.queue.push_back(crate::player::Track {
			id: 1,
			info: info(title),
			requested_by: "Arthur".into(),
			requested_uid: None,
			notify: None,
			playlist: None,
		});
	}
	player.loop_mode = LoopMode::Queue;
	player.begin_blind();
	let mut s = Snapshot::default();
	mask_for_blind(&mut s, Some(&brief("round", 3)), &player, Lang::Fr);
	let json = serde_json::to_string(&s).unwrap();
	for secret in ["Get Lucky", "Papaoutai", "secret", "Arthur"] {
		assert!(!json.contains(secret), "{} visible: {}", secret, json);
	}
	let cur = s.current.as_ref().unwrap();
	assert_eq!((cur.id, cur.title.as_str(), cur.link.as_deref()), (0, "Blind test — manche 3/10", None));
	assert_eq!((cur.duration, cur.requested_by.as_str()), (Some(30), "Blind test"));
	assert!(s.queue.is_empty() && s.queue_hidden);
	assert_eq!((s.queue_len, s.queue_duration, s.loop_mode, s.paused), (2, 400, "queue", false));
	mask_for_blind(&mut s, Some(&brief("lobby", 0)), &player, Lang::Fr);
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
fn video_settings_validate_before_saving_and_survive_reload() {
	let dir = std::env::temp_dir().join(format!("video-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	let path = dir.join("settings.json");
	let base = Config::default();
	let mut bot = Bot::new(base.clone(), Settings::default(), path.clone(), base.clone(), Identity::create(), None).unwrap();
	let request = |max_viewers| WebRequest {
		cmd: WebCmd::VideoSettings(crate::config::VideoConfig {
			enabled: true,
			sponsorblock: true,
			skip_categories: vec![crate::config::SkipCategory::SelfPromo, crate::config::SkipCategory::Sponsor],
			twitch_ad_filter: true,
			height: 720,
			max_viewers,
			public_ip: true,
			..Default::default()
		}),
		by: Requester::dashboard(),
		lang: Lang::Fr,
	};
	bot.handle_web(request(12), None).unwrap();
	assert!(bot.handle_web(request(33), None).is_err());
	let cfg = Config::compose(&base, &crate::settings::load(&path)).unwrap();
	assert!(cfg.video.public_ip && cfg.video.enabled);
	assert!(cfg.video.sponsorblock && cfg.video.twitch_ad_filter);
	assert_eq!(cfg.video.skip_categories, [crate::config::SkipCategory::SelfPromo, crate::config::SkipCategory::Sponsor]);
	assert_eq!(cfg.video.height, 720);
	assert_eq!(cfg.video.max_viewers, 12);
	assert_eq!(bot.cfg.video, cfg.video);
	let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn authorize_reads_current_admin_list() {
	let by = member("u2");
	let here = live(&[BOT_CHAN]);
	for cmd in [WebCmd::VideoStart("link".into()), WebCmd::VideoControl { session: None, action: crate::web::VideoAction::Stop }]
	{
		// Session ownership is checked against the active stream in video_action.
		assert!(authorize(&cmd, &by, Some(&here), &admins(&["u1"]), Lang::Fr).is_ok());
		assert!(authorize(&cmd, &by, None, &admins(&["u1"]), Lang::Fr).is_err());
		assert!(authorize(&cmd, &by, Some(&here), &admins(&["u2"]), Lang::Fr).is_ok());
		assert!(authorize(&cmd, &by, None, &admins(&["u2"]), Lang::Fr).is_err());
	}
	assert!(authorize(&WebCmd::VideoSettings(Default::default()), &by, Some(&here), &admins(&[]), Lang::Fr).is_err());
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

/// Bot with an empty data directory and administrator list `admins` (empty: everyone).
fn bot_in(dir: &std::path::Path, admins: &[&str]) -> Bot {
	let base = Config::default();
	let layer = Settings { language: Some(Lang::Fr), ..Default::default() };
	let mut cfg = Config::compose(&base, &layer).unwrap();
	cfg.bot.admins = admins.iter().map(|a| a.to_string()).collect();
	Bot::new(base, layer, dir.join("settings.json"), cfg, Identity::create(), None).unwrap()
}

fn song(title: &str) -> crate::resolve::TrackInfo {
	crate::resolve::TrackInfo {
		title: title.into(),
		source: crate::resolve::Source::Url(format!("https://example.com/{}.mp3", title)),
		duration: Some(200),
		link: None,
		meta: None,
	}
}

/// Current track `id` from playlist `playlist` (10 s played).
fn playing_from(bot: &mut Bot, id: u64, title: &str, playlist: Option<&str>) {
	bot.player.current = Some(crate::player::Track {
		id,
		info: song(title),
		requested_by: "Arthur".into(),
		requested_uid: None,
		notify: None,
		playlist: playlist.map(str::to_string),
	});
}

/// Taking the current track out of its playlist: same rights as editing that playlist, the track
/// leaves the playlist for good and is skipped, its queued copies from that playlist go too.
#[tokio::test]
async fn dislike_from_the_chat_and_the_dashboard() {
	let dir = std::env::temp_dir().join(format!("bot-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	let mut bot = bot_in(&dir, &["admin="]);
	let arthur = crate::library::Editor { uid: Some("arthur=".into()), name: "Arthur".into(), admin: false };
	let res = Resolved { tracks: vec![song("a"), song("b"), song("c")], collection: Some("Taverne".into()), truncated: false };
	let (p, _) = bot.library.import("", None, res, &arthur, Lang::Fr).unwrap();
	// Queued from the playlist: every track remembers it.
	let res = Resolved { tracks: bot.library.get(&p.id).unwrap().tracks, collection: Some(p.name.clone()), truncated: false };
	bot.add_tracks(res, "Arthur", None, Some(&p.id), false, Lang::Fr);
	assert_eq!(bot.player.current.as_ref().unwrap().playlist.as_deref(), Some(p.id.as_str()));
	assert!(bot.player.queue.iter().all(|t| t.playlist.as_deref() == Some(p.id.as_str())));
	// The same track queued again from the playlist, and by hand.
	bot.player.enqueue(song("a"), "Merlin", None, Some(&p.id), false);
	bot.player.enqueue(song("a"), "Merlin", None, None, false);
	bot.player.loop_mode = LoopMode::Queue;
	let first = bot.player.current.as_ref().unwrap().id;

	// Someone else: refused with the playlist's own reason.
	let perceval = crate::library::Editor { uid: Some("perceval=".into()), name: "Perceval".into(), admin: false };
	let r = bot.dislike_current(&perceval, None, Lang::Fr);
	assert_eq!(
		dislike_chat(&r, "!", true, Lang::Fr),
		"[color=red]Réservé aux administrateurs du bot et à Arthur, qui a ajouté cette playlist.[/color]"
	);
	// The track shown on the dashboard is no longer playing.
	let owner = editor_for(&Requester::dashboard(), &bot.cfg.bot);
	assert_eq!(bot.dislike_current(&owner, Some(first + 100), Lang::Fr), Err(DislikeRefusal::Changed));
	assert_eq!(bot.player.current.as_ref().unwrap().id, first);
	// Its author: removed from the playlist (saved), skipped, the copy from the playlist dropped.
	let r = bot.dislike_current(&arthur, None, Lang::Fr).unwrap();
	assert_eq!((r.title.as_str(), r.playlist.as_str()), ("a", "Taverne"));
	let titles = |bot: &Bot| bot.library.get(&p.id).unwrap().tracks.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
	assert_eq!(titles(&bot), ["b", "c"]);
	let saved = crate::library::Library::load(&dir.join("library.json")).get(&p.id).unwrap();
	assert_eq!((saved.removed.len(), saved.removed[0].by.as_deref()), (1, Some("Arthur")));
	assert_eq!(bot.player.current.as_ref().unwrap().info.title, "b");
	let queue: Vec<(&str, Option<&str>)> =
		bot.player.queue.iter().map(|t| (t.info.title.as_str(), t.playlist.as_deref())).collect();
	assert_eq!(queue, [("c", Some(p.id.as_str())), ("a", None)], "not put back by the repeat mode");
	// From the dashboard: the password session may, with the track id it saw.
	let id = bot.player.current.as_ref().unwrap().id;
	let req = |cmd| WebRequest { cmd, by: Requester::dashboard(), lang: Lang::En };
	assert_eq!(
		bot.handle_web(req(WebCmd::Dislike { id }), None).unwrap(),
		"\"b\" removed from \"Taverne\" (it can be put back from the Playlists page)."
	);
	assert_eq!(titles(&bot), ["c"]);
	assert_eq!(bot.player.current.as_ref().unwrap().info.title, "c");
	// A member through the dashboard: the administrator list is read again.
	let id = bot.player.current.as_ref().unwrap().id;
	let member = Requester { name: "Perceval".into(), uid: Some("perceval=".into()), notify: None };
	let admin = Requester { uid: Some("admin=".into()), ..member.clone() };
	assert!(!editor_for(&member, &bot.cfg.bot).admin && editor_for(&admin, &bot.cfg.bot).admin);
	let e = dislike_web(bot.dislike_current(&editor_for(&member, &bot.cfg.bot), Some(id), Lang::En), Lang::En).unwrap_err();
	assert_eq!((e.status, e.code), (StatusCode::FORBIDDEN, Some("forbidden")));
	assert_eq!(e.message, "Reserved for bot administrators and Arthur, who added this playlist.");
	// A track added by hand: nothing to take it out of.
	bot.player.skip("Arthur");
	assert_eq!(bot.player.current.as_ref().unwrap().playlist, None);
	let r = bot.dislike_current(&arthur, None, Lang::Fr);
	assert_eq!(r, Err(DislikeRefusal::NotFromPlaylist));
	assert_eq!(dislike_chat(&r, "!", true, Lang::Fr), "Ce titre ne vient pas d'une playlist enregistrée : !skip pour le passer.");
	// Playlist deleted in the meantime.
	playing_from(&mut bot, 900, "z", Some("0123456789ab"));
	assert_eq!(bot.dislike_current(&arthur, None, Lang::Fr), Err(DislikeRefusal::PlaylistGone));
	// Nothing playing.
	bot.player.stop();
	assert_eq!(bot.dislike_current(&arthur, None, Lang::Fr), Err(DislikeRefusal::Idle));
	// Restored later, the track is back.
	let key = crate::library::track_key(&song("a"));
	bot.library.restore_track(&p.id, &key, Lang::Fr).unwrap();
	assert_eq!(titles(&bot), ["a", "c"]);
	let _ = std::fs::remove_dir_all(&dir);
}

/// Too many tracks already removed from the playlist: refused with the reason, and the current
/// track keeps playing.
#[tokio::test]
async fn dislike_refused_when_the_removed_list_is_full() {
	let dir = std::env::temp_dir().join(format!("bot-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	let mut bot = bot_in(&dir, &[]);
	let res = Resolved { tracks: vec![song("a"), song("b")], collection: Some("Taverne".into()), truncated: false };
	let (p, _) = bot.library.import("", None, res, &crate::library::Editor::owner(), Lang::Fr).unwrap();
	bot.library.fill_removed(&p.id);
	playing_from(&mut bot, 7, "a", Some(&p.id));
	let r = bot.dislike_current(&crate::library::Editor::owner(), None, Lang::En);
	assert_eq!(
		dislike_chat(&r, "!", true, Lang::En),
		"[color=red]5000 tracks were already removed from this playlist: put some back first.[/color]"
	);
	assert_eq!(bot.player.current.as_ref().unwrap().id, 7);
	assert_eq!(bot.library.get(&p.id).unwrap().tracks.len(), 2);
	let _ = std::fs::remove_dir_all(&dir);
}

/// During a blind test, the command is refused before it reaches the player.
#[tokio::test]
async fn dislike_refused_during_blind_test() {
	let dir = std::env::temp_dir().join(format!("bot-test-{}", crate::auth::random_token()));
	std::fs::create_dir_all(&dir).unwrap();
	let mut bot = bot_in(&dir, &[]);
	playing_from(&mut bot, 1, "a", Some("0123456789ab"));
	bot.player.begin_blind();
	assert_eq!(bot.dislike_current(&crate::library::Editor::owner(), None, Lang::Fr), Err(DislikeRefusal::Blind));
	for alias in CMD_DISLIKE {
		let reply = blind_command_reply(alias, &brief("round", 2), 0, Lang::Fr).unwrap();
		assert!(reply.contains("la partie se pilote depuis le tableau de bord"), "{}", reply);
	}
	let _ = std::fs::remove_dir_all(&dir);
}
