//! Languages of the texts people read: chat replies, dashboard API messages and announcements.
//!
//! Logs stay in English. Every user-facing text is written next to the code that uses it, in
//! every language, and picked with [`tr!`]:
//!
//! ```ignore
//! fn queue_empty(l: Lang) -> &'static str {
//!     tr!(l, en: "The queue is empty.", fr: "La file d'attente est vide.")
//! }
//! ```
//!
//! `tr!` expands to an exhaustive `match`, so adding a language to [`Lang`] makes the compiler
//! point at every text that still needs a translation.
//!
//! Which language to use:
//! - chat replies, announcements and everything the bot pushes on its own (state, game feed):
//!   the bot language (`Config::lang`, `Bot::lang`);
//! - answers to a dashboard request: the language of that request (`Accept-Language`, sent by the
//!   dashboard on every request; the bot language when absent).

use serde::{Deserialize, Serialize};

/// A language of the bot and the dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
	/// English (default for new installs).
	#[default]
	En,
	/// French.
	Fr,
}

impl Lang {
	/// Every language, in the order the dashboard lists them.
	pub const ALL: [Lang; 2] = [Lang::En, Lang::Fr];

	/// Code used in settings, config.toml and HTTP headers: "en", "fr".
	pub fn code(self) -> &'static str {
		match self {
			Lang::En => "en",
			Lang::Fr => "fr",
		}
	}

	/// Reads a language tag: "en", "fr", "FR", "fr-CH", "en_US"... (primary subtag only).
	pub fn parse(tag: &str) -> Option<Lang> {
		let primary = tag.trim().split(['-', '_']).next()?.trim();
		Lang::ALL.into_iter().find(|l| primary.eq_ignore_ascii_case(l.code()))
	}

	/// Preferred supported language of an `Accept-Language` header ("fr-CH, fr;q=0.9, en;q=0.8").
	/// Tags are taken by decreasing quality, then in order; `q=0` excludes a tag. `None` when no
	/// supported language is listed (the caller then falls back to the bot language).
	pub fn from_accept_language(header: &str) -> Option<Lang> {
		let mut best: Option<(f32, Lang)> = None;
		for item in header.split(',') {
			let mut parts = item.split(';');
			let Some(lang) = parts.next().and_then(Lang::parse) else { continue };
			let mut q = 1.0_f32;
			for p in parts {
				if let Some(v) = p.trim().strip_prefix("q=").or_else(|| p.trim().strip_prefix("Q=")) {
					q = v.trim().parse().unwrap_or(0.0);
				}
			}
			if q > 0.0 && best.is_none_or(|(bq, _)| q > bq) {
				best = Some((q, lang));
			}
		}
		best.map(|(_, l)| l)
	}

	/// Whether `n` takes the plural form: English uses the singular for 1 only, French for 0 and 1.
	pub fn is_plural(self, n: u64) -> bool {
		match self {
			Lang::En => n != 1,
			Lang::Fr => n > 1,
		}
	}

	/// `one` or `many` depending on `n` (see [`Lang::is_plural`]).
	pub fn plural<'a>(self, n: u64, one: &'a str, many: &'a str) -> &'a str {
		if self.is_plural(n) {
			many
		} else {
			one
		}
	}
}

impl std::fmt::Display for Lang {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(self.code())
	}
}

/// Picks the text of a language: `tr!(l, en: "Hello", fr: "Bonjour")`. Each arm is any
/// expression (`format!(...)` included); only the chosen one is evaluated. Both arms must have
/// the same type. Available in every module (`#[macro_use]` in main.rs).
macro_rules! tr {
	($l:expr, en: $en:expr, fr: $fr:expr $(,)?) => {
		match $l {
			$crate::i18n::Lang::En => $en,
			$crate::i18n::Lang::Fr => $fr,
		}
	};
}

/// Display name of a stored name in `l`. Two names are stored in French whatever the language
/// (history, records and game players depend on them staying the same): the requester of what
/// is started from the dashboard (`stats::DASHBOARD_REQUESTER`) and the name of a password
/// session (`access::OWNER_NAME`). They are translated only when shown; every other name (a
/// TeamSpeak nickname, a blind test nickname) is returned unchanged.
pub fn shown_name(name: &str, l: Lang) -> &str {
	if name == crate::stats::DASHBOARD_REQUESTER {
		tr!(l, en: "Dashboard", fr: crate::stats::DASHBOARD_REQUESTER)
	} else if name == crate::access::OWNER_NAME {
		tr!(l, en: "Administrator", fr: crate::access::OWNER_NAME)
	} else {
		name
	}
}

#[cfg(test)]
pub mod tests {
	use super::*;

	/// Fails when an English text looks French: accented letters, French punctuation spacing
	/// or common French words. Used by the guard tests of each module.
	pub fn assert_english(text: &str) {
		const ACCENTS: &str = "àâäçéèêëîïôöùûüÿœæÀÂÄÇÉÈÊËÎÏÔÖÙÛÜŸŒÆ«»";
		assert!(!text.chars().any(|c| ACCENTS.contains(c)), "French characters in an English text: {:?}", text);
		let lower = format!(" {} ", text.to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
		for w in [
			" le ",
			" la ",
			" les ",
			" des ",
			" du ",
			" une ",
			" est ",
			" pas ",
			" pour ",
			" dans ",
			" avec ",
			" erreur ",
			" titre ",
			" titres ",
			" réglages ",
			" lecture ",
			" file d'attente ",
			" tu ",
			" ton ",
			" ta ",
		] {
			assert!(!lower.contains(w), "French word {:?} in an English text: {:?}", w.trim(), text);
		}
	}

	#[test]
	fn parse_tags() {
		assert_eq!(Lang::parse("en"), Some(Lang::En));
		assert_eq!(Lang::parse(" FR "), Some(Lang::Fr));
		assert_eq!(Lang::parse("fr-CH"), Some(Lang::Fr));
		assert_eq!(Lang::parse("en_GB"), Some(Lang::En));
		assert_eq!(Lang::parse("de"), None);
		assert_eq!(Lang::parse(""), None);
		assert_eq!(Lang::En.code(), "en");
		assert_eq!(Lang::Fr.to_string(), "fr");
	}

	#[test]
	fn accept_language() {
		assert_eq!(Lang::from_accept_language("fr"), Some(Lang::Fr));
		assert_eq!(Lang::from_accept_language("en"), Some(Lang::En));
		assert_eq!(Lang::from_accept_language("fr-CH, fr;q=0.9, en;q=0.8, de;q=0.7"), Some(Lang::Fr));
		assert_eq!(Lang::from_accept_language("de-DE, en;q=0.5, fr;q=0.4"), Some(Lang::En));
		assert_eq!(Lang::from_accept_language("en;q=0.2, fr;q=0.9"), Some(Lang::Fr));
		assert_eq!(Lang::from_accept_language("fr;q=0, en"), Some(Lang::En));
		assert_eq!(Lang::from_accept_language("de, it"), None);
		assert_eq!(Lang::from_accept_language(""), None);
		assert_eq!(Lang::from_accept_language("*"), None);
	}

	#[test]
	fn serde_codes() {
		assert_eq!(serde_json::to_string(&Lang::Fr).unwrap(), "\"fr\"");
		assert_eq!(serde_json::from_str::<Lang>("\"en\"").unwrap(), Lang::En);
		assert!(serde_json::from_str::<Lang>("\"de\"").is_err());
		assert_eq!(Lang::default(), Lang::En);
	}

	#[test]
	fn plurals() {
		assert_eq!(Lang::En.plural(0, "track", "tracks"), "tracks");
		assert_eq!(Lang::En.plural(1, "track", "tracks"), "track");
		assert_eq!(Lang::Fr.plural(0, "titre", "titres"), "titre");
		assert_eq!(Lang::Fr.plural(1, "titre", "titres"), "titre");
		assert_eq!(Lang::Fr.plural(2, "titre", "titres"), "titres");
		assert_eq!(tr!(Lang::En, en: "Hello", fr: "Bonjour"), "Hello");
		assert_eq!(tr!(Lang::Fr, en: format!("{} tracks", 2), fr: format!("{} titres", 2)), "2 titres");
	}

	#[test]
	fn stored_names_are_translated_when_shown() {
		assert_eq!(shown_name(crate::stats::DASHBOARD_REQUESTER, Lang::En), "Dashboard");
		assert_eq!(shown_name(crate::stats::DASHBOARD_REQUESTER, Lang::Fr), "Tableau de bord");
		assert_eq!(shown_name(crate::access::OWNER_NAME, Lang::En), "Administrator");
		assert_eq!(shown_name(crate::access::OWNER_NAME, Lang::Fr), "Administrateur");
		assert_eq!(shown_name("Arthur", Lang::En), "Arthur");
		assert_eq!(shown_name("Arthur", Lang::Fr), "Arthur");
	}

	#[test]
	fn english_guard_catches_french() {
		assert_english("The queue is empty.");
		assert_english("Track added (position 3): Song");
		for fr in ["La file d'attente est vide.", "Réglages enregistrés.", "Erreur : rien", "« x »", "Ajouté à la file"] {
			assert!(std::panic::catch_unwind(|| assert_english(fr)).is_err(), "not caught: {}", fr);
		}
	}
}
