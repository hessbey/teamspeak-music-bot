//! Expected answers for a round: track name, main artist and featured artists, recovered from
//! the import metadata, the YouTube info or the displayed title.

use crate::resolve::{TrackInfo, YtDetails};
use crate::text::{fold, words};

/// Maximum number of featured artists kept per round.
pub const MAX_FEATS: usize = 3;

/// What must be found during a round (cleaned display texts).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Answer {
	pub title: String,
	pub artist: Option<String>,
	/// Extra forms accepted for the artist ("Simon" for "Simon & Garfunkel").
	pub artist_alt: Vec<String>,
	pub feats: Vec<String>,
}

/// Separators between artists and title (spaces required: "Jay-Z" is not split).
const TITLE_SEPARATORS: &[&str] = &[" - ", " – ", " — "];
/// Markers announcing featured artists in an artist list or at the end of a title.
const FEAT_MARKERS: &[&str] = &[" feat. ", " ft. ", " featuring "];
/// Start of a bracket that announces featured artists.
const BRACKET_FEATS: &[&str] = &["feat. ", "feat ", "ft. ", "ft ", "featuring ", "with ", "avec "];
/// Separators between the names of several featured artists.
const NAME_SEPARATORS: &[&str] = &[", ", " & ", " and ", " et ", " x "];
/// Conjunctions that end an ambiguous list ("Earth, Wind & Fire").
const FINAL_CONJUNCTIONS: &[&str] = &[" & ", " and ", " et "];
/// Words denoting a particular version of a track ("- Radio Edit", "- Live"…).
const VERSION_WORDS: &[&str] = &[
	"remaster",
	"remastered",
	"remasterise",
	"version",
	"edit",
	"live",
	"mix",
	"remix",
	"mono",
	"stereo",
	"bonus",
	"demo",
	"acoustic",
	"acoustique",
	"from",
	"original",
	"extended",
	"instrumental",
	"deluxe",
	"single",
	"radio",
	"bof",
	"soundtrack",
	"inedit",
];
const VERSION_PHRASES: &[&[&str]] = &[&["bande", "originale"], &["b", "o"], &["en", "direct"]];
/// Words of video mentions ("- Official Music Video", "- Lyrics", "- Audio HD"…). A "- …"
/// suffix is dropped for them only when it is made solely of these words, version words and
/// years: "Title - Video Games" stays whole.
const CLIP_WORDS: &[&str] = &[
	"official",
	"officiel",
	"officielle",
	"video",
	"videoclip",
	"clip",
	"music",
	"musique",
	"musical",
	"lyrics",
	"lyric",
	"paroles",
	"audio",
	"visualizer",
	"visualiser",
	"hd",
	"hq",
	"4k",
	"mv",
];
/// "M/V", "M.V.".
const CLIP_PHRASES: &[&[&str]] = &[&["m", "v"]];
/// Quality marks left over after a removed bracket ("(Official Video) HD").
const QUALITY_WORDS: &[&str] = &["hd", "hq", "4k"];
/// Channels that never denote an artist.
const GENERIC_CHANNELS: &[&str] = &["various artists", "artistes divers", "release"];

/// Answer for a round, by priority: metadata saved at import, then YouTube info read during
/// preparation, then an "Artists - Title" split of the displayed title, and finally the
/// YouTube channel if it carries an official artist mark.
/// `None`: no usable title.
pub fn answer_for(info: &TrackInfo, yt: Option<&YtDetails>) -> Option<Answer> {
	let meta = info.meta.as_ref();
	let mut title_raw = meta.and_then(|m| m.track.clone()).filter(|t| !t.trim().is_empty());
	let mut artists: Vec<String> = meta.map(|m| non_empty(&m.artists)).unwrap_or_default();

	if let Some(y) = yt {
		if title_raw.is_none() {
			title_raw = y.track.clone().filter(|t| !t.trim().is_empty());
		}
		if artists.is_empty() {
			artists = if !y.artists.is_empty() {
				non_empty(&y.artists)
			} else {
				y.artist.as_deref().map(|a| split_ci(a, &[" · ", " feat. ", " ft. ", " featuring "])).unwrap_or_default()
			};
		}
	}

	if title_raw.is_none() || artists.is_empty() {
		if let Some((left, right)) = split_artist_title(&info.title) {
			match &title_raw {
				None => {
					if artists.is_empty() {
						artists = split_left(&left);
					}
					title_raw = Some(right);
				}
				// Title already known: the left part is only used if the right part is that very
				// title.
				Some(t) => {
					if artists.is_empty() && fold(&clean_title(&right).0) == fold(&clean_title(t).0) {
						artists = split_left(&left);
					}
				}
			}
		}
	}
	let title_raw = title_raw.unwrap_or_else(|| info.title.clone());

	if artists.is_empty() {
		let channel =
			yt.and_then(|y| y.channel.clone().or_else(|| y.uploader.clone())).or_else(|| meta.and_then(|m| m.channel.clone()));
		let verified = yt.is_some_and(|y| y.channel_is_verified);
		let video_title = yt.and_then(|y| y.title.as_deref()).unwrap_or(&info.title);
		if let Some(a) = channel.as_deref().and_then(|c| channel_artist(c, verified, video_title)) {
			artists.push(a);
		}
	}

	let (title, title_feats) = clean_title(&title_raw);
	if fold(&title).is_empty() {
		return None;
	}
	let artist = artists.first().cloned();
	let main_key = artist.as_deref().map(fold).unwrap_or_default();
	let mut seen = vec![main_key];
	let mut feats = Vec::new();
	for f in artists.iter().skip(1).chain(title_feats.iter()) {
		let key = fold(f);
		if key.is_empty() || seen.contains(&key) {
			continue;
		}
		seen.push(key);
		feats.push(f.clone());
		if feats.len() == MAX_FEATS {
			break;
		}
	}
	let artist_alt = artist.as_deref().map(artist_alt_forms).unwrap_or_default();
	Some(Answer { title, artist, artist_alt, feats })
}

/// Key that recognises the same track across several playlists: "folded cleaned title|folded
/// main artist".
pub fn dedupe_key(info: &TrackInfo) -> String {
	match answer_for(info, None) {
		Some(a) => format!("{}|{}", fold(&a.title), a.artist.as_deref().map(fold).unwrap_or_default()),
		None => format!("{}|", fold(&info.title)),
	}
}

/// Artist list given as a single string (public Spotify and Apple Music pages):
/// "A, B" → [A, B], "Tyler, The Creator" stays a single name, and a list ending with a
/// conjunction ("Earth, Wind & Fire", "Niska, Booba & Ninho") stays whole, since a band cannot
/// be told apart from a list of people. "A & B" without a comma stays a single artist.
pub fn artist_list(s: &str) -> Vec<String> {
	let s = s.trim();
	if s.is_empty() {
		return Vec::new();
	}
	if is_ambiguous_list(s) {
		return vec![s.to_string()];
	}
	split_commas(s)
}

/// Cleans a title: drops version mentions ("(Remastered 2011)", "- Radio Edit",
/// "[Official Video]", "| Clip officiel"…) and extracts the featured artists it announces
/// ("(feat. X)", "ft. X" at the end of the title…).
pub fn clean_title(raw: &str) -> (String, Vec<String>) {
	let mut feats = Vec::new();

	// 1 and 2. Parentheses and brackets: featured artists extracted, the rest dropped.
	// Whatever follows a dropped bracket and is only a quality mark or a year goes with it;
	// before any bracket, nothing is dropped ("1999" stays a title).
	let mut text = String::new();
	let mut dropped = Vec::new();
	let mut after_group = false;
	for seg in segments(raw) {
		match seg {
			Segment::Text(t) if after_group && only_quality_marks(&t) => text.push(' '),
			Segment::Text(t) => text.push_str(&t),
			Segment::Group(inner) => {
				after_group = true;
				let inner = inner.trim();
				match strip_prefix_ci(inner, BRACKET_FEATS) {
					Some(names) => feats.extend(split_names(names)),
					None => dropped.push(inner.to_string()),
				}
				text.push(' ');
			}
		}
	}
	// A bracketed segment that makes up the whole title is kept.
	if text.trim().is_empty() && !dropped.is_empty() {
		text = dropped.join(" ");
	}

	// 3. Everything after "|" or "//".
	for cut in [" | ", " // "] {
		if let Some(pos) = text.find(cut) {
			text.truncate(pos);
		}
	}

	// 4. "- …" suffix denoting a version or a video mention.
	if let Some(pos) = version_suffix(&text) {
		text.truncate(pos);
	}

	// 5. "feat. X" at the end of the title.
	if let Some((pos, len)) = find_any_ci(&text, FEAT_MARKERS) {
		feats.extend(split_names(&text[pos + len..]));
		text.truncate(pos);
	}

	// 6. Enclosing quotes, spaces, isolated trailing punctuation.
	let mut title = compact(&text);
	loop {
		let before = title.clone();
		for (open, close) in [('"', '"'), ('«', '»'), ('\'', '\''), ('“', '”'), ('‘', '’')] {
			if title.chars().count() >= 2 && title.starts_with(open) && title.ends_with(close) {
				title = title[open.len_utf8()..title.len() - close.len_utf8()].trim().to_string();
			}
		}
		for p in ["-", ":", "|", "–", "—"] {
			if title == p {
				title.clear();
			} else if let Some(t) = title.strip_suffix(&format!(" {}", p)) {
				title = t.trim_end().to_string();
			}
		}
		if title == before {
			break;
		}
	}

	// 7. Nothing readable: raw title, without the brackets.
	if title.is_empty() {
		title = compact(&raw.replace(['(', ')', '[', ']'], " "));
	}
	(title, feats)
}

fn non_empty(list: &[String]) -> Vec<String> {
	list.iter().map(|s| compact(s)).filter(|s| !s.is_empty()).collect()
}

fn compact(s: &str) -> String {
	s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Artists - Title": splits on the first space-surrounded separator, if both sides are
/// non-empty and the right side is not just a version mention ("Title - Live",
/// "Title - Remastered 2019").
fn split_artist_title(s: &str) -> Option<(String, String)> {
	let (pos, len) = find_any(s, TITLE_SEPARATORS)?;
	let (left, right) = (s[..pos].trim(), s[pos + len..].trim());
	if left.is_empty() || right.is_empty() {
		return None;
	}
	// Part right after the separator, without brackets.
	let next = find_any(right, TITLE_SEPARATORS).map_or(right, |(p, _)| &right[..p]);
	let bare: String = segments(next)
		.into_iter()
		.filter_map(|seg| match seg {
			Segment::Text(t) => Some(t),
			Segment::Group(_) => None,
		})
		.collect();
	if only_version_words(&bare) {
		return None;
	}
	Some((left.to_string(), right.to_string()))
}

/// "Artists" part of a title: [main, featured…].
fn split_left(left: &str) -> Vec<String> {
	let mut feats = Vec::new();
	let mut main = String::new();
	for seg in segments(left) {
		match seg {
			Segment::Text(t) => main.push_str(&t),
			Segment::Group(inner) => {
				if let Some(names) = strip_prefix_ci(inner.trim(), BRACKET_FEATS) {
					feats.extend(split_names(names));
				}
				main.push(' ');
			}
		}
	}
	let mut main = compact(&main);
	if let Some((pos, len)) = find_any_ci(&main, FEAT_MARKERS) {
		feats.splice(0..0, split_names(&main[pos + len..]));
		main.truncate(pos);
		main = main.trim().to_string();
	}
	let mut out: Vec<String> = if main.is_empty() {
		Vec::new()
	} else if is_ambiguous_list(&main) {
		vec![main]
	} else {
		split_commas(&main).iter().flat_map(|a| split_ci(a, &[" x "])).collect()
	};
	out.extend(feats);
	out
}

/// Comma and final conjunction: "Earth, Wind & Fire", "Crosby, Stills, Nash & Young".
fn is_ambiguous_list(s: &str) -> bool {
	match s.rfind(", ") {
		Some(pos) => find_any_ci(&format!(" {} ", &s[pos + 2..]), FINAL_CONJUNCTIONS).is_some(),
		None => false,
	}
}

/// Splits on ", ", gluing back a part that starts with "The" ("Tyler, The Creator").
fn split_commas(s: &str) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	for part in s.split(", ").map(str::trim).filter(|p| !p.is_empty()) {
		let b = part.as_bytes();
		let starts_with_the = (b.len() > 4 && b[..4].eq_ignore_ascii_case(b"the ")) || part.eq_ignore_ascii_case("the");
		match out.last_mut() {
			Some(prev) if starts_with_the => {
				prev.push_str(", ");
				prev.push_str(part);
			}
			_ => out.push(part.to_string()),
		}
	}
	out
}

/// Names of several featured artists ("A, B & C", "A x B").
fn split_names(s: &str) -> Vec<String> {
	split_ci(s, NAME_SEPARATORS)
}

/// Other forms accepted for the main artist: the first name of an ambiguous list, or the part
/// before "&" ("Simon" for "Simon & Garfunkel").
fn artist_alt_forms(artist: &str) -> Vec<String> {
	let first = if is_ambiguous_list(artist) { artist.split(", ").next() } else { artist.find(" & ").map(|pos| &artist[..pos]) };
	first.map(str::trim).filter(|f| !f.is_empty() && fold(f) != fold(artist)).map(|f| vec![f.to_string()]).unwrap_or_default()
}

/// Artist guessed from the YouTube channel, only if it carries an official artist mark:
/// "- Topic", "VEVO", or a verified channel whose name appears in the title.
fn channel_artist(channel: &str, verified: bool, video_title: &str) -> Option<String> {
	let c = channel.trim();
	let name = if let Some(n) = strip_suffix_ci(c, " - Topic") {
		n.trim()
	} else if let Some(n) = strip_suffix_ci(c, "VEVO") {
		n.trim()
	} else if verified && contains_words(&fold(video_title), &fold(c)) {
		c
	} else {
		return None;
	};
	let key = fold(name);
	if key.is_empty() || GENERIC_CHANNELS.contains(&key.as_str()) {
		return None;
	}
	Some(name.to_string())
}

/// `needle` appears in `hay` as whole words (texts already folded).
fn contains_words(hay: &str, needle: &str) -> bool {
	!needle.is_empty() && format!(" {} ", hay).contains(&format!(" {} ", needle))
}

/// Position of the first "- …" whose right part denotes a version or a video mention.
fn version_suffix(s: &str) -> Option<usize> {
	let mut from = 0;
	while let Some((pos, len)) = find_any(&s[from..], TITLE_SEPARATORS) {
		let at = from + pos;
		let right = &s[at + len..];
		if at > 0 && (is_version_words(right) || only_clip_words(right)) {
			return Some(at);
		}
		from = at + len;
	}
	None
}

/// The text is made only of version words or phrases and years ("Radio Edit", "Remastered 2019").
fn only_version_words(s: &str) -> bool {
	let w = words(s);
	let used = phrase_words(&w, VERSION_PHRASES);
	!w.is_empty() && w.iter().zip(&used).all(|(t, u)| *u || VERSION_WORDS.contains(&t.as_str()) || is_year(t))
}

/// Flags the words that belong to one of the given phrases.
fn phrase_words(w: &[String], phrases: &[&[&str]]) -> Vec<bool> {
	let mut used = vec![false; w.len()];
	for p in phrases {
		for start in 0..w.len().saturating_sub(p.len() - 1) {
			if w[start..start + p.len()].iter().zip(p.iter()).all(|(a, b)| a == b) {
				used[start..start + p.len()].iter_mut().for_each(|u| *u = true);
			}
		}
	}
	used
}

/// The text is made only of video words, version words and years ("Official Music Video",
/// "Lyrics", "Audio 2015").
fn only_clip_words(s: &str) -> bool {
	let w = words(s);
	let used = phrase_words(&w, CLIP_PHRASES);
	let clip = |t: &String| CLIP_WORDS.contains(&t.as_str()) || VERSION_WORDS.contains(&t.as_str()) || is_year(t);
	!w.is_empty() && w.iter().zip(&used).all(|(t, u)| *u || clip(t))
}

/// The text is made only of quality marks and years ("HD", "4K 2015").
fn only_quality_marks(s: &str) -> bool {
	let w = words(s);
	!w.is_empty() && w.iter().all(|t| QUALITY_WORDS.contains(&t.as_str()) || is_year(t))
}

fn is_year(t: &str) -> bool {
	t.len() == 4 && (t.starts_with("19") || t.starts_with("20")) && t.bytes().all(|b| b.is_ascii_digit())
}

/// The text contains a version word (as a whole word), one of the phrases "bande originale",
/// "b o", "en direct", or a year.
fn is_version_words(s: &str) -> bool {
	let w = words(s);
	w.iter().any(|t| VERSION_WORDS.contains(&t.as_str()) || is_year(t))
		|| VERSION_PHRASES.iter().any(|p| w.windows(p.len()).any(|win| win.iter().zip(p.iter()).all(|(a, b)| a == b)))
}

enum Segment {
	Text(String),
	/// Content of a top-level parenthesis or bracket.
	Group(String),
}

/// Splits a text into parts outside and inside parentheses / brackets (an unclosed parenthesis
/// stays text).
fn segments(s: &str) -> Vec<Segment> {
	let mut out = Vec::new();
	let mut text = String::new();
	let mut rest = s;
	while let Some(open) = rest.find(['(', '[']) {
		text.push_str(&rest[..open]);
		let after = &rest[open + 1..];
		let mut depth = 1;
		let mut close = None;
		for (i, c) in after.char_indices() {
			match c {
				'(' | '[' => depth += 1,
				')' | ']' => {
					depth -= 1;
					if depth == 0 {
						close = Some(i);
						break;
					}
				}
				_ => {}
			}
		}
		match close {
			Some(i) => {
				if !text.is_empty() {
					out.push(Segment::Text(std::mem::take(&mut text)));
				}
				out.push(Segment::Group(after[..i].to_string()));
				rest = &after[i + 1..];
			}
			None => {
				text.push_str(&rest[open..open + 1]);
				rest = after;
			}
		}
	}
	text.push_str(rest);
	if !text.is_empty() {
		out.push(Segment::Text(text));
	}
	out
}

/// First occurrence (position, length) of any of the separators.
fn find_any(s: &str, seps: &[&str]) -> Option<(usize, usize)> {
	seps.iter().filter_map(|sep| s.find(sep).map(|p| (p, sep.len()))).min_by_key(|(p, _)| *p)
}

/// Like `find_any`, but case-insensitive (ASCII separators surrounded by spaces or ASCII
/// letters: the positions found always fall between two characters).
fn find_any_ci(s: &str, seps: &[&str]) -> Option<(usize, usize)> {
	let b = s.as_bytes();
	(0..b.len()).find_map(|i| {
		seps.iter()
			.find(|sep| b.len() - i >= sep.len() && b[i..i + sep.len()].eq_ignore_ascii_case(sep.as_bytes()))
			.map(|sep| (i, sep.len()))
	})
}

/// Splits on the separators (case-insensitive); parts are trimmed and empty ones dropped.
fn split_ci(s: &str, seps: &[&str]) -> Vec<String> {
	let mut out = Vec::new();
	let mut rest = s;
	while let Some((pos, len)) = find_any_ci(rest, seps) {
		out.push(compact(&rest[..pos]));
		rest = &rest[pos + len..];
	}
	out.push(compact(rest));
	out.retain(|p| !p.is_empty());
	out
}

fn strip_prefix_ci<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
	prefixes.iter().find_map(|p| {
		(s.len() >= p.len() && s.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes())).then(|| s[p.len()..].trim())
	})
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
	let cut = s.len().checked_sub(suffix.len())?;
	(s.is_char_boundary(cut) && s[cut..].eq_ignore_ascii_case(suffix)).then(|| &s[..cut])
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::resolve::{Source, TrackMeta};

	fn yt_track(title: &str) -> TrackInfo {
		TrackInfo {
			title: title.into(),
			source: Source::Url("https://youtu.be/x".into()),
			duration: Some(200),
			link: None,
			meta: None,
		}
	}

	fn search_track(title: &str) -> TrackInfo {
		TrackInfo {
			title: title.into(),
			source: Source::Search { query: title.into(), duration: Some(200), isrc: None },
			duration: Some(200),
			link: None,
			meta: None,
		}
	}

	fn with_meta(title: &str, track: &str, artists: &[&str]) -> TrackInfo {
		let mut t = search_track(title);
		t.meta = Some(TrackMeta {
			track: Some(track.into()),
			artists: artists.iter().map(|a| a.to_string()).collect(),
			channel: None,
		});
		t
	}

	fn channel(title: &str, channel: &str) -> TrackInfo {
		let mut t = yt_track(title);
		t.meta = Some(TrackMeta { channel: Some(channel.into()), ..Default::default() });
		t
	}

	fn check(a: Option<Answer>, title: &str, artist: Option<&str>, feats: &[&str]) -> Answer {
		let a = a.expect("answer expected");
		assert_eq!(a.title, title);
		assert_eq!(a.artist.as_deref(), artist);
		assert_eq!(a.feats, feats);
		a
	}

	#[test]
	fn title_cleaning() {
		let cases: &[(&str, &str, &[&str])] = &[
			("Get Lucky (feat. Pharrell Williams) [Radio Edit]", "Get Lucky", &["Pharrell Williams"]),
			("Here Comes the Sun - Remastered 2019", "Here Comes the Sun", &[]),
			("Bohemian Rhapsody (Remastered 2011)", "Bohemian Rhapsody", &[]),
			("Alors on danse - Radio Edit", "Alors on danse", &[]),
			("Djadja [Official Video]", "Djadja", &[]),
			("Tout va bien | Clip officiel", "Tout va bien", &[]),
			("Señorita (with Camila Cabello)", "Señorita", &["Camila Cabello"]),
			("Thriller - 2003 Edit", "Thriller", &[]),
			("Stay ft. Justin Bieber", "Stay", &["Justin Bieber"]),
			("\"Papaoutai\"", "Papaoutai", &[]),
			("Staying - Alive", "Staying - Alive", &[]),
			("Hello - Official Video", "Hello", &[]),
			("Hello - Official Music Video (HD)", "Hello", &[]),
			("Hello - Lyrics", "Hello", &[]),
			("Hello - Official Audio", "Hello", &[]),
			("Hello - M/V", "Hello", &[]),
			("Hello (Official Video) HD", "Hello", &[]),
			("Hello (Clip Officiel) 4K", "Hello", &[]),
			("HELLO (OFFICIAL VIDEO) 2015", "HELLO", &[]),
			("Somebody That I Used To Know (feat. Kimbra) - official music video", "Somebody That I Used To Know", &["Kimbra"]),
		];
		for (raw, title, feats) in cases {
			let (t, f) = clean_title(raw);
			assert_eq!(&t, title, "{}", raw);
			assert_eq!(&f, feats, "{}", raw);
		}
	}

	#[test]
	fn title_cleaning_details() {
		// Version words are matched as whole words.
		assert_eq!(clean_title("Titre - Live").0, "Titre");
		assert_eq!(clean_title("Titre - Alive").0, "Titre - Alive");
		assert_eq!(clean_title("Titre - Bande originale du film").0, "Titre");
		assert_eq!(clean_title("Titre - En direct de Bercy").0, "Titre");
		assert_eq!(clean_title("Titre - 1998").0, "Titre");
		assert_eq!(clean_title("Titre - Remasterisé").0, "Titre");
		assert_eq!(clean_title("Titre - Mixed Feelings").0, "Titre - Mixed Feelings");
		// Video mentions: dropped only when the suffix is made solely of them.
		assert_eq!(clean_title("Titre - Video Games").0, "Titre - Video Games");
		assert_eq!(clean_title("Titre - M").0, "Titre - M");
		assert_eq!(clean_title("Titre - M.V.").0, "Titre");
		assert_eq!(clean_title("Video").0, "Video");
		// Quality marks and years are dropped only after a bracket.
		assert_eq!(clean_title("1999").0, "1999");
		assert_eq!(clean_title("Titre HD").0, "Titre HD");
		assert_eq!(clean_title("Titre (Live) 2015 HD").0, "Titre");
		// All brackets go, unless they make up the whole title.
		assert_eq!(clean_title("Titre (Kygo Remix) (Lyrics)").0, "Titre");
		assert_eq!(clean_title("(Official Video)").0, "Official Video");
		assert_eq!(clean_title("Titre (sans fin").0, "Titre (sans fin");
		assert_eq!(clean_title("Titre // Visualizer").0, "Titre");
		assert_eq!(clean_title("«  Titre  »").0, "Titre");
		assert_eq!(clean_title("Titre :").0, "Titre");
		// Several featured artists in one bracket.
		assert_eq!(clean_title("Titre [Feat. A & B]").1, ["A", "B"]);
		assert_eq!(clean_title("Titre (avec A, B et C)").1, ["A", "B", "C"]);
		assert_eq!(clean_title("Titre FEAT. A x B").1, ["A", "B"]);
		assert_eq!(clean_title("").0, "");
	}

	#[test]
	fn answers() {
		check(
			answer_for(
				&with_meta(
					"Daft Punk, Pharrell Williams, Nile Rodgers - Get Lucky",
					"Get Lucky (feat. Pharrell Williams)",
					&["Daft Punk", "Pharrell Williams", "Nile Rodgers"],
				),
				None,
			),
			"Get Lucky",
			Some("Daft Punk"),
			&["Pharrell Williams", "Nile Rodgers"],
		);
		check(answer_for(&search_track("Niska, Booba - Médicament"), None), "Médicament", Some("Niska"), &["Booba"]);
		for t in [
			search_track("Earth, Wind & Fire - September"),
			with_meta("Earth, Wind & Fire - September", "September", &["Earth, Wind & Fire"]),
		] {
			let a = check(answer_for(&t, None), "September", Some("Earth, Wind & Fire"), &[]);
			assert_eq!(a.artist_alt, ["Earth"]);
		}
		let apple =
			crate::spotify::make_track("The Boxer", &crate::spotify::split_artists("Simon & Garfunkel"), Some(300_000), None)
				.unwrap();
		let a = check(answer_for(&apple, None), "The Boxer", Some("Simon & Garfunkel"), &[]);
		assert_eq!(a.artist_alt, ["Simon"]);
		check(answer_for(&yt_track("Stromae - Papaoutai (Official Video)"), None), "Papaoutai", Some("Stromae"), &[]);
		check(answer_for(&yt_track("Adele - Hello - Official Video"), None), "Hello", Some("Adele"), &[]);
		check(answer_for(&yt_track("ADELE - HELLO (OFFICIAL VIDEO) 2015"), None), "HELLO", Some("ADELE"), &[]);
		check(answer_for(&yt_track("India.Arie - Video"), None), "Video", Some("India.Arie"), &[]);
		check(answer_for(&channel("Papaoutai", "StromaeVEVO"), None), "Papaoutai", Some("Stromae"), &[]);
		let universal = YtDetails {
			title: Some("Papaoutai".into()),
			channel: Some("Universal Music France".into()),
			channel_is_verified: true,
			..Default::default()
		};
		check(answer_for(&yt_track("Papaoutai"), Some(&universal)), "Papaoutai", None, &[]);
		check(answer_for(&yt_track("GAZO X TIAKOLA - NOTRE DAME"), None), "NOTRE DAME", Some("GAZO"), &["TIAKOLA"]);
		let ytm = YtDetails {
			track: Some("Calm Down".into()),
			artists: vec!["Rema".into(), "Selena Gomez".into()],
			..Default::default()
		};
		check(
			answer_for(&yt_track("Rema, Selena Gomez - Calm Down (Official Video)"), Some(&ytm)),
			"Calm Down",
			Some("Rema"),
			&["Selena Gomez"],
		);
		let many = with_meta("x", "Titre", &["A", "B", "C", "D", "E", "F", "G", "H"]);
		check(answer_for(&many, None), "Titre", Some("A"), &["B", "C", "D"]);
	}

	#[test]
	fn artist_splitting() {
		assert_eq!(split_left("Ninho X Niska"), ["Ninho", "Niska"]);
		assert_eq!(split_left("Gazo x Tiakola"), ["Gazo", "Tiakola"]);
		assert_eq!(split_left("Lil Nas X"), ["Lil Nas X"]);
		assert_eq!(split_left("Malcolm X"), ["Malcolm X"]);
		assert_eq!(split_left("Jay-Z feat. Alicia Keys"), ["Jay-Z", "Alicia Keys"]);
		assert_eq!(split_left("Simon & Garfunkel"), ["Simon & Garfunkel"]);
		let a = check(answer_for(&search_track("Niska, Booba & Ninho - X"), None), "X", Some("Niska, Booba & Ninho"), &[]);
		assert_eq!(a.artist_alt, ["Niska"]);
		let a = check(
			answer_for(&search_track("Tyler, The Creator - EARFQUAKE"), None),
			"EARFQUAKE",
			Some("Tyler, The Creator"),
			&[],
		);
		assert!(a.artist_alt.is_empty());
		assert_eq!(artist_list("Crosby, Stills, Nash & Young"), ["Crosby, Stills, Nash & Young"]);
		assert_eq!(artist_list("Artiste A, Artiste B"), ["Artiste A", "Artiste B"]);
		assert_eq!(artist_list("Tyler, The Creator, Kali Uchis"), ["Tyler, The Creator", "Kali Uchis"]);
		assert_eq!(artist_list("Simon & Garfunkel"), ["Simon & Garfunkel"]);
		assert!(artist_list("  ").is_empty());
		// No split without spaces around the dash, nor when the right side is only a version.
		check(answer_for(&yt_track("Jay-Z"), None), "Jay-Z", None, &[]);
		check(answer_for(&yt_track("Titre - Live"), None), "Titre", None, &[]);
		check(answer_for(&yt_track("Titre - Radio Edit [Audio]"), None), "Titre", None, &[]);
		check(
			answer_for(&search_track("Beyoncé - Single Ladies (Put a Ring on It)"), None),
			"Single Ladies",
			Some("Beyoncé"),
			&[],
		);
		check(
			answer_for(&search_track("The Beatles - Here Comes the Sun - Remastered 2019"), None),
			"Here Comes the Sun",
			Some("The Beatles"),
			&[],
		);
		check(answer_for(&search_track("Daft Punk - Get Lucky (Radio Edit)"), None), "Get Lucky", Some("Daft Punk"), &[]);
		check(answer_for(&search_track("Éric €€, The Band - T"), None), "T", Some("Éric €€, The Band"), &[]);
		// YouTube "artist" field: split only on "·" and "feat.".
		let yt = YtDetails { track: Some("T".into()), artist: Some("A · B feat. C".into()), ..Default::default() };
		check(answer_for(&yt_track("vidéo"), Some(&yt)), "T", Some("A"), &["B", "C"]);
		let yt = YtDetails { track: Some("T".into()), artist: Some("Earth, Wind & Fire".into()), ..Default::default() };
		check(answer_for(&yt_track("vidéo"), Some(&yt)), "T", Some("Earth, Wind & Fire"), &[]);
	}

	#[test]
	fn channels() {
		assert_eq!(channel_artist("Angèle - Topic", false, "Balance ton quoi").as_deref(), Some("Angèle"));
		assert_eq!(channel_artist("StromaeVEVO", false, "Papaoutai").as_deref(), Some("Stromae"));
		assert_eq!(channel_artist("Stromae VEVO", false, "Papaoutai").as_deref(), Some("Stromae"));
		assert_eq!(channel_artist("Stromae", true, "Stromae - Papaoutai (Official Video)").as_deref(), Some("Stromae"));
		assert_eq!(channel_artist("Stromae", true, "Papaoutai"), None);
		assert_eq!(channel_artist("Stromae", false, "Stromae Papaoutai"), None);
		assert_eq!(channel_artist("Universal Music France", true, "Papaoutai"), None);
		assert_eq!(channel_artist("Release - Topic", false, "x"), None);
		assert_eq!(channel_artist("Various Artists - Topic", false, "x"), None);
		assert_eq!(channel_artist("VEVO", false, "x"), None);
		assert_eq!(channel_artist("Ma chaîne", false, "Titre"), None);
		// The video info takes precedence over the channel saved at import.
		let yt =
			YtDetails { title: Some("Balance ton quoi".into()), channel: Some("Angèle - Topic".into()), ..Default::default() };
		check(answer_for(&channel("Balance ton quoi", "Autre chaîne"), Some(&yt)), "Balance ton quoi", Some("Angèle"), &[]);
		check(answer_for(&channel("Balance ton quoi", "Angèle - Topic"), None), "Balance ton quoi", Some("Angèle"), &[]);
	}

	#[test]
	fn feats_deduplicated_and_bounded() {
		let t = with_meta("x", "Titre (feat. b & E)", &["A", "B", "a", "C"]);
		check(answer_for(&t, None), "Titre", Some("A"), &["B", "C", "E"]);
		let t = search_track("A feat. B, C - Titre (feat. B) [ft. D & E]");
		check(answer_for(&t, None), "Titre", Some("A"), &["B", "C", "D"]);
		let t = search_track("A - Titre (feat. A)");
		check(answer_for(&t, None), "Titre", Some("A"), &[]);
	}

	#[test]
	fn missing_title() {
		assert_eq!(answer_for(&yt_track("   "), None), None);
		assert_eq!(answer_for(&yt_track("[...]"), None), None);
		// Title known from YouTube Music: the left part of the displayed title gives the artist
		// if the right part is that very title.
		let yt = YtDetails { track: Some("Papaoutai".into()), ..Default::default() };
		check(answer_for(&yt_track("Stromae - Papaoutai [Clip]"), Some(&yt)), "Papaoutai", Some("Stromae"), &[]);
		check(answer_for(&yt_track("Stromae - Autre chose"), Some(&yt)), "Papaoutai", None, &[]);
		// Spotify title without an artist: never split into artist and title.
		let t = with_meta("Here Comes the Sun - Remastered 2019", "Here Comes the Sun - Remastered 2019", &[]);
		check(answer_for(&t, None), "Here Comes the Sun", None, &[]);
	}

	#[test]
	fn dedupe_keys() {
		let a = with_meta("Daft Punk - Get Lucky", "Get Lucky (Radio Edit)", &["Daft Punk"]);
		let b = yt_track("DAFT PUNK - Get Lucky (Official Audio)");
		assert_eq!(dedupe_key(&a), "get lucky|daft punk");
		assert_eq!(dedupe_key(&a), dedupe_key(&b));
		assert_ne!(dedupe_key(&a), dedupe_key(&yt_track("Daft Punk - One More Time")));
		assert_eq!(dedupe_key(&yt_track("Papaoutai")), "papaoutai|");
		assert_eq!(dedupe_key(&yt_track(" ")), "|");
	}
}
