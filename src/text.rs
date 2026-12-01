use std::sync::OnceLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// The TeamSpeak client turns links into BBCode: `[URL]https://…[/URL]` or
/// `[URL=https://…]text[/URL]`. This recovers the raw link.
pub fn clean_input(s: &str) -> String {
	static URL_WITH_TEXT: OnceLock<Regex> = OnceLock::new();
	static URL_TAG: OnceLock<Regex> = OnceLock::new();
	let with_text = URL_WITH_TEXT.get_or_init(|| Regex::new(r"(?is)\[url=([^\]]+)\].*?\[/url\]").unwrap());
	let tag = URL_TAG.get_or_init(|| Regex::new(r"(?i)\[/?url\]").unwrap());

	let s = with_text.replace_all(s, |c: &regex::Captures| c[1].trim_matches(|ch| ch == '"' || ch == '\'').to_string());
	let s = tag.replace_all(&s, "");
	s.trim().to_string()
}

/// Removes BBCode tags (`[b]`, `[URL=…]`…) for plain-text display.
pub fn strip_bbcode(s: &str) -> String {
	static TAG: OnceLock<Regex> = OnceLock::new();
	let re = TAG.get_or_init(|| Regex::new(r"(?i)\[/?(b|i|u|color|url|size)(=[^\]]*)?\]").unwrap());
	re.replace_all(s, "").into_owned()
}

/// Folded form of a text, to compare nicknames or answers regardless of case and accents:
/// lowercase, accents removed (NFKD then combining marks dropped), ligatures and special
/// letters expanded (œ→oe, æ→ae, ß→ss, ø→o, ł→l, đ→d), "$" → "s", apostrophes
/// (' ’ ‘ ʼ ` ´) → space, "&" and "+" → space, any other non-alphanumeric character → space,
/// runs of spaces collapsed.
pub fn fold(s: &str) -> String {
	// Modifier-letter apostrophes (ʼ, ʻ) are alphabetic as far as Unicode is concerned.
	const APOSTROPHES: &[char] = &['\'', '’', '‘', 'ʼ', 'ʻ', '`', '´'];
	let mut out = String::with_capacity(s.len());
	// A separator is only written before the next word: no leading, trailing or doubled space.
	let mut gap = false;
	let chars = s.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).flat_map(char::to_lowercase);
	for c in chars {
		let mut buf = [0u8; 4];
		let piece: &str = match c {
			'œ' => "oe",
			'æ' => "ae",
			'ß' => "ss",
			'ø' => "o",
			'ł' => "l",
			'đ' => "d",
			'$' => "s",
			c if c.is_alphanumeric() && !APOSTROPHES.contains(&c) => c.encode_utf8(&mut buf),
			_ => {
				gap = true;
				continue;
			}
		};
		if gap && !out.is_empty() {
			out.push(' ');
		}
		gap = false;
		out.push_str(piece);
	}
	out
}

/// `fold`, then split into words.
pub fn words(s: &str) -> Vec<String> {
	fold(s).split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Duration as `m:ss` or `h:mm:ss`.
pub fn fmt_duration(secs: u64) -> String {
	let h = secs / 3600;
	let m = (secs % 3600) / 60;
	let s = secs % 60;
	if h > 0 {
		format!("{}:{:02}:{:02}", h, m, s)
	} else {
		format!("{}:{:02}", m, s)
	}
}

/// Keeps a title from breaking the BBCode formatting of the message.
pub fn escape(s: &str) -> String {
	s.replace('[', "(").replace(']', ")")
}

/// Link usable inside an [URL=…] tag without being able to close the tag (BBCode injection).
pub fn escape_url(url: &str) -> String {
	url.replace('[', "%5B").replace(']', "%5D")
}

/// Truncates a string to `max` characters (appending "…").
pub fn truncate(s: &str, max: usize) -> String {
	if s.chars().count() <= max {
		s.to_string()
	} else {
		let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
		out.push('…');
		out
	}
}

/// Splits a long message into chunks TeamSpeak accepts (1024-character limit),
/// preferably breaking at newlines.
pub fn split_message(s: &str, max: usize) -> Vec<String> {
	let mut parts = Vec::new();
	let mut current = String::new();
	for line in s.split('\n') {
		let line = truncate(line, max);
		let needed = current.chars().count() + line.chars().count() + usize::from(!current.is_empty());
		if !current.is_empty() && needed > max {
			parts.push(std::mem::take(&mut current));
		}
		if !current.is_empty() {
			current.push('\n');
		}
		current.push_str(&line);
	}
	if !current.is_empty() {
		parts.push(current);
	}
	parts
}

/// An error followed by its causes, as `error: cause: cause`. HTTP client errors only display
/// their outermost layer; the causes (connection refused, DNS failure, invalid JSON...) are what
/// tells the user what went wrong. A cause already included in the text is not repeated.
/// Callers pass body and decode errors through `reqwest::Error::without_url`: since reqwest 0.12
/// they carry the full request URL, which can be long and include the searched text.
pub fn error_chain(e: &dyn std::error::Error) -> String {
	let mut out = e.to_string();
	let mut source = e.source();
	while let Some(cause) = source {
		let text = cause.to_string();
		if !text.is_empty() && !out.contains(&text) {
			out.push_str(": ");
			out.push_str(&text);
		}
		source = cause.source();
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn bbcode_links() {
		assert_eq!(
			clean_input("[URL]https://www.youtube.com/watch?v=dQw4w9WgXcQ[/URL]"),
			"https://www.youtube.com/watch?v=dQw4w9WgXcQ"
		);
		assert_eq!(clean_input("[url=https://open.spotify.com/track/abc]Ma chanson[/url]"), "https://open.spotify.com/track/abc");
		assert_eq!(clean_input("  daft punk one more time "), "daft punk one more time");
	}

	#[test]
	fn folding() {
		assert_eq!(fold("  Beyoncé  "), "beyonce");
		assert_eq!(fold("Mötley Crüe"), "motley crue");
		assert_eq!(fold("ÉLÉONORE ça"), "eleonore ca");
		assert_eq!(fold("Œuvre Cœur Æther"), "oeuvre coeur aether");
		assert_eq!(fold("Straße ẞ"), "strasse ss");
		assert_eq!(fold("Søren Łukasz Đorđe"), "soren lukasz dorde");
		assert_eq!(fold("ﬁnale ﬂow"), "finale flow");
		assert_eq!(fold("Ke$ha A$AP Rocky"), "kesha asap rocky");
		for a in ["'", "’", "‘", "ʼ", "`", "´"] {
			assert_eq!(fold(&format!("L{}Aziza", a)), "l aziza", "apostrophe {:?}", a);
		}
		assert_eq!(fold("Simon & Garfunkel"), "simon garfunkel");
		assert_eq!(fold("C+C Music Factory"), "c c music factory");
		assert_eq!(fold("AC/DC -- Jay-Z !! P!nk"), "ac dc jay z p nk");
		assert_eq!(fold("a\t\n  b"), "a b");
		assert_eq!(fold("Mambo No. 5"), "mambo no 5");
		assert_eq!(fold("宇多田ヒカル"), "宇多田ヒカル");
		assert_eq!(fold(""), "");
		assert_eq!(fold(" -- ' "), "");
	}

	#[test]
	fn word_split() {
		assert_eq!(words("Daft Punk - Get Lucky (feat. Pharrell)"), ["daft", "punk", "get", "lucky", "feat", "pharrell"]);
		assert_eq!(words("l’été"), ["l", "ete"]);
		assert!(words("  ...  ").is_empty());
	}

	#[test]
	fn durations() {
		assert_eq!(fmt_duration(5), "0:05");
		assert_eq!(fmt_duration(65), "1:05");
		assert_eq!(fmt_duration(3725), "1:02:05");
	}

	#[test]
	fn splitting() {
		let msg = (0..100).map(|i| format!("ligne {}", i)).collect::<Vec<_>>().join("\n");
		let parts = split_message(&msg, 100);
		assert!(parts.len() > 1);
		assert!(parts.iter().all(|p| p.chars().count() <= 100));
		assert_eq!(parts.join("\n"), msg);
	}

	#[test]
	fn error_causes() {
		#[derive(Debug)]
		struct Layer(&'static str, Option<Box<Layer>>);
		impl std::fmt::Display for Layer {
			fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
				f.write_str(self.0)
			}
		}
		impl std::error::Error for Layer {
			fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
				self.1.as_deref().map(|l| l as _)
			}
		}
		let e = Layer("request failed", Some(Box::new(Layer("tcp connect error", Some(Box::new(Layer("refused", None)))))));
		assert_eq!(error_chain(&e), "request failed: tcp connect error: refused");
		// Causes the outer layer already displays are not repeated.
		let e = Layer("request failed: refused", Some(Box::new(Layer("refused", Some(Box::new(Layer("refused", None)))))));
		assert_eq!(error_chain(&e), "request failed: refused");
		assert_eq!(error_chain(&Layer("alone", None)), "alone");
	}

	/// A response body that is not JSON: the message names the problem without the request URL.
	#[tokio::test]
	async fn decode_error_without_url() {
		use tokio::io::{AsyncReadExt, AsyncWriteExt};
		let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
		let url = format!("http://{}/search?q=titre", listener.local_addr().unwrap());
		let server = tokio::spawn(async move {
			let (mut sock, _) = listener.accept().await.unwrap();
			let mut buf = [0u8; 1024];
			let _ = sock.read(&mut buf).await;
			sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad").await.unwrap();
		});
		let http = reqwest::Client::builder().no_proxy().build().unwrap();
		let e = http.get(&url).send().await.unwrap().json::<serde_json::Value>().await.unwrap_err();
		assert!(error_chain(&e).contains("/search?q=titre"));
		assert_eq!(error_chain(&e.without_url()), "error decoding response body: expected value at line 1 column 1");
		server.await.unwrap();
	}
}
