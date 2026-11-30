//! Settings changed from the dashboard, saved in `settings.json` (next to the identity file).
//! They override `config.toml`; environment variables override everything.
//!
//! The file may contain passwords (TeamSpeak server, Spotify): it is created with
//! restricted permissions (read/write for the owner only).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{AudioConfig, BotConfig, Config, IdleConfig, SpotifyConfig, UiConfig};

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
pub const SECTIONS: &[&str] = &["server", "bot", "audio", "tools", "spotify", "idle", "dashboard", "ui"];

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
		self.bot = keep(stored.bot.clone(), base.bot.clone());
		self.audio = keep(stored.audio.clone(), base.audio.clone());
		self.tools = keep(tools_of(stored), tools_of(base));
		self.spotify = keep(stored.spotify.clone(), base.spotify.clone());
		self.idle = keep(stored.idle.clone(), base.idle.clone());
		self.dashboard = keep(dashboard_of(stored), dashboard_of(base));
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
			_ => {}
		}
		s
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
