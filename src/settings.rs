//! Settings changed from the dashboard, saved in `settings.json` (next to the identity file).
//! They override `config.toml`; environment variables override everything.
//!
//! The file may contain passwords (TeamSpeak server, Spotify): it is created with
//! restricted permissions (read/write for the owner only).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{AudioConfig, BotConfig, Config, IdleConfig, SpotifyConfig, UiConfig};
use crate::i18n::Lang;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ServerSettings {
	pub address: String,
	pub password: String,
	pub nickname: String,
	pub channel: String,
	pub channel_password: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ToolsSettings {
	pub cookies_file: String,
	pub ytdlp_args: Vec<String>,
	pub proxy: String,
	pub soundcloud_fallback: bool,
	/// Missing from older files: enabled.
	#[serde(default = "crate::config::yes")]
	pub youtube_music: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DashboardSettings {
	pub allowed_networks: Vec<String>,
	pub session_hours: u64,
	pub trusted_proxies: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	pub server: Option<ServerSettings>,
	pub bot: Option<BotConfig>,
	pub audio: Option<AudioConfig>,
	pub tools: Option<ToolsSettings>,
	pub spotify: Option<SpotifyConfig>,
	pub idle: Option<IdleConfig>,
	pub dashboard: Option<DashboardSettings>,
	/// Dashboard appearance (Christmas theme). Missing from older files.
	pub ui: Option<UiConfig>,
	pub video: Option<crate::config::VideoConfig>,
	/// Bot language, kept apart from the `bot` section so that saving it does not freeze the other
	/// `[bot]` values of config.toml. Missing from older files (see `initial_language`).
	pub language: Option<Lang>,
	/// Dashboard password (Argon2 hash), set from the dashboard.
	pub dashboard_password_hash: Option<String>,
	/// Current volume (kept across restarts).
	pub volume: Option<u8>,
}

fn server_of(c: &Config) -> ServerSettings {
	ServerSettings {
		address: c.server.address.clone(),
		password: c.server.password.clone(),
		nickname: c.server.nickname.clone(),
		channel: c.server.channel.clone(),
		channel_password: c.server.channel_password.clone(),
	}
}

fn tools_of(c: &Config) -> ToolsSettings {
	ToolsSettings {
		cookies_file: c.tools.cookies_file.clone(),
		ytdlp_args: c.tools.ytdlp_args.clone(),
		proxy: c.tools.proxy.clone(),
		soundcloud_fallback: c.tools.soundcloud_fallback,
		youtube_music: c.tools.youtube_music,
	}
}

fn dashboard_of(c: &Config) -> DashboardSettings {
	DashboardSettings {
		allowed_networks: c.dashboard.allowed_networks.clone(),
		session_hours: c.dashboard.session_hours,
		trusted_proxies: c.dashboard.trusted_proxies.clone(),
	}
}

/// Settings sections (used to drop an invalid section).
pub const SECTIONS: &[&str] = &["server", "bot", "audio", "tools", "spotify", "idle", "dashboard", "ui", "video"];

impl Settings {
	/// Records the "stored" configuration (without environment variables), keeping only the
	/// sections that differ from config.toml (`base`): a later change to config.toml is thus
	/// still taken into account for everything that was not changed here.
	pub fn capture(&mut self, stored: &Config, base: &Config) {
		fn keep<T: PartialEq>(v: T, b: T) -> Option<T> {
			if v == b {
				None
			} else {
				Some(v)
			}
		}
		self.server = keep(server_of(stored), server_of(base));
		// The language is compared on its own; the `bot` section is stored without it.
		let (mut bot, mut base_bot) = (stored.bot.clone(), base.bot.clone());
		self.language = keep(bot.language.take(), base_bot.language.take()).flatten();
		self.bot = keep(bot, base_bot);
		self.audio = keep(stored.audio.clone(), base.audio.clone());
		self.tools = keep(tools_of(stored), tools_of(base));
		self.spotify = keep(stored.spotify.clone(), base.spotify.clone());
		self.idle = keep(stored.idle.clone(), base.idle.clone());
		self.dashboard = keep(dashboard_of(stored), dashboard_of(base));
		self.video = keep(stored.video.clone(), base.video.clone());
		self.ui = keep(stored.ui.clone(), base.ui.clone());
	}

	/// Copy without the `name` section.
	pub fn without_section(&self, name: &str) -> Settings {
		let mut s = self.clone();
		match name {
			"server" => s.server = None,
			"bot" => s.bot = None,
			"audio" => s.audio = None,
			"tools" => s.tools = None,
			"spotify" => s.spotify = None,
			"idle" => s.idle = None,
			"dashboard" => s.dashboard = None,
			"ui" => s.ui = None,
			"video" => s.video = None,
			_ => {}
		}
		s
	}
}

/// Whether the bot already ran with this configuration before this start: config.toml exists,
/// or the data directory (next to the identity file) holds a file an earlier version wrote:
/// settings.json, the identity file (created on every start, so an install configured only with
/// environment variables has it even without config.toml or settings.json), the listening
/// history or the playlist library. Checked before startup creates any of them.
pub fn is_existing_install(config_file: &Path, identity_file: &Path) -> bool {
	let dir = identity_file.parent().unwrap_or_else(|| Path::new(""));
	config_file.exists()
		|| path_for(identity_file).exists()
		|| identity_file.exists()
		|| dir.join("history.jsonl").exists()
		|| dir.join("library.json").exists()
}

/// Language of an install where neither config.toml nor settings.json sets one.
///
/// Rule: an install that already existed before the language setting (see
/// [`is_existing_install`]: config.toml, settings.json, the identity file or another data file is
/// present) keeps French, the only language it ever spoke; a new install (none of them) starts in
/// English. Startup saves the result in settings.json right away, so the choice never changes on
/// its own afterwards (settings.json exists from then on).
pub fn initial_language(existing_install: bool) -> Lang {
	if existing_install {
		Lang::Fr
	} else {
		Lang::En
	}
}

impl Settings {
	/// Resolves the bot language at startup. `stored` is the configuration from config.toml and
	/// settings.json (without environment variables). When neither sets a language, it is chosen
	/// with `initial_language` and recorded in `self.language`; returns `true` when the settings
	/// must then be saved.
	pub fn resolve_language(&mut self, stored: &Config, existing_install: bool) -> bool {
		if stored.bot.language.is_some() {
			return false;
		}
		self.language = Some(initial_language(existing_install));
		true
	}
}

pub fn path_for(identity_file: &Path) -> PathBuf {
	identity_file.parent().map(|d| d.join("settings.json")).unwrap_or_else(|| PathBuf::from("settings.json"))
}

/// Sets aside a settings file that cannot be used (never overwritten).
pub fn set_aside(path: &Path) -> Option<PathBuf> {
	let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
	let dest = path.with_extension(format!("json.invalide-{}", stamp));
	match std::fs::copy(path, &dest) {
		Ok(_) => Some(dest),
		Err(e) => {
			tracing::error!("Could not back up {}: {}", path.display(), e);
			None
		}
	}
}

pub fn load(path: &Path) -> Settings {
	match std::fs::read_to_string(path) {
		Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
			let kept = set_aside(path);
			tracing::error!(
				"{} is unreadable ({}): dashboard settings ignored. Copy kept: {}",
				path.display(),
				e,
				kept.map_or_else(|| "none".to_string(), |p| p.display().to_string())
			);
			Settings::default()
		}),
		Err(_) => Settings::default(),
	}
}

pub fn save(path: &Path, s: &Settings) -> Result<(), String> {
	let tmp = path.with_extension("tmp");
	let res = serde_json::to_string_pretty(s)
		.map_err(|e| e.to_string())
		.and_then(|t| write_private(&tmp, t.as_bytes()).map_err(|e| e.to_string()))
		.and_then(|_| std::fs::rename(&tmp, path).map_err(|e| e.to_string()));
	if let Err(e) = &res {
		tracing::error!("Could not save {}: {}", path.display(), e);
	}
	res
}

/// Writes a file readable only by its owner.
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
	#[cfg(unix)]
	{
		use std::io::Write;
		use std::os::unix::fs::OpenOptionsExt;
		let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
		f.write_all(data)
	}
	#[cfg(not(unix))]
	{
		std::fs::write(path, data)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn old_format_still_loads() {
		let s: Settings = serde_json::from_str(
			r#"{"idle":{"pause_when_alone":true,"stop_when_alone_minutes":1,"return_home_minutes":1,"away_minutes":1},"volume":40}"#,
		)
		.unwrap();
		assert_eq!(s.volume, Some(40));
		assert_eq!(s.idle.as_ref().unwrap().stop_when_alone_minutes, 1);
		assert!(s.server.is_none());
		assert!(s.ui.is_none(), "older file: no ui section");
		assert!(!Config::compose_without_env(&Config::default(), &s).ui.christmas, "Christmas theme disabled");
	}

	#[test]
	fn christmas_theme_saved_and_reloaded() {
		let base = Config::default();
		let mut stored = Config::compose_without_env(&base, &Settings::default());
		stored.ui.christmas = true;
		let mut s = Settings::default();
		s.capture(&stored, &base);
		let text = serde_json::to_string(&s).unwrap();
		assert!(text.contains(r#""ui":{"noel":true}"#), "{}", text);
		let back: Settings = serde_json::from_str(&text).unwrap();
		assert!(Config::compose_without_env(&base, &back).ui.christmas);
		// Disabled (same as config.toml): the section is no longer kept.
		stored.ui.christmas = false;
		s.capture(&stored, &base);
		assert!(s.ui.is_none());
		// An invalid section is removed on its own.
		let bad: Result<Settings, _> = serde_json::from_str(r#"{"ui":{"noel":"oui"}}"#);
		assert!(bad.is_err());
		let s = Settings { ui: Some(UiConfig { christmas: true }), volume: Some(30), ..Default::default() };
		let s = s.without_section("ui");
		assert!(s.ui.is_none() && s.volume == Some(30));
	}

	#[test]
	fn initial_language_rule() {
		// New install: English. Existing install: French, as before the setting existed.
		assert_eq!(initial_language(false), Lang::En);
		assert_eq!(initial_language(true), Lang::Fr);
	}

	#[test]
	fn existing_install_detection() {
		let dir = std::env::temp_dir().join(format!("install-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&dir).unwrap();
		let (config, identity) = (dir.join("config.toml"), dir.join("data").join("identity.json"));
		std::fs::create_dir_all(identity.parent().unwrap()).unwrap();
		// Empty data directory, no config.toml: new install.
		assert!(!is_existing_install(&config, &identity));
		// Each file an earlier version left behind marks an existing install. The identity file
		// alone is what an install configured only with environment variables has.
		let data = identity.parent().unwrap();
		for file in
			[config.clone(), data.join("settings.json"), identity.clone(), data.join("history.jsonl"), data.join("library.json")]
		{
			std::fs::write(&file, "{}").unwrap();
			assert!(is_existing_install(&config, &identity), "{}", file.display());
			std::fs::remove_file(&file).unwrap();
		}
		assert!(!is_existing_install(&config, &identity));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn language_resolved_once_and_saved() {
		let base = Config::default();
		// Existing settings.json without a language: French, recorded.
		let mut s: Settings = serde_json::from_str(r#"{"volume":40}"#).unwrap();
		let stored = Config::compose_without_env(&base, &s);
		assert!(s.resolve_language(&stored, true));
		assert_eq!(s.language, Some(Lang::Fr));
		let text = serde_json::to_string(&s).unwrap();
		assert!(text.contains(r#""language":"fr""#), "{}", text);
		// Next start: the file now has a language, nothing changes.
		let mut back: Settings = serde_json::from_str(&text).unwrap();
		let stored = Config::compose_without_env(&base, &back);
		assert_eq!(stored.lang(), Lang::Fr);
		assert!(!back.resolve_language(&stored, true));
		// New install: English, recorded too (settings.json will exist on the next start).
		let mut fresh = Settings::default();
		assert!(fresh.resolve_language(&Config::compose_without_env(&base, &fresh), false));
		assert_eq!(fresh.language, Some(Lang::En));
		// A language in config.toml wins and nothing is written.
		let toml_fr: Config = toml::from_str("[bot]\nlanguage = \"fr\"").unwrap();
		let mut s = Settings::default();
		assert!(!s.resolve_language(&Config::compose_without_env(&toml_fr, &s), true));
		assert_eq!(s.language, None);
	}

	#[test]
	fn language_stored_apart_from_bot_section() {
		let base: Config = toml::from_str("[bot]\nmax_queue = 50").unwrap();
		let mut stored = Config::compose_without_env(&base, &Settings::default());
		stored.bot.language = Some(Lang::Fr);
		let mut s = Settings::default();
		s.capture(&stored, &base);
		assert_eq!(s.language, Some(Lang::Fr));
		assert!(s.bot.is_none(), "only the language changed: the [bot] values of config.toml stay live");
		// A changed bot value: the section is stored, without the language.
		stored.bot.max_queue = 60;
		s.capture(&stored, &base);
		let text = serde_json::to_string(s.bot.as_ref().unwrap()).unwrap();
		assert!(!text.contains("language"), "{}", text);
		assert_eq!(s.bot.as_ref().unwrap().max_queue, 60);
		assert_eq!(Config::compose_without_env(&base, &s).lang(), Lang::Fr);
		// Same language as config.toml: not stored.
		let base_fr: Config = toml::from_str("[bot]\nlanguage = \"fr\"").unwrap();
		s.capture(&stored, &base_fr);
		assert_eq!(s.language, None);
	}

	#[test]
	fn capture_round_trip() {
		let mut cfg = Config::default();
		cfg.server.address = "ts.exemple.fr".into();
		cfg.bot.public_messages = false;
		let mut s = Settings::default();
		s.capture(&cfg, &Config::default());
		let back = Config::compose_without_env(&Config::default(), &s);
		assert_eq!(back.server.address, "ts.exemple.fr");
		assert!(!back.bot.public_messages);
		// Only the changed sections are kept.
		assert!(s.server.is_some() && s.bot.is_some());
		assert!(s.audio.is_none() && s.idle.is_none() && s.tools.is_none() && s.dashboard.is_none());
	}
}
