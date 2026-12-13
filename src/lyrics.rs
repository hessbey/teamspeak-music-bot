//! Lyrics from LRCLIB (<https://lrclib.net>): a free service that needs no key or account.

use serde_json::Value;

use crate::i18n::Lang;

const API: &str = "https://lrclib.net/api/search";
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"), " (", env!("CARGO_PKG_REPOSITORY"), ")");

pub struct Lyrics {
	pub artist: String,
	pub title: String,
	/// `None` = instrumental track.
	pub text: Option<String>,
	/// Synced lyrics (start of each line in seconds, text), for the karaoke display.
	/// `None` when LRCLIB does not have them for this track.
	pub synced: Option<Vec<(f64, String)>>,
}

/// Maximum number of synced lines kept (a song rarely has more than 150).
const MAX_SYNCED_LINES: usize = 2000;

/// Parses LRC lyrics: "[mm:ss.xx] text", possibly with several timestamps per line. Header tags
/// ([ar:…], [ti:…]) and lines without a timestamp are skipped.
pub fn parse_lrc(lrc: &str) -> Vec<(f64, String)> {
	let mut lines = Vec::new();
	for raw in lrc.lines() {
		let mut rest = raw.trim();
		let mut times = Vec::new();
		while let Some(after) = rest.strip_prefix('[') {
			let Some(end) = after.find(']') else { break };
			let tag = &after[..end];
			let Some(t) = lrc_time(tag) else { break };
			times.push(t);
			rest = after[end + 1..].trim_start();
		}
		if times.is_empty() {
			continue;
		}
		let text = rest.trim().to_string();
		for t in times.into_iter().take(MAX_SYNCED_LINES - lines.len()) {
			lines.push((t, text.clone()));
		}
		if lines.len() >= MAX_SYNCED_LINES {
			break;
		}
	}
	lines.sort_by(|a, b| a.0.total_cmp(&b.0));
	lines
}

/// "mm:ss", "mm:ss.xx" or "mm:ss:xx" as seconds.
fn lrc_time(tag: &str) -> Option<f64> {
	let (m, s) = tag.split_once(':')?;
	let m: u32 = m.trim().parse().ok()?;
	let s = s.trim().replacen(':', ".", 1);
	let s: f64 = s.parse().ok()?;
	if !(0.0..60.0).contains(&s) {
		return None;
	}
	Some(f64::from(m) * 60.0 + s)
}

/// Splits "Artist(s) - Title (Clip officiel) feat. X" into (first artist, cleaned title).
pub fn split_title(display: &str) -> (Option<String>, String) {
	let (artist, title) = match display.split_once(" - ") {
		Some((a, t)) => (Some(a.split(',').next().unwrap_or(a).trim().to_string()), t),
		None => (None, display),
	};
	// Drop whatever is in parentheses or brackets: "(Clip officiel)", "[Lyrics]"…
	let mut clean = String::new();
	let mut depth = 0i32;
	for c in title.chars() {
		match c {
			'(' | '[' => depth += 1,
			')' | ']' => depth = (depth - 1).max(0),
			_ if depth == 0 => clean.push(c),
			_ => {}
		}
	}
	let lower = clean.to_lowercase();
	for cut in [" feat.", " ft.", " feat ", " ft ", " | ", " // "] {
		if let Some(pos) = lower.find(cut) {
			clean.truncate(pos);
			break;
		}
	}
	let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
	let artist = artist.filter(|a| !a.is_empty());
	(artist, if clean.is_empty() { display.trim().to_string() } else { clean })
}

/// Looks up the lyrics of a track (displayed as "Artist - Title", or a free-text query).
/// `duration` (seconds) helps pick the right version.
pub async fn find(display: &str, duration: Option<u64>, http: &reqwest::Client, l: Lang) -> Result<Lyrics, String> {
	let (artist, title) = split_title(display);

	let mut results = Vec::new();
	if let Some(artist) = &artist {
		results = search(http, &[("track_name", title.as_str()), ("artist_name", artist.as_str())], l).await?;
	}
	if results.is_empty() {
		let q = match &artist {
			Some(a) => format!("{} {}", a, title),
			None => title.clone(),
		};
		results = search(http, &[("q", q.as_str())], l).await?;
	}
	pick(&results, duration).ok_or_else(|| not_found(display, l))
}

fn not_found(display: &str, l: Lang) -> String {
	tr!(l,
		en: format!("no lyrics found for \"{}\".", display),
		fr: format!("aucunes paroles trouvées pour « {} ».", display),
	)
}

async fn search(http: &reqwest::Client, params: &[(&str, &str)], l: Lang) -> Result<Vec<Value>, String> {
	let v: Value = http
		.get(API)
		.query(params)
		.header("User-Agent", USER_AGENT)
		.send()
		.await
		.and_then(|r| r.error_for_status())
		.map_err(|e| {
			let e = crate::text::error_chain(&e);
			tr!(l,
				en: format!("lyrics service unreachable: {}", e),
				fr: format!("service de paroles injoignable : {}", e),
			)
		})?
		.json()
		.await
		.map_err(|e| {
			let e = crate::text::error_chain(&e.without_url());
			tr!(l,
				en: format!("unreadable answer from the lyrics service: {}", e),
				fr: format!("réponse du service de paroles illisible : {}", e),
			)
		})?;
	Ok(v.as_array().cloned().unwrap_or_default())
}

fn pick(results: &[Value], duration: Option<u64>) -> Option<Lyrics> {
	let usable: Vec<&Value> = results
		.iter()
		.filter(|r| {
			r.get("instrumental").and_then(Value::as_bool) == Some(true)
				|| r.get("plainLyrics").and_then(Value::as_str).is_some_and(|l| !l.trim().is_empty())
		})
		.collect();
	let dur = |r: &Value| r.get("duration").and_then(Value::as_f64).map(|d| d.round() as u64);
	let has_synced = |r: &Value| r.get("syncedLyrics").and_then(Value::as_str).is_some_and(|l| !l.trim().is_empty());
	// Among the versions with the right duration (or all of them when the duration is unknown),
	// the one with synced lyrics is preferred: it enables the karaoke display.
	let matching: Vec<&Value> = match duration {
		Some(d) => usable.iter().copied().filter(|r| dur(r).is_some_and(|x| x.abs_diff(d) <= 5)).collect(),
		None => Vec::new(),
	};
	let best = matching
		.iter()
		.find(|r| has_synced(r))
		.or_else(|| matching.first())
		.copied()
		.or_else(|| if duration.is_none() { usable.iter().find(|r| has_synced(r)).copied() } else { None })
		.or_else(|| usable.first().copied())?;
	let s = |k: &str| best.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
	let instrumental = best.get("instrumental").and_then(Value::as_bool) == Some(true);
	Some(Lyrics {
		artist: s("artistName"),
		title: s("trackName"),
		text: if instrumental { None } else { Some(s("plainLyrics")) },
		synced: if instrumental {
			None
		} else {
			best.get("syncedLyrics").and_then(Value::as_str).map(parse_lrc).filter(|l| !l.is_empty())
		},
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn titles() {
		assert_eq!(
			split_title("Niska, litleboy lsbeats767, Miimii KDS - Allo Doudou"),
			(Some("Niska".into()), "Allo Doudou".into())
		);
		assert_eq!(split_title("Niska - Allo Doudou (Clip officiel)"), (Some("Niska".into()), "Allo Doudou".into()));
		assert_eq!(
			split_title("Daft Punk - Get Lucky (Official Video) feat. Pharrell Williams"),
			(Some("Daft Punk".into()), "Get Lucky".into())
		);
		assert_eq!(split_title("stromae alors on danse"), (None, "stromae alors on danse".into()));
	}

	#[test]
	fn picking() {
		let r = vec![
			json!({"trackName": "A", "artistName": "X", "duration": 219.0, "instrumental": false, "plainLyrics": "longue"}),
			json!({"trackName": "A", "artistName": "X", "duration": 171.0, "instrumental": false, "plainLyrics": "bonne"}),
			json!({"trackName": "A", "artistName": "X", "duration": 171.0, "instrumental": false, "plainLyrics": null}),
		];
		assert_eq!(pick(&r, Some(172)).unwrap().text.as_deref(), Some("bonne"));
		assert_eq!(pick(&r, None).unwrap().text.as_deref(), Some("longue"));
		let inst = vec![json!({"trackName": "B", "artistName": "Y", "instrumental": true, "plainLyrics": null})];
		assert!(pick(&inst, None).unwrap().text.is_none());
		assert!(pick(&[], None).is_none());
	}

	#[test]
	fn repeated_timestamps_respect_the_line_limit() {
		let mut lrc = "[00:01] Verse\n".repeat(MAX_SYNCED_LINES - 1);
		lrc.push_str("[00:02][00:03] Chorus\n[00:04] End");
		let lines = parse_lrc(&lrc);
		assert_eq!(lines.len(), MAX_SYNCED_LINES);
		assert_eq!(lines.last().unwrap(), &(2.0, "Chorus".to_string()));
	}

	#[test]
	fn synced_preferred_and_parsed() {
		let r = vec![
			json!({"trackName": "A", "artistName": "X", "duration": 171.0, "instrumental": false, "plainLyrics": "sans"}),
			json!({"trackName": "A", "artistName": "X", "duration": 172.0, "instrumental": false, "plainLyrics": "avec",
				"syncedLyrics": "[ar:X]\n[00:12.50] Première ligne\n[00:15.00][01:02.25] Refrain\n[00:20.00]\nsans horodatage"}),
		];
		let l = pick(&r, Some(171)).unwrap();
		assert_eq!(l.text.as_deref(), Some("avec"));
		let s = l.synced.unwrap();
		assert_eq!(s.len(), 4);
		assert_eq!(s[0], (12.5, "Première ligne".to_string()));
		assert_eq!(s[1], (15.0, "Refrain".to_string()));
		assert_eq!(s[2], (20.0, String::new()), "empty line kept: instrumental break");
		assert_eq!(s[3], (62.25, "Refrain".to_string()));
		assert!(parse_lrc("pas de LRC ici").is_empty());
		assert_eq!(not_found("A - B", Lang::Fr), "aucunes paroles trouvées pour « A - B ».");
		assert_eq!(not_found("A - B", Lang::En), "no lyrics found for \"A - B\".");
		crate::i18n::tests::assert_english(&not_found("A - B", Lang::En));
		assert_eq!(lrc_time("01:02:50"), Some(62.5));
		assert_eq!(lrc_time("ti:Titre"), None);
	}
}
