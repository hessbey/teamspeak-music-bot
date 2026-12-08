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

/// The last `max` lines of `path` that parse. Read as bytes: a damaged line (invalid UTF-8,
/// cut-off write) is skipped without losing the rest of the file. A missing file reads as empty.
pub fn load_tail<T: DeserializeOwned>(path: &Path, max: usize) -> Vec<T> {
	let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
	let lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()).collect();
	let start = lines.len().saturating_sub(max);
	lines[start..].iter().filter_map(|l| serde_json::from_slice(l).ok()).collect()
}
