//! Settings editable from the dashboard: display (never sending back any password) and
//! modification, with safeguards so that access to the dashboard cannot be used to take
//! control of the host.

use serde::{Deserialize, Serialize};

use crate::config::{AudioConfig, BotConfig, Config, IdleConfig};
use crate::i18n::Lang;

// ---------- Reading ----------

#[derive(Serialize)]
pub struct ServerView {
	pub address: String,
	pub nickname: String,
	pub channel: String,
	pub has_password: bool,
	pub has_channel_password: bool,
}

#[derive(Serialize)]
pub struct ToolsView {
	pub cookies_file: String,
	pub ytdlp_args: Vec<String>,
	pub proxy: String,
	pub soundcloud_fallback: bool,
	pub youtube_music: bool,
}

#[derive(Serialize)]
pub struct SpotifyView {
	pub client_id: String,
	pub has_client_secret: bool,
}

#[derive(Serialize)]
pub struct DashboardView {
	pub allowed_networks: Vec<String>,
	pub session_hours: u64,
	pub trusted_proxies: Vec<String>,
	pub listen: String,
	/// Password forced by config.toml or an environment variable (cannot be changed here).
	pub password_locked: bool,
	/// The generated initial password has not been changed yet.
	pub initial_password: bool,
}

#[derive(Serialize)]
pub struct ConfigView {
	pub server: ServerView,
	pub bot: BotConfig,
	pub audio: AudioConfig,
	pub tools: ToolsView,
	pub spotify: SpotifyView,
	pub idle: IdleConfig,
	pub dashboard: DashboardView,
	/// Fields forced by an environment variable.
	pub locked: Vec<&'static str>,
	/// IP address seen by the bot for this connection (helps set up the allowed networks).
	pub your_ip: String,
	pub allowed_ytdlp_options: Vec<&'static str>,
}

pub fn view(cfg: &Config, password_locked: bool, initial_password: bool, your_ip: String) -> ConfigView {
	ConfigView {
		server: ServerView {
			address: cfg.server.address.clone(),
			nickname: cfg.server.nickname.clone(),
			channel: cfg.server.channel.clone(),
			has_password: !cfg.server.password.is_empty(),
			has_channel_password: !cfg.server.channel_password.is_empty(),
		},
		// Always present for the dashboard, even before startup resolved it.
		bot: BotConfig { language: Some(cfg.lang()), ..cfg.bot.clone() },
		audio: cfg.audio.clone(),
		tools: ToolsView {
			cookies_file: cfg.tools.cookies_file.clone(),
			ytdlp_args: cfg.tools.ytdlp_args.clone(),
			proxy: cfg.tools.proxy.clone(),
			soundcloud_fallback: cfg.tools.soundcloud_fallback,
			youtube_music: cfg.tools.youtube_music,
		},
		spotify: SpotifyView {
			client_id: cfg.spotify.client_id.clone(),
			has_client_secret: !cfg.spotify.client_secret.is_empty(),
		},
		idle: cfg.idle.clone(),
		dashboard: DashboardView {
			allowed_networks: cfg.dashboard.allowed_networks.clone(),
			session_hours: cfg.dashboard.session_hours,
			trusted_proxies: cfg.dashboard.trusted_proxies.clone(),
			listen: cfg.dashboard.listen.clone(),
			password_locked,
			initial_password,
		},
		locked: cfg.env_locked.clone(),
		your_ip,
		allowed_ytdlp_options: YTDLP_FLAGS.iter().chain(YTDLP_VALUED.iter()).copied().collect(),
	}
}

// ---------- Editing ----------

/// For passwords: `None` = unchanged, `Some("")` = removed, `Some(x)` = new value.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerEdit {
	pub address: String,
	pub nickname: String,
	pub channel: String,
	pub password: Option<String>,
	pub channel_password: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolsEdit {
	pub cookies_file: String,
	pub ytdlp_args: Vec<String>,
	pub proxy: String,
	pub soundcloud_fallback: bool,
	/// Missing when sent by an older dashboard: enabled.
	#[serde(default = "crate::config::yes")]
	pub youtube_music: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpotifyEdit {
	pub client_id: String,
	pub client_secret: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashboardEdit {
	pub allowed_networks: Vec<String>,
	pub session_hours: u64,
	/// Missing when sent by an older dashboard: unchanged.
	#[serde(default)]
	pub trusted_proxies: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigEdit {
	pub server: ServerEdit,
	pub bot: BotConfig,
	pub audio: AudioConfig,
	pub tools: ToolsEdit,
	pub spotify: SpotifyEdit,
	pub idle: IdleConfig,
	pub dashboard: DashboardEdit,
}

/// yt-dlp options without a value that are allowed from the dashboard.
const YTDLP_FLAGS: &[&str] = &["--force-ipv4", "-4", "--force-ipv6", "-6", "--geo-bypass", "--no-geo-bypass"];
/// yt-dlp options with a value that are allowed from the dashboard. Dangerous options
/// (`--exec`, `--output`, `--config-location`, `--plugin-dirs`, `--batch-file`, ...) are rejected:
/// they would allow running commands or writing files on the host.
const YTDLP_VALUED: &[&str] = &[
	"--extractor-args",
	"--user-agent",
	"--referer",
	"--add-header",
	"--source-address",
	"--impersonate",
	"--sleep-requests",
	"--retries",
	"--extractor-retries",
	"--socket-timeout",
	"--limit-rate",
	"--xff",
	"--format-sort",
	"-S",
];

fn check_ytdlp_args(args: &[String], l: Lang) -> Result<(), String> {
	if args.len() > 40 {
		return Err(tr!(l, en: "Too many yt-dlp arguments (40 at most).", fr: "Trop d'arguments yt-dlp (40 maximum).").into());
	}
	let mut i = 0;
	while i < args.len() {
		let a = args[i].trim();
		if a.len() > 500 || a.chars().any(char::is_control) {
			return Err(tr!(l, en: "Invalid yt-dlp argument.", fr: "Argument yt-dlp invalide.").into());
		}
		let (name, inline_value) = match a.split_once('=') {
			Some((n, _)) if n.starts_with("--") => (n, true),
			_ => (a, false),
		};
		if YTDLP_FLAGS.contains(&name) && !inline_value {
			i += 1;
		} else if YTDLP_VALUED.contains(&name) {
			if inline_value {
				i += 1;
			} else {
				match args.get(i + 1) {
					Some(v) if !v.trim().starts_with('-') && v.len() <= 500 && !v.chars().any(char::is_control) => i += 2,
					_ => {
						return Err(tr!(l,
							en: format!("The yt-dlp option \"{}\" expects a value on the next line.", name),
							fr: format!("L'option yt-dlp « {} » attend une valeur sur la ligne suivante.", name),
						))
					}
				}
			}
		} else {
			let name = crate::text::truncate(name, 60);
			return Err(tr!(l,
				en: format!(
					"The yt-dlp option \"{}\" is not allowed from the dashboard (for security reasons, \
					 only some options are; put the others in config.toml).",
					name
				),
				fr: format!(
					"Option yt-dlp « {} » non autorisée depuis le tableau de bord (pour des raisons de sécurité, \
					 seules certaines options le sont ; les autres se mettent dans config.toml).",
					name
				),
			));
		}
	}
	Ok(())
}

/// Plain file name, inside the data directory (no path).
fn check_cookies_file(name: &str, l: Lang) -> Result<(), String> {
	let n = name.trim();
	if n.is_empty() {
		return Ok(());
	}
	let simple =
		n.len() <= 100 && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
	let reserved = ["config.toml", "settings.json", "identity.json", "dashboard-initial-password.txt"];
	let lower = n.to_ascii_lowercase();
	// Names yt-dlp could read as a configuration file (yt-dlp.conf.txt, config.txt, ...).
	let config_like = lower.contains("yt-dlp") || lower.contains("youtube-dl") || lower.starts_with("config");
	if !simple || config_like || reserved.iter().any(|r| n.eq_ignore_ascii_case(r)) || !lower.ends_with(".txt") {
		return Err(tr!(l,
			en: "Cookies file: give just the name of a \".txt\" file placed in the data/ folder (e.g. cookies.txt).",
			fr: "Fichier cookies : indique juste un nom de fichier « .txt » placé dans le dossier data/ \
				 (ex. cookies.txt).",
		)
		.into());
	}
	Ok(())
}

/// `what`: name of the field, already in language `l`.
fn check_text(what: &str, v: &str, max: usize, l: Lang) -> Result<(), String> {
	if v.chars().count() > max || v.chars().any(char::is_control) {
		return Err(tr!(l,
			en: format!("{}: value invalid or too long.", what),
			fr: format!("{} : valeur invalide ou trop longue.", what),
		));
	}
	Ok(())
}

impl ConfigEdit {
	/// Dashboard-specific checks (general validation is done by `Config::validate`).
	/// Values identical to the current configuration are always accepted (they may come from
	/// config.toml, which the host administrator controls). Errors are written in language `l`.
	pub fn check(&self, current: &Config, l: Lang) -> Result<(), String> {
		check_text(tr!(l, en: "Server address", fr: "Adresse du serveur"), &self.server.address, 255, l)?;
		check_text(tr!(l, en: "Nickname", fr: "Pseudo"), &self.server.nickname, 30, l)?;
		check_text(tr!(l, en: "Channel", fr: "Canal"), &self.server.channel, 255, l)?;
		for p in [&self.server.password, &self.server.channel_password, &self.spotify.client_secret].into_iter().flatten() {
			check_text(tr!(l, en: "Password", fr: "Mot de passe"), p, 255, l)?;
		}
		check_text(tr!(l, en: "Prefix", fr: "Préfixe"), &self.bot.command_prefix, 5, l)?;
		if self.bot.admins.len() > 100 {
			return Err(tr!(l, en: "Too many administrators (100 at most).", fr: "Trop d'administrateurs (100 maximum).").into());
		}
		for a in &self.bot.admins {
			check_text(tr!(l, en: "Administrator identifier", fr: "Identifiant administrateur"), a, 100, l)?;
		}
		if self.tools.ytdlp_args != current.tools.ytdlp_args {
			check_ytdlp_args(&self.tools.ytdlp_args, l)?;
		}
		if self.tools.cookies_file != current.tools.cookies_file {
			check_cookies_file(&self.tools.cookies_file, l)?;
		}
		let proxy = self.tools.proxy.trim();
		if !proxy.is_empty() && proxy != current.tools.proxy {
			let ok_scheme = ["http://", "https://", "socks4://", "socks4a://", "socks5://", "socks5h://"]
				.iter()
				.any(|s| proxy.to_ascii_lowercase().starts_with(s));
			if !ok_scheme || proxy.contains(char::is_whitespace) || proxy.len() > 300 {
				return Err(tr!(l,
					en: "Invalid proxy (e.g. socks5://127.0.0.1:1080).",
					fr: "Proxy invalide (ex. socks5://127.0.0.1:1080).",
				)
				.into());
			}
		}
		check_text(tr!(l, en: "Spotify client ID", fr: "Identifiant Spotify"), &self.spotify.client_id, 100, l)?;
		if self.dashboard.allowed_networks.len() > 50 {
			return Err(
				tr!(l, en: "Too many allowed networks (50 at most).", fr: "Trop de réseaux autorisés (50 maximum).").into()
			);
		}
		for n in &self.dashboard.allowed_networks {
			check_text(tr!(l, en: "Allowed network", fr: "Réseau autorisé"), n, 60, l)?;
		}
		if let Some(proxies) = &self.dashboard.trusted_proxies {
			if proxies.len() > 50 {
				return Err(tr!(l,
					en: "Too many trusted proxies (50 at most).",
					fr: "Trop de proxys de confiance (50 maximum).",
				)
				.into());
			}
			for n in proxies {
				check_text(tr!(l, en: "Trusted proxy", fr: "Proxy de confiance"), n, 60, l)?;
			}
		}
		Ok(())
	}

	/// Applies the changes to the "stored" configuration. Fields forced by an environment
	/// variable (`locked`) are ignored.
	pub fn apply(self, c: &mut Config, locked: &[&'static str]) {
		let free = |f: &str| !locked.contains(&f);
		if free("server.address") {
			c.server.address = self.server.address.trim().to_string();
		}
		if free("server.nickname") {
			c.server.nickname = self.server.nickname.trim().to_string();
		}
		if free("server.channel") {
			c.server.channel = self.server.channel.trim().to_string();
		}
		if free("server.password") {
			if let Some(p) = self.server.password {
				c.server.password = p;
			}
		}
		if free("server.channel_password") {
			if let Some(p) = self.server.channel_password {
				c.server.channel_password = p;
			}
		}
		// Missing from an older dashboard: the language stays as it was.
		let language = self.bot.language.or(c.bot.language);
		c.bot = self.bot;
		c.bot.language = language;
		// Admin UIDs: surrounding spaces trimmed, empty lines ignored.
		c.bot.admins = c.bot.admins.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
		c.audio = self.audio;
		c.tools.cookies_file = self.tools.cookies_file.trim().to_string();
		c.tools.ytdlp_args = self.tools.ytdlp_args;
		c.tools.proxy = self.tools.proxy.trim().to_string();
		c.tools.soundcloud_fallback = self.tools.soundcloud_fallback;
		c.tools.youtube_music = self.tools.youtube_music;
		if free("spotify.client_id") {
			c.spotify.client_id = self.spotify.client_id.trim().to_string();
		}
		if free("spotify.client_secret") {
			if let Some(s) = self.spotify.client_secret {
				c.spotify.client_secret = s.trim().to_string();
			}
		}
		c.idle = self.idle;
		c.dashboard.allowed_networks =
			self.dashboard.allowed_networks.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
		c.dashboard.session_hours = self.dashboard.session_hours;
		if let Some(proxies) = self.dashboard.trusted_proxies {
			c.dashboard.trusted_proxies = proxies.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(a: &[&str]) -> Vec<String> {
		a.iter().map(|s| s.to_string()).collect()
	}

	#[test]
	fn ytdlp_allowlist() {
		assert!(check_ytdlp_args(&v(&["--force-ipv4"]), Lang::Fr).is_ok());
		assert!(check_ytdlp_args(&v(&["--extractor-args", "youtube:player_client=web"]), Lang::Fr).is_ok());
		assert!(check_ytdlp_args(&v(&["--retries=5"]), Lang::Fr).is_ok());
		assert!(check_ytdlp_args(&v(&["--exec", "rm -rf /"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["--exec=touch /tmp/x"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["-o", "/etc/passwd"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["--config-location", "/x"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["--user-agent"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["--user-agent", "--exec"]), Lang::Fr).is_err());
		assert!(check_ytdlp_args(&v(&["--force-ipv4=1"]), Lang::Fr).is_err());
	}

	#[test]
	fn check_messages() {
		let fr = check_ytdlp_args(&v(&["--exec"]), Lang::Fr).unwrap_err();
		assert!(fr.starts_with("Option yt-dlp « --exec » non autorisée depuis le tableau de bord"), "{}", fr);
		let en = check_ytdlp_args(&v(&["--exec"]), Lang::En).unwrap_err();
		assert!(en.starts_with("The yt-dlp option \"--exec\" is not allowed from the dashboard"), "{}", en);
		assert_eq!(check_text("Pseudo", "\u{7}", 30, Lang::Fr).unwrap_err(), "Pseudo : valeur invalide ou trop longue.");
		assert_eq!(
			check_cookies_file("../x", Lang::Fr).unwrap_err(),
			"Fichier cookies : indique juste un nom de fichier « .txt » placé dans le dossier data/ (ex. cookies.txt)."
		);
		let texts = [
			en,
			check_ytdlp_args(&v(&["--user-agent"]), Lang::En).unwrap_err(),
			check_ytdlp_args(&v(&["\u{7}"]), Lang::En).unwrap_err(),
			check_ytdlp_args(&vec!["-4".to_string(); 41], Lang::En).unwrap_err(),
			check_cookies_file("../x", Lang::En).unwrap_err(),
			check_text("Nickname", "\u{7}", 30, Lang::En).unwrap_err(),
		];
		for t in &texts {
			crate::i18n::tests::assert_english(t);
		}
		// Field names follow the language of the request.
		let mut c = Config::default();
		c.server.nickname = "x".repeat(40);
		let edit = ConfigEdit {
			server: ServerEdit {
				address: String::new(),
				nickname: "x".repeat(40),
				channel: String::new(),
				password: None,
				channel_password: None,
			},
			bot: BotConfig::default(),
			audio: AudioConfig::default(),
			tools: ToolsEdit {
				cookies_file: String::new(),
				ytdlp_args: vec![],
				proxy: "ftp://x".into(),
				soundcloud_fallback: false,
				youtube_music: true,
			},
			spotify: SpotifyEdit { client_id: String::new(), client_secret: None },
			idle: IdleConfig::default(),
			dashboard: DashboardEdit { allowed_networks: vec!["10.0.0.0/8".into()], session_hours: 24, trusted_proxies: None },
		};
		assert_eq!(edit.check(&c, Lang::Fr).unwrap_err(), "Pseudo : valeur invalide ou trop longue.");
		assert_eq!(edit.check(&c, Lang::En).unwrap_err(), "Nickname: value invalid or too long.");
	}

	#[test]
	fn cookies_names() {
		assert!(check_cookies_file("cookies.txt", Lang::Fr).is_ok());
		assert!(check_cookies_file("", Lang::Fr).is_ok());
		assert!(check_cookies_file("../etc/passwd", Lang::Fr).is_err());
		assert!(check_cookies_file("/etc/x.txt", Lang::Fr).is_err());
		assert!(check_cookies_file("settings.json", Lang::Fr).is_err());
		assert!(check_cookies_file(".hidden.txt", Lang::Fr).is_err());
		assert!(check_cookies_file("cookies.json", Lang::Fr).is_err());
		assert!(check_cookies_file("yt-dlp.conf.txt", Lang::Fr).is_err());
		assert!(check_cookies_file("YT-DLP.conf.txt", Lang::Fr).is_err());
		assert!(check_cookies_file("config.txt", Lang::Fr).is_err());
		assert!(check_cookies_file("youtube-dl.conf.txt", Lang::Fr).is_err());
	}

	#[test]
	fn secrets_and_locks() {
		let mut c = Config::default();
		c.server.password = "ancien".into();
		c.spotify.client_secret = "secret".into();
		c.ui.christmas = true;
		let edit = ConfigEdit {
			server: ServerEdit {
				address: " ts.exemple.fr ".into(),
				nickname: "Barde".into(),
				channel: "Musique".into(),
				password: None,
				channel_password: Some("canal".into()),
			},
			bot: BotConfig { admins: vec![" u1= ".into(), "  ".into(), "u2=".into()], ..Default::default() },
			audio: AudioConfig::default(),
			tools: ToolsEdit {
				cookies_file: String::new(),
				ytdlp_args: vec![],
				proxy: String::new(),
				soundcloud_fallback: false,
				youtube_music: true,
			},
			spotify: SpotifyEdit { client_id: "abc".into(), client_secret: None },
			idle: IdleConfig::default(),
			dashboard: DashboardEdit {
				allowed_networks: vec!["192.168.0.0/16".into()],
				session_hours: 24,
				trusted_proxies: Some(vec![" 127.0.0.1/32 ".into(), String::new()]),
			},
		};
		edit.apply(&mut c, &["server.nickname"]);
		assert_eq!(c.server.address, "ts.exemple.fr");
		assert_eq!(c.server.password, "ancien", "password unchanged when None");
		assert_eq!(c.server.channel_password, "canal");
		assert_eq!(c.server.nickname, "WEJDENE", "field locked by the environment");
		assert_eq!(c.spotify.client_secret, "secret");
		assert_eq!(c.dashboard.trusted_proxies, ["127.0.0.1/32"]);
		assert_eq!(c.bot.admins, ["u1=", "u2="], "UIDs cleaned up");
		assert!(c.ui.christmas, "Christmas theme unchanged: it has its own switch");
	}

	#[test]
	fn language_edit() {
		let mut c = Config::default();
		c.bot.language = Some(crate::i18n::Lang::Fr);
		let v = serde_json::to_value(view(&c, false, false, String::new())).unwrap();
		assert_eq!(v["bot"]["language"], "fr");
		assert_eq!(serde_json::to_value(view(&Config::default(), false, false, String::new())).unwrap()["bot"]["language"], "en");
		// Older dashboard: no language in the bot section, unchanged.
		let bot: BotConfig = serde_json::from_str(r#"{"command_prefix":"!"}"#).unwrap();
		assert_eq!(bot.language, None);
		let edit = |bot: BotConfig| ConfigEdit {
			server: ServerEdit {
				address: String::new(),
				nickname: "Barde".into(),
				channel: String::new(),
				password: None,
				channel_password: None,
			},
			bot,
			audio: AudioConfig::default(),
			tools: ToolsEdit {
				cookies_file: String::new(),
				ytdlp_args: vec![],
				proxy: String::new(),
				soundcloud_fallback: false,
				youtube_music: true,
			},
			spotify: SpotifyEdit { client_id: String::new(), client_secret: None },
			idle: IdleConfig::default(),
			dashboard: DashboardEdit { allowed_networks: vec!["10.0.0.0/8".into()], session_hours: 24, trusted_proxies: None },
		};
		edit(bot).apply(&mut c, &[]);
		assert_eq!(c.lang(), crate::i18n::Lang::Fr);
		let bot: BotConfig = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
		edit(bot).apply(&mut c, &[]);
		assert_eq!(c.lang(), crate::i18n::Lang::En);
		assert!(serde_json::from_str::<BotConfig>(r#"{"language":"de"}"#).is_err());
	}

	#[test]
	fn trusted_proxies_kept_when_absent() {
		let json = r#"{"allowed_networks":["10.0.0.0/8"],"session_hours":24}"#;
		let edit: DashboardEdit = serde_json::from_str(json).unwrap();
		assert!(edit.trusted_proxies.is_none(), "older dashboard: field missing");
		let mut c = Config::default();
		c.dashboard.trusted_proxies = vec!["10.0.0.1/32".into()];
		let full = ConfigEdit {
			server: ServerEdit {
				address: String::new(),
				nickname: "Barde".into(),
				channel: String::new(),
				password: None,
				channel_password: None,
			},
			bot: BotConfig::default(),
			audio: AudioConfig::default(),
			tools: ToolsEdit {
				cookies_file: String::new(),
				ytdlp_args: vec![],
				proxy: String::new(),
				soundcloud_fallback: false,
				youtube_music: true,
			},
			spotify: SpotifyEdit { client_id: String::new(), client_secret: None },
			idle: IdleConfig::default(),
			dashboard: edit,
		};
		assert!(full.check(&c, Lang::Fr).is_ok());
		full.apply(&mut c, &[]);
		assert_eq!(c.dashboard.trusted_proxies, ["10.0.0.1/32"]);
	}
}
