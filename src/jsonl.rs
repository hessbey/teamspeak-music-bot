//! Append-only JSON Lines files (play history, blind test games).

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

/// Appends one JSON line per entry to `path` (created if missing, readable by its owner only: the
/// lines hold TeamSpeak identities). If a previous write was interrupted, the new lines start on a
/// line of their own. Only the last byte of the file is read back: the file grows without limit and
/// callers include the loop that sends audio.
pub fn append<'a, T: Serialize + 'a>(path: &Path, entries: impl IntoIterator<Item = &'a T>) -> std::io::Result<()> {
	// In append mode, writes always go to the end of the file, whatever the read position.
	let mut open = OpenOptions::new();
	open.create(true).read(true).append(true);
	#[cfg(unix)]
	std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
	let mut f = open.open(path)?;
	let mut buf = Vec::new();
	if f.metadata()?.len() > 0 {
		let mut last = [0u8; 1];
		f.seek(SeekFrom::End(-1))?;
		f.read_exact(&mut last)?;
		if last[0] != b'\n' {
			buf.push(b'\n');
		}
	}
	for e in entries {
		serde_json::to_writer(&mut buf, e)?;
		buf.push(b'\n');
	}
	f.write_all(&buf)
}

/// Makes `path` and its `.bak` copy (left by a reset) readable by their owner only, if they exist.
/// `append` only sets that mode when it creates the file: files written by older versions were
/// created readable by everyone, and now receive TeamSpeak identities.
pub fn make_private(path: &Path) {
	#[cfg(unix)]
	for p in [path.to_path_buf(), path.with_extension("jsonl.bak")] {
		use std::os::unix::fs::PermissionsExt;
		let Ok(meta) = std::fs::metadata(&p) else { continue };
		if meta.is_file() && meta.permissions().mode() & 0o077 != 0 {
			match std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)) {
				Ok(()) => tracing::info!("{} is now readable by its owner only", p.display()),
				Err(e) => tracing::warn!("{} is readable by other users and could not be restricted: {}", p.display(), e),
			}
		}
	}
	#[cfg(not(unix))]
	let _ = path;
}

/// Reads the last `max` nonempty lines in file order. A damaged line still occupies its
/// place in that window but produces no record. Missing files read as empty.
pub fn load_tail<T: DeserializeOwned>(path: &Path, max: usize) -> Vec<T> {
	std::fs::File::open(path).and_then(|mut f| read_tail(&mut f, max)).unwrap_or_default()
}

const BLOCK_SIZE: usize = 64 * 1024;

/// Read backwards so old records need neither I/O nor a line index. Only the current
/// (possibly multi-block) line and one block are buffered in addition to the result.
fn read_tail<T: DeserializeOwned>(f: &mut (impl Read + Seek), mut remaining: usize) -> std::io::Result<Vec<T>> {
	let mut end = f.seek(SeekFrom::End(0))?;
	let mut buf = vec![0; BLOCK_SIZE];
	let mut line = Vec::new();
	let mut records = Vec::new();
	while end > 0 && remaining > 0 {
		let size = end.min(BLOCK_SIZE as u64) as usize;
		end -= size as u64;
		f.seek(SeekFrom::Start(end))?;
		f.read_exact(&mut buf[..size])?;
		for &byte in buf[..size].iter().rev() {
			if byte != b'\n' {
				line.push(byte);
				continue;
			}
			if line.is_empty() {
				continue;
			}
			line.reverse();
			if let Ok(record) = serde_json::from_slice(&line) {
				records.push(record);
			}
			line.clear();
			remaining -= 1;
			if remaining == 0 {
				break;
			}
		}
	}
	if remaining > 0 && !line.is_empty() {
		line.reverse();
		if let Ok(record) = serde_json::from_slice(&line) {
			records.push(record);
		}
	}
	records.reverse();
	Ok(records)
}

#[cfg(test)]
mod tests {
	use super::{read_tail, BLOCK_SIZE};
	use std::io::Cursor;

	#[test]
	fn tail_preserves_the_window_and_skips_damaged_records() {
		let mut f = Cursor::new(b"1\n2\n\n\xff\n3\r\n4");
		assert!(read_tail::<u32>(&mut f, 0).unwrap().is_empty());
		assert_eq!(read_tail::<u32>(&mut f, 3).unwrap(), [3, 4]);
		assert_eq!(read_tail::<u32>(&mut f, 4).unwrap(), [2, 3, 4]);
		assert_eq!(read_tail::<u32>(&mut f, 10).unwrap(), [1, 2, 3, 4]);
	}

	#[test]
	fn tail_handles_a_record_spanning_several_blocks() {
		let long = "é".repeat(BLOCK_SIZE);
		let mut f = Cursor::new(format!("0\n\"{long}\"\n\"last\"\n").into_bytes());
		assert_eq!(read_tail::<String>(&mut f, 2).unwrap(), [long, "last".to_string()]);
	}

	#[cfg(unix)]
	#[test]
	fn older_files_made_private() {
		use std::os::unix::fs::PermissionsExt;
		let d = std::env::temp_dir().join(format!("jsonl-test-{}", crate::auth::random_token()));
		std::fs::create_dir_all(&d).unwrap();
		let (f, bak) = (d.join("history.jsonl"), d.join("history.jsonl.bak"));
		for p in [&f, &bak] {
			std::fs::write(p, "{}\n").unwrap();
			std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o644)).unwrap();
		}
		super::make_private(&f);
		for p in [&f, &bak] {
			assert_eq!(std::fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o600, "{}", p.display());
		}
		// Missing files: nothing to do.
		super::make_private(&d.join("absent.jsonl"));
		let _ = std::fs::remove_dir_all(&d);
	}
}
