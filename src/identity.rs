//! The bot's TeamSpeak identity, persisted so the bot keeps the same UID (and therefore its permissions).

use std::path::Path;

use anyhow::{Context, Result};
use tsclientlib::Identity;

pub fn load_or_create(path: &Path, min_level: u8) -> Result<Identity> {
	if path.exists() {
		let text = std::fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?;
		let mut id: Identity = serde_json::from_str(&text)
			.with_context(|| format!("Invalid identity in {} (delete the file to create a new one)", path.display()))?;
		if id.level() < min_level {
			tracing::info!("Upgrading the identity to security level {} (one-time, may take a while)...", min_level);
			id.upgrade_level(min_level);
			save(path, &id)?;
		}
		tracing::info!("Identity loaded from {} (security level {})", path.display(), id.level());
		return Ok(id);
	}
	tracing::info!("Creating a new identity at security level {} (one-time, may take a while)...", min_level);
	let mut id = Identity::create();
	id.upgrade_level(min_level);
	save(path, &id)?;
	tracing::info!("New identity saved to {}", path.display());
	Ok(id)
}

pub fn save(path: &Path, id: &Identity) -> Result<()> {
	if let Some(dir) = path.parent() {
		if !dir.as_os_str().is_empty() {
			std::fs::create_dir_all(dir).with_context(|| format!("Creating the folder {}", dir.display()))?;
		}
	}
	let text = serde_json::to_string_pretty(id)?;
	let tmp = path.with_extension("tmp");
	// Holds the bot's private key: readable by its owner only.
	crate::settings::write_private(&tmp, text.as_bytes()).with_context(|| {
		format!(
			"Could not write {}: the folder must be writable by the bot \
			 (with Docker, on the host: sudo chown -R 1000:1000 data)",
			tmp.display()
		)
	})?;
	std::fs::rename(&tmp, path).with_context(|| format!("Writing {}", path.display()))?;
	Ok(())
}
