//! Music bot for TeamSpeak 3 and TeamSpeak 6.

// First: its `tr!` macro is used by every module below.
#[macro_use]
mod i18n;

mod access;
mod apple;
mod auth;
mod blindtest;
mod bot;
mod config;
mod identity;
mod info_cache;
mod jsonl;
mod library;
mod login;
mod lyrics;
mod panel_config;
mod people;
mod player;
mod reception;
mod resolve;
mod settings;
mod spotify;
mod stats;
mod text;
mod tslog;
mod web;

use std::path::PathBuf;

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;

fn usage() -> ! {
	println!(
		"teamspeak-music-bot {}\n\n\
		 Usage: teamspeak-music-bot [-c|--config <file>]\n\n\
		 By default the configuration file is ./config.toml (or $CONFIG).\n\
		 See config.example.toml.",
		env!("CARGO_PKG_VERSION")
	);
	std::process::exit(0)
}

#[tokio::main]
async fn main() -> Result<()> {
	tracing_subscriber::fmt()
		.with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
		.with_target(false)
		.init();

	let mut config_path = std::env::var("CONFIG").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("config.toml"));
	let mut args = std::env::args().skip(1);
	while let Some(a) = args.next() {
		match a.as_str() {
			"-c" | "--config" => config_path = PathBuf::from(args.next().unwrap_or_else(|| usage())),
			"-V" | "--version" => {
				println!("teamspeak-music-bot {}", env!("CARGO_PKG_VERSION"));
				return Ok(());
			}
			_ => usage(),
		}
	}

	tracing::info!("teamspeak-music-bot version {}", env!("CARGO_PKG_VERSION"));
	let base = config::Config::load_file(&config_path)?;
	let settings_path = settings::path_for(&base.server.identity_file);
	// Before anything is created in the data directory (see `settings::initial_language`).
	let existing_install = settings::is_existing_install(&config_path, &base.server.identity_file);
	let mut layer = settings::load(&settings_path);
	let mut cfg = match config::Config::compose(&base, &layer) {
		Ok(c) => c,
		Err(e) => {
			// Are config.toml (or the environment variables) valid on their own?
			if let Err(e2) = config::Config::compose(&base, &settings::Settings::default()) {
				anyhow::bail!("Invalid configuration (config.toml or environment variables): {:#}", e2);
			}
			let kept = settings::set_aside(&settings_path);
			tracing::error!(
				"Invalid dashboard settings ({:#}): the faulty section(s) are ignored (full copy: {})",
				e,
				kept.map_or_else(|| "none".to_string(), |p| p.display().to_string())
			);
			// Drop one section at a time until the configuration is valid.
			for section in settings::SECTIONS {
				if config::Config::compose(&base, &layer).is_ok() {
					break;
				}
				let candidate = layer.without_section(section);
				if config::Config::compose(&base, &candidate).is_ok() {
					tracing::warn!("Dashboard settings section \"{}\" ignored", section);
					layer = candidate;
				}
			}
			if config::Config::compose(&base, &layer).is_err() {
				layer = settings::Settings {
					dashboard_password_hash: layer.dashboard_password_hash.clone(),
					volume: layer.volume,
					..Default::default()
				};
			}
			config::Config::compose(&base, &layer).context("invalid config.toml")?
		}
	};
	// Only keep in settings.json what differs from config.toml.
	let stored = config::Config::compose_without_env(&base, &layer);
	layer.capture(&stored, &base);
	// No language set anywhere yet: English for a new install, French for an existing one (see
	// `settings::initial_language`). Saved below, once the data directory exists.
	let save_language = layer.resolve_language(&stored, existing_install);
	if save_language {
		cfg.bot.language = layer.language;
	}
	tracing::info!("Bot language: {}", cfg.lang());
	tracing::info!("Configuration: {}", config_path.display());
	if cfg.is_configured() {
		tracing::info!("TeamSpeak server: {}", cfg.server.address);
	}
	describe_secret("Server password", &cfg.server.password);
	if !cfg.server.channel.is_empty() {
		tracing::info!("Requested channel: \"{}\"", cfg.server.channel);
		describe_secret("Channel password", &cfg.server.channel_password);
	}
	check_tool(&cfg.tools.ytdlp, "--version").await;
	check_tool(&cfg.tools.ffmpeg, "-version").await;

	let level = cfg.server.identity_level;
	let id_path = cfg.server.identity_file.clone();
	let identity = tokio::task::spawn_blocking(move || identity::load_or_create(&id_path, level))
		.await
		.context("computing the identity")??;

	if save_language {
		// Saving fails only if the data directory is not writable (already reported): the language
		// is then resolved again on the next start.
		let _ = settings::save(&settings_path, &layer);
	}
	let dashboard_auth = web::prepare_auth(&cfg, &mut layer, &settings_path);
	let dashboard_hash = dashboard_auth.as_ref().map(web::DashboardAuth::hash_handle);
	let bot = bot::Bot::new(base, layer, settings_path, cfg, identity, dashboard_hash)?;
	// Nicknames seen on the server, for the statistics (even without the dashboard).
	let people = bot.people();
	tokio::spawn(people::watch(bot.snapshot_handle(), people.clone()));
	tokio::spawn(web::start(web::WebShared {
		cfg: bot.config_handle(),
		http: bot.http(),
		snapshot: bot.snapshot_handle(),
		bot: bot.shutdown_sender(),
		auth: dashboard_auth,
		library: bot.library(),
		history: bot.history(),
		people: people.clone(),
		login: bot.login_handle(),
		blind: bot.blindtest(),
		blind_store: bot.blind_store(),
	}));
	let shutdown = bot.shutdown_sender();
	tokio::spawn(async move {
		wait_for_signal().await;
		let _ = shutdown.send(bot::Internal::Shutdown);
		// Second signal: exit immediately.
		wait_for_signal().await;
		std::process::exit(1);
	});

	let end = bot.run().await;
	people.save_if_dirty(std::time::Duration::ZERO);
	end
}

/// Logs whether a password is configured, without ever printing it.
fn describe_secret(what: &str, value: &str) {
	if value.is_empty() {
		tracing::info!("{}: none", what);
	} else {
		tracing::info!("{}: set ({} characters)", what, value.chars().count());
		if value.trim() != value {
			tracing::warn!("{}: it starts or ends with a space, is that intended?", what);
		}
	}
}

async fn check_tool(cmd: &str, arg: &str) {
	match tokio::process::Command::new(cmd).arg(arg).output().await {
		Ok(out) if out.status.success() => {
			let v = String::from_utf8_lossy(&out.stdout);
			tracing::info!("{}: {}", cmd, v.lines().next().unwrap_or("").trim());
		}
		Ok(_) | Err(_) => tracing::error!(
			"\"{}\" is missing or not working: playback will be impossible. Install it or fix \
			 [tools] in the configuration.",
			cmd
		),
	}
}

#[cfg(unix)]
async fn wait_for_signal() {
	use tokio::signal::unix::{signal, SignalKind};
	let mut term = signal(SignalKind::terminate()).expect("signal SIGTERM");
	tokio::select! {
		_ = tokio::signal::ctrl_c() => {}
		_ = term.recv() => {}
	}
}

#[cfg(not(unix))]
async fn wait_for_signal() {
	let _ = tokio::signal::ctrl_c().await;
}
