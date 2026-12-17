use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
	pub server: ServerConfig,
	pub bot: BotConfig,
	pub audio: AudioConfig,
	pub video: VideoConfig,
	pub tools: ToolsConfig,
	pub spotify: SpotifyConfig,
	pub idle: IdleConfig,
	pub dashboard: DashboardConfig,
	pub ui: UiConfig,
	/// Fields forced by an environment variable (cannot be changed from the dashboard).
	#[serde(skip)]
	pub env_locked: Vec<&'static str>,
	/// Directory of the configuration file (relative paths are resolved from here).
	#[serde(skip)]
	pub dir: PathBuf,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
	#[default]
	Auto,
	Vp8,
	H264,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SkipCategory {
	Sponsor,
	SelfPromo,
	Intro,
	Outro,
	Interaction,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct VideoConfig {
	pub enabled: bool,
	pub sponsorblock: bool,
	pub skip_categories: Vec<SkipCategory>,
	pub twitch_ad_filter: bool,
	pub advertised_ip: Option<std::net::Ipv4Addr>,
	pub public_ip: bool,
	pub height: u16,
	pub fps: u16,
	pub bitrate_kbps: u32,
	pub adaptive: bool,
	pub codec: VideoCodec,
	pub hardware: bool,
	pub max_viewers: usize,
	pub idle_seconds: u64,
}

impl Default for VideoConfig {
	fn default() -> Self {
		Self {
			enabled: false,
			sponsorblock: false,
			skip_categories: vec![SkipCategory::Sponsor],
			twitch_ad_filter: false,
			advertised_ip: None,
			public_ip: false,
			height: 1080,
			fps: 0,
			bitrate_kbps: 0,
			adaptive: true,
			codec: VideoCodec::Auto,
			hardware: true,
			max_viewers: 8,
			idle_seconds: 90,
		}
	}
}

impl VideoConfig {
	pub fn valid(&self) -> bool {
		matches!(self.height, 480 | 720 | 1080)
			&& (!self.sponsorblock || !self.skip_categories.is_empty())
			&& self.skip_categories.len() <= 5
			&& self.skip_categories.iter().enumerate().all(|(i, c)| !self.skip_categories[..i].contains(c))
			&& matches!(self.fps, 0 | 24 | 25 | 30 | 50 | 60)
			&& (self.bitrate_kbps == 0 || (500..=12000).contains(&self.bitrate_kbps))
			&& (1..=32).contains(&self.max_viewers)
			&& (15..=900).contains(&self.idle_seconds)
			&& self.advertised_ip.is_none_or(|ip| {
				!self.public_ip && !ip.is_unspecified() && !ip.is_broadcast() && !ip.is_multicast() && !ip.is_loopback()
			})
	}
}

/// Automatic behaviour when nobody is listening or when the bot is not playing anything.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct IdleConfig {
	/// Pause the music when the bot's channel is empty, resume when someone comes back.
	pub pause_when_alone: bool,
	/// Stop the music and clear the queue if the channel stays empty for this many minutes (0 = never).
	pub stop_when_alone_minutes: u64,
	/// Go back to the starting channel after this many minutes without music (0 = never).
	pub return_home_minutes: u64,
	/// Switch to "away" status after this many minutes without music (0 = never).
	pub away_minutes: u64,
}

impl Default for IdleConfig {
	fn default() -> Self {
		Self { pause_when_alone: true, stop_when_alone_minutes: 15, return_home_minutes: 10, away_minutes: 10 }
	}
}

impl IdleConfig {
	pub fn sanitize(&mut self) {
		let cap = 24 * 60;
		self.stop_when_alone_minutes = self.stop_when_alone_minutes.min(cap);
		self.return_home_minutes = self.return_home_minutes.min(cap);
		self.away_minutes = self.away_minutes.min(cap);
	}
}

/// Dashboard appearance, shared by everyone.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct UiConfig {
	/// Christmas theme: falling snow, garland and festive colours on every page.
	#[serde(rename = "noel")]
	pub christmas: bool,
}

/// Web dashboard.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DashboardConfig {
	pub enabled: bool,
	/// Listen address, e.g. "0.0.0.0:8080".
	pub listen: String,
	/// Forced password. Empty = password managed from the dashboard
	/// (an initial password is generated on first start).
	pub password: String,
	/// Networks allowed to open the dashboard (default: local network only).
	pub allowed_networks: Vec<String>,
	/// How long a login lasts before the password must be entered again.
	pub session_hours: u64,
	/// Reverse proxies (CIDR) whose X-Forwarded-For header is trusted to find the visitor's
	/// address. Empty: the address of the connection is used.
	pub trusted_proxies: Vec<String>,
}

impl Default for DashboardConfig {
	fn default() -> Self {
		Self {
			enabled: true,
			listen: "0.0.0.0:8080".into(),
			password: String::new(),
			allowed_networks: [
				"127.0.0.0/8",
				"10.0.0.0/8",
				"172.16.0.0/12",
				"192.168.0.0/16",
				"100.64.0.0/10",
				"::1/128",
				"fc00::/7",
				"fe80::/10",
			]
			.iter()
			.map(|s| s.to_string())
			.collect(),
			session_hours: 24 * 7,
			trusted_proxies: Vec::new(),
		}
	}
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
	/// Server address: `ts.exemple.fr`, `ts.exemple.fr:9987` or an IP.
	pub address: String,
	/// Server password (empty if none).
	pub password: String,
	/// Bot nickname.
	pub nickname: String,
	/// Channel to join on startup (`Musique` or `Parent/Child`). Empty = default channel.
	pub channel: String,
	/// Channel password (empty if none).
	pub channel_password: String,
	/// File where the bot identity is stored (created automatically).
	pub identity_file: PathBuf,
	/// Minimum security level of the generated identity.
	pub identity_level: u8,
}

impl Default for ServerConfig {
	fn default() -> Self {
		Self {
			address: String::new(),
			password: String::new(),
			nickname: "WEJDENE".into(),
			channel: String::new(),
			channel_password: String::new(),
			identity_file: PathBuf::from("identity.json"),
			identity_level: 8,
		}
	}
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct BotConfig {
	/// Command prefix in the chat.
	pub command_prefix: String,
	/// Also answer commands sent in the server chat.
	pub listen_server_chat: bool,
	/// Public messages: if `false`, the bot never writes in the channel or server chat
	/// (no announcements) and answers commands in a private message.
	pub public_messages: bool,
	/// Announce every new track in the channel chat.
	pub announce_tracks: bool,
	/// Maximum number of tracks in the queue.
	pub max_queue: usize,
	/// Maximum number of tracks imported from a playlist or album.
	pub max_playlist: usize,
	/// TeamSpeak UIDs allowed to use sensitive commands
	/// (stop, clear, volume, join). Empty = everyone.
	pub admins: Vec<String>,
	/// Language of the chat replies and announcements ("en" or "fr"), also the dashboard default.
	/// `None` only before startup resolves it (see `crate::settings::initial_language`); read it
	/// through `Config::lang`. Saved in settings.json on its own, outside the `bot` section.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub language: Option<Lang>,
}

impl Default for BotConfig {
	fn default() -> Self {
		Self {
			command_prefix: "!".into(),
			listen_server_chat: false,
			public_messages: true,
			announce_tracks: true,
			max_queue: 1000,
			max_playlist: 300,
			admins: Vec::new(),
			language: None,
		}
	}
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AudioConfig {
	/// Volume on startup (0-100).
	pub volume: u8,
	/// Maximum volume allowed through the `!volume` command (0-100).
	pub max_volume: u8,
	/// Opus bitrate in kbit/s (32-192).
	pub bitrate_kbps: u32,
	/// Normalise track loudness (ffmpeg `loudnorm` filter).
	pub normalize: bool,
	/// Seconds of audio buffered per track.
	pub buffer_seconds: u32,
}

impl Default for AudioConfig {
	fn default() -> Self {
		Self { volume: 50, max_volume: 100, bitrate_kbps: 96, normalize: false, buffer_seconds: 10 }
	}
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsConfig {
	/// Path to yt-dlp.
	pub ytdlp: String,
	/// Path to ffmpeg.
	pub ffmpeg: String,
	/// Cookies file (Netscape format) for YouTube, useful when YouTube asks for a sign-in.
	pub cookies_file: String,
	/// Extra arguments passed to yt-dlp.
	pub ytdlp_args: Vec<String>,
	/// Proxy used by yt-dlp (YouTube, Spotify to YouTube, ...), e.g. `socks5://127.0.0.1:1080`.
	/// Lets YouTube traffic go through a residential connection when YouTube blocks the server.
	pub proxy: String,
	/// If YouTube rejects the server, play tracks through SoundCloud instead.
	pub soundcloud_fallback: bool,
	/// Search YouTube Music first (official album versions) for Spotify / Apple Music
	/// tracks and text searches, before regular YouTube.
	pub youtube_music: bool,
}

/// `true` default value for serde.
pub fn yes() -> bool {
	true
}

impl Default for ToolsConfig {
	fn default() -> Self {
		Self {
			ytdlp: "yt-dlp".into(),
			ffmpeg: "ffmpeg".into(),
			cookies_file: String::new(),
			ytdlp_args: Vec::new(),
			proxy: String::new(),
			soundcloud_fallback: false,
			youtube_music: true,
		}
	}
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct SpotifyConfig {
	/// Optional and rarely needed: credentials of a Spotify application (developer.spotify.com).
	/// Without them the bot already reads whole playlists, like the web player does for a visitor;
	/// the key is used first for tracks and albums (ISRC code), and as a last resort for
	/// playlists (Spotify restricts it to playlists owned by the key's owner).
	pub client_id: String,
	pub client_secret: String,
}

/// A configuration value refused by [`Config::validate`]. Its `Display` is English (startup
/// console); the dashboard shows [`ConfigError::message`] in the language of the request
/// (see [`error_text`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
	Video,
	Nickname,
	AddressSpace,
	Prefix,
	NoNetwork,
	Network(String),
	TrustedProxy(String),
}

impl ConfigError {
	pub fn message(&self, l: Lang) -> String {
		match self {
			ConfigError::Video => tr!(l, en: "Invalid video settings.", fr: "Réglages vidéo invalides.").into(),
			ConfigError::Nickname => tr!(l,
				en: "The bot's nickname must be 3 to 30 characters long (TeamSpeak limit)",
				fr: "Le pseudo du bot doit faire entre 3 et 30 caractères (limite TeamSpeak)",
			)
			.into(),
			ConfigError::AddressSpace => tr!(l,
				en: "The server address must not contain spaces",
				fr: "L'adresse du serveur ne doit pas contenir d'espace",
			)
			.into(),
			ConfigError::Prefix => tr!(l,
				en: "The command prefix must be 1 to 5 characters long",
				fr: "Le préfixe des commandes doit faire entre 1 et 5 caractères",
			)
			.into(),
			ConfigError::NoNetwork => tr!(l,
				en: "The dashboard needs at least one allowed network",
				fr: "Il faut au moins un réseau autorisé pour le tableau de bord",
			)
			.into(),
			ConfigError::Network(n) => tr!(l,
				en: format!("Invalid allowed network: \"{}\" (example: 192.168.1.0/24)", n),
				fr: format!("Réseau autorisé invalide : « {} » (exemple : 192.168.1.0/24)", n),
			),
			ConfigError::TrustedProxy(n) => tr!(l,
				en: format!("Invalid trusted proxy: \"{}\" (example: 127.0.0.1/32)", n),
				fr: format!("Proxy de confiance invalide : « {} » (exemple : 127.0.0.1/32)", n),
			),
		}
	}
}

impl std::fmt::Display for ConfigError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.message(Lang::En))
	}
}

impl std::error::Error for ConfigError {}

/// Text of an error from [`Config::compose`] or [`Config::validate`] in language `l` (other
/// errors keep their own text).
pub fn error_text(e: &anyhow::Error, l: Lang) -> String {
	match e.downcast_ref::<ConfigError>() {
		Some(c) => c.message(l),
		None => e.to_string(),
	}
}

impl Config {
	/// Reads `config.toml` (base values, without environment variables). Errors are shown on the
	/// startup console, in English.
	pub fn load_file(path: &Path) -> Result<Self> {
		let mut cfg: Config = if path.exists() {
			let text = std::fs::read_to_string(path).with_context(|| format!("Cannot read {}", path.display()))?;
			toml::from_str(&text).with_context(|| format!("Error in the configuration file {}", path.display()))?
		} else {
			// Normal case: everything is set from the dashboard, the file is optional.
			tracing::info!("No {} file: using dashboard settings and default values", path.display());
			Config::default()
		};
		cfg.dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
		// Relative paths are relative to the configuration file's directory.
		if cfg.server.identity_file.is_relative() {
			cfg.server.identity_file = cfg.dir.join(&cfg.server.identity_file);
		}
		Ok(cfg)
	}

	/// Effective configuration: `config.toml` < dashboard settings (`settings.json`) <
	/// environment variables. The result is validated.
	pub fn compose(base: &Config, layer: &crate::settings::Settings) -> Result<Config> {
		let mut cfg = Self::compose_without_env(base, layer);
		cfg.apply_env();
		cfg.validate()?;
		Ok(cfg)
	}

	/// Like `compose`, without environment variables or validation ("stored" values).
	pub fn compose_without_env(base: &Config, layer: &crate::settings::Settings) -> Config {
		let mut cfg = base.clone();
		cfg.env_locked.clear();
		if let Some(s) = &layer.server {
			cfg.server.address = s.address.clone();
			cfg.server.password = s.password.clone();
			cfg.server.nickname = s.nickname.clone();
			cfg.server.channel = s.channel.clone();
			cfg.server.channel_password = s.channel_password.clone();
		}
		if let Some(b) = &layer.bot {
			// The language is stored on its own (`Settings::language`): a `bot` section never
			// changes it, so the one from config.toml stays unless the dashboard set another.
			let language = cfg.bot.language;
			cfg.bot = b.clone();
			cfg.bot.language = language;
		}
		if let Some(l) = layer.language {
			cfg.bot.language = Some(l);
		}
		if let Some(a) = &layer.audio {
			cfg.audio = a.clone();
		}
		if let Some(t) = &layer.tools {
			cfg.tools.cookies_file = t.cookies_file.clone();
			cfg.tools.ytdlp_args = t.ytdlp_args.clone();
			cfg.tools.proxy = t.proxy.clone();
			cfg.tools.soundcloud_fallback = t.soundcloud_fallback;
			cfg.tools.youtube_music = t.youtube_music;
		}
		if let Some(sp) = &layer.spotify {
			cfg.spotify = sp.clone();
		}
		if let Some(i) = &layer.idle {
			cfg.idle = i.clone();
		}
		if let Some(d) = &layer.dashboard {
			cfg.dashboard.allowed_networks = d.allowed_networks.clone();
			cfg.dashboard.session_hours = d.session_hours;
			cfg.dashboard.trusted_proxies = d.trusted_proxies.clone();
		}
		if let Some(v) = &layer.video {
			cfg.video = v.clone();
		}
		if let Some(u) = &layer.ui {
			cfg.ui = u.clone();
		}
		cfg
	}

	/// Absolute path of the cookies file (relative paths start from the configuration directory).
	pub fn cookies_path(&self) -> String {
		let c = self.tools.cookies_file.trim();
		if c.is_empty() {
			return String::new();
		}
		let p = PathBuf::from(c);
		if p.is_relative() {
			self.dir.join(p).to_string_lossy().into_owned()
		} else {
			c.to_string()
		}
	}

	/// Tools with the cookies path resolved (to pass to the player and to searches).
	pub fn resolved_tools(&self) -> ToolsConfig {
		let mut t = self.tools.clone();
		t.cookies_file = self.cookies_path();
		t
	}

	fn apply_env(&mut self) {
		fn env(name: &str) -> Option<String> {
			std::env::var(name).ok().filter(|v| !v.trim().is_empty())
		}
		let mut locked = Vec::new();
		let mut set = |name: &'static str, field: &'static str, target: &mut String| {
			if let Some(v) = env(name) {
				*target = v;
				locked.push(field);
			}
		};
		set("TS_ADDRESS", "server.address", &mut self.server.address);
		set("TS_PASSWORD", "server.password", &mut self.server.password);
		set("TS_NICKNAME", "server.nickname", &mut self.server.nickname);
		set("TS_CHANNEL", "server.channel", &mut self.server.channel);
		set("TS_CHANNEL_PASSWORD", "server.channel_password", &mut self.server.channel_password);
		set("SPOTIFY_CLIENT_ID", "spotify.client_id", &mut self.spotify.client_id);
		set("SPOTIFY_CLIENT_SECRET", "spotify.client_secret", &mut self.spotify.client_secret);
		set("DASHBOARD_PASSWORD", "dashboard.password", &mut self.dashboard.password);
		self.env_locked = locked;
	}

	/// Language of the bot: chat replies, announcements, and the dashboard default. English
	/// until startup resolves it (`crate::settings::initial_language`).
	pub fn lang(&self) -> Lang {
		self.bot.language.unwrap_or_default()
	}

	/// Whether a TeamSpeak server address is set.
	pub fn is_configured(&self) -> bool {
		!self.server.address.trim().is_empty()
	}

	/// Checks and normalizes the values. A refusal is a [`ConfigError`] (see [`error_text`]).
	pub fn validate(&mut self) -> Result<()> {
		if !self.video.valid() {
			return Err(ConfigError::Video.into());
		}
		let nick = self.server.nickname.trim().chars().count();
		if !(3..=30).contains(&nick) {
			return Err(ConfigError::Nickname.into());
		}
		self.server.nickname = self.server.nickname.trim().to_string();
		self.server.address = self.server.address.trim().to_string();
		if self.server.address.contains(char::is_whitespace) {
			return Err(ConfigError::AddressSpace.into());
		}
		let prefix = self.bot.command_prefix.trim();
		if prefix.is_empty() || prefix.chars().count() > 5 {
			return Err(ConfigError::Prefix.into());
		}
		self.bot.command_prefix = prefix.to_string();
		self.bot.admins = self.bot.admins.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
		self.audio.max_volume = self.audio.max_volume.min(100);
		self.audio.volume = self.audio.volume.min(self.audio.max_volume);
		self.audio.bitrate_kbps = self.audio.bitrate_kbps.clamp(32, 192);
		self.audio.buffer_seconds = self.audio.buffer_seconds.clamp(2, 60);
		self.bot.max_queue = self.bot.max_queue.clamp(1, 10_000);
		self.bot.max_playlist = self.bot.max_playlist.clamp(1, 5_000);
		self.server.identity_level = self.server.identity_level.min(20);
		self.idle.sanitize();
		self.dashboard.session_hours = self.dashboard.session_hours.clamp(1, 24 * 90);
		self.tools.ytdlp_args = self.tools.ytdlp_args.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
		if self.dashboard.allowed_networks.is_empty() {
			return Err(ConfigError::NoNetwork.into());
		}
		for n in &self.dashboard.allowed_networks {
			if n.trim().parse::<ipnet::IpNet>().is_err() {
				return Err(ConfigError::Network(n.clone()).into());
			}
		}
		self.dashboard.trusted_proxies =
			self.dashboard.trusted_proxies.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
		for n in &self.dashboard.trusted_proxies {
			if n.parse::<ipnet::IpNet>().is_err() {
				return Err(ConfigError::TrustedProxy(n.clone()).into());
			}
		}
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn example_config_is_valid() {
		let mut cfg: Config = toml::from_str(include_str!("../config.example.toml")).unwrap();
		cfg.validate().unwrap();
		assert_eq!(cfg.server.nickname, "WEJDENE");
		assert_eq!(cfg.audio.volume, 50);
		assert!(cfg.bot.public_messages);
	}

	#[test]
	fn layers() {
		use crate::settings::{ServerSettings, Settings};
		let base: Config = toml::from_str("[server]\naddress = \"1.2.3.4\"\npassword = \"base\"").unwrap();
		let mut layer = Settings::default();
		assert_eq!(Config::compose(&base, &layer).unwrap().server.address, "1.2.3.4");
		layer.server = Some(ServerSettings {
			address: "ts.exemple.fr".into(),
			password: "panneau".into(),
			nickname: "Barde".into(),
			channel: String::new(),
			channel_password: String::new(),
		});
		layer.bot = Some(BotConfig { public_messages: false, ..Default::default() });
		let cfg = Config::compose(&base, &layer).unwrap();
		assert_eq!(cfg.server.address, "ts.exemple.fr");
		assert_eq!(cfg.server.password, "panneau");
		assert_eq!(cfg.server.nickname, "Barde");
		assert!(!cfg.bot.public_messages);
		// An invalid nickname is rejected.
		layer.server.as_mut().unwrap().nickname = "ab".into();
		assert!(Config::compose(&base, &layer).is_err());
	}

	#[test]
	fn unconfigured_is_allowed() {
		let cfg = Config::compose(&Config::default(), &crate::settings::Settings::default()).unwrap();
		assert!(!cfg.is_configured());
	}

	#[test]
	fn trusted_proxies_checked() {
		let mut cfg: Config = toml::from_str("[dashboard]\ntrusted_proxies = [\" 127.0.0.1/32 \", \"\"]").unwrap();
		cfg.validate().unwrap();
		assert_eq!(cfg.dashboard.trusted_proxies, ["127.0.0.1/32"]);
		assert!(Config::default().dashboard.trusted_proxies.is_empty(), "empty by default");
		let mut cfg: Config = toml::from_str("[dashboard]\ntrusted_proxies = [\"proxy\"]").unwrap();
		assert!(cfg.validate().is_err());
	}

	#[test]
	fn ui_section() {
		assert!(!Config::default().ui.christmas, "disabled by default");
		let cfg: Config = toml::from_str("[ui]\nnoel = true").unwrap();
		assert!(cfg.ui.christmas);
		assert!(toml::from_str::<Config>("[ui]\nneige = true").is_err(), "unknown field rejected");
		// The dashboard setting overrides config.toml.
		let layer = crate::settings::Settings { ui: Some(UiConfig { christmas: false }), ..Default::default() };
		assert!(!Config::compose(&cfg, &layer).unwrap().ui.christmas);
		assert!(Config::compose(&cfg, &crate::settings::Settings::default()).unwrap().ui.christmas);
	}

	#[test]
	fn language_key() {
		assert_eq!(Config::default().bot.language, None, "not set until startup resolves it");
		assert_eq!(Config::default().lang(), Lang::En);
		let cfg: Config = toml::from_str("[bot]\nlanguage = \"fr\"").unwrap();
		assert_eq!(cfg.bot.language, Some(Lang::Fr));
		assert_eq!(cfg.lang(), Lang::Fr);
		assert!(toml::from_str::<Config>("[bot]\nlanguage = \"de\"").is_err(), "unknown language rejected");
		// A `bot` section from the dashboard keeps the language; the language setting overrides it.
		let layer = crate::settings::Settings { bot: Some(BotConfig::default()), ..Default::default() };
		assert_eq!(Config::compose(&cfg, &layer).unwrap().lang(), Lang::Fr);
		let layer = crate::settings::Settings { language: Some(Lang::En), ..layer };
		assert_eq!(Config::compose(&cfg, &layer).unwrap().lang(), Lang::En);
	}

	#[test]
	fn validation_errors() {
		let mut cfg = Config::default();
		cfg.dashboard.allowed_networks = vec!["10.0.0.0/8".into(), "pas-un-reseau".into()];
		let e = cfg.validate().unwrap_err();
		assert_eq!(e.downcast_ref::<ConfigError>(), Some(&ConfigError::Network("pas-un-reseau".into())));
		assert_eq!(error_text(&e, Lang::Fr), "Réseau autorisé invalide : « pas-un-reseau » (exemple : 192.168.1.0/24)");
		assert_eq!(error_text(&e, Lang::En), "Invalid allowed network: \"pas-un-reseau\" (example: 192.168.1.0/24)");
		assert_eq!(e.to_string(), error_text(&e, Lang::En), "English on the startup console");
		let mut cfg = Config::default();
		cfg.server.nickname = "ab".into();
		let e = cfg.validate().unwrap_err();
		assert_eq!(error_text(&e, Lang::Fr), "Le pseudo du bot doit faire entre 3 et 30 caractères (limite TeamSpeak)");
		// Other errors keep their own text.
		assert_eq!(error_text(&anyhow::anyhow!("disk full"), Lang::Fr), "disk full");
		for c in [
			ConfigError::Nickname,
			ConfigError::AddressSpace,
			ConfigError::Prefix,
			ConfigError::NoNetwork,
			ConfigError::Network("x".into()),
			ConfigError::TrustedProxy("x".into()),
		] {
			crate::i18n::tests::assert_english(&c.message(Lang::En));
		}
	}

	#[test]
	fn minimal_config() {
		let mut cfg: Config = toml::from_str("[server]\naddress = \"1.2.3.4\"").unwrap();
		cfg.validate().unwrap();
		assert_eq!(cfg.server.identity_level, 8);
		assert_eq!(cfg.bot.command_prefix, "!");
	}
}
