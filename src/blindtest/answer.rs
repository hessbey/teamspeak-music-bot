//! Matching of player guesses against the items to find (title, artist, featured artists).
//!
//! Texts are folded (case, accents, punctuation) then squashed without spaces, which absorbs
//! hyphens and elisions ("l'aziza" = "laziza"). A tolerance proportional to the length lets
//! typos through on long names without accepting similar short words ("love" / "live").

use super::meta::Answer;
use crate::i18n::Lang;
use crate::text::words;

/// Maximum length of a guess, in characters.
pub const MAX_GUESS_CHARS: usize = 80;
/// Maximum number of words in a guess, after normalisation.
pub const MAX_GUESS_WORDS: usize = 10;
/// Number of words in a guess that may match nothing without the guess being rejected.
const FREE_TOKENS: usize = 2;
/// Minimum share of the full form that a reduced form must keep (60 %).
const REDUCED_MIN_PERCENT: usize = 60;

/// Stop words: ignored in reduced forms, never enough on their own.
const STOP: &[&str] = &[
	"the",
	"a",
	"an",
	"le",
	"la",
	"les",
	"l",
	"un",
	"une",
	"des",
	"de",
	"du",
	"d",
	"et",
	"and",
	"of",
	"feat",
	"ft",
	"featuring",
	"with",
	"avec",
	"x",
];

/// Spelled-out numbers replaced by their digits (longest sequences first).
const NUMBERS: &[(&[&str], &str)] = &[
	(&["quatre", "vingt", "dix"], "90"),
	(&["quatre", "vingts", "dix"], "90"),
	(&["quatre", "vingt"], "80"),
	(&["quatre", "vingts"], "80"),
	(&["soixante", "dix"], "70"),
	(&["dix", "sept"], "17"),
	(&["dix", "huit"], "18"),
	(&["dix", "neuf"], "19"),
	(&["two"], "2"),
	(&["three"], "3"),
	(&["four"], "4"),
	(&["five"], "5"),
	(&["six"], "6"),
	(&["seven"], "7"),
	(&["eight"], "8"),
	(&["nine"], "9"),
	(&["ten"], "10"),
	(&["eleven"], "11"),
	(&["twelve"], "12"),
	(&["thirteen"], "13"),
	(&["fourteen"], "14"),
	(&["fifteen"], "15"),
	(&["sixteen"], "16"),
	(&["seventeen"], "17"),
	(&["eighteen"], "18"),
	(&["nineteen"], "19"),
	(&["twenty"], "20"),
	(&["thirty"], "30"),
	(&["forty"], "40"),
	(&["fifty"], "50"),
	(&["sixty"], "60"),
	(&["seventy"], "70"),
	(&["eighty"], "80"),
	(&["ninety"], "90"),
	(&["hundred"], "100"),
	(&["deux"], "2"),
	(&["trois"], "3"),
	(&["quatre"], "4"),
	(&["cinq"], "5"),
	(&["sept"], "7"),
	(&["huit"], "8"),
	(&["neuf"], "9"),
	(&["dix"], "10"),
	(&["onze"], "11"),
	(&["douze"], "12"),
	(&["treize"], "13"),
	(&["quatorze"], "14"),
	(&["quinze"], "15"),
	(&["seize"], "16"),
	(&["vingt"], "20"),
	(&["trente"], "30"),
	(&["quarante"], "40"),
	(&["cinquante"], "50"),
	(&["soixante"], "60"),
];

/// Words dropped before a number ("Mambo No. 5" → "mambo 5").
const NUMBER_PREFIXES: &[&str] = &["no", "n", "number", "numero"];

/// Kind of item to find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
	Title,
	Artist,
	Feat,
}

/// Item to find, prepared once per round.
#[derive(Debug, Clone)]
pub struct Target {
	pub kind: Kind,
	/// 0 for the title and the artist; 0, 1, 2 for the featured artists.
	pub index: u8,
	pub display: String,
	/// "Full" forms: all words concatenated without spaces (stop words included).
	pub full: Vec<String>,
	/// "Reduced" forms: non-stop words concatenated, only when they keep at least 60 % of the
	/// length of the full form.
	pub reduced: Vec<String>,
	/// The item has only stop words ("The The"): only the full forms are used.
	pub all_stop: bool,
	/// One-character main form: the whole guess must be exactly the item.
	pub whole_guess_only: bool,
	/// Two-character main form: one word of the guess must be equal to it.
	pub single_token_only: bool,
}

impl Target {
	/// `alts`: other texts accepted for this item ("Simon" for "Simon & Garfunkel").
	pub fn new(kind: Kind, index: u8, display: &str, alts: &[String]) -> Self {
		let mut t = Target {
			kind,
			index,
			display: display.to_string(),
			full: Vec::new(),
			reduced: Vec::new(),
			all_stop: false,
			whole_guess_only: false,
			single_token_only: false,
		};
		let (all_stop, primary) = t.add_forms(display);
		t.all_stop = all_stop;
		let primary_len = primary.chars().count();
		t.whole_guess_only = primary_len == 1;
		t.single_token_only = primary_len == 2;
		for alt in alts {
			t.add_forms(alt);
		}
		t
	}

	/// Adds the forms of a text (and its "!" → "i" variant, for "P!nk"). Returns whether the text
	/// has only stop words, and its main form (reduced, otherwise full).
	fn add_forms(&mut self, text: &str) -> (bool, String) {
		let (all_stop, full, reduced) = forms(text);
		let primary = reduced.clone().unwrap_or_else(|| full.clone());
		self.push(full, reduced);
		if text.contains('!') {
			let (_, full, reduced) = forms(&text.replace('!', "i"));
			self.push(full, reduced);
		}
		(all_stop, primary)
	}

	fn push(&mut self, full: String, reduced: Option<String>) {
		if !full.is_empty() && !self.full.contains(&full) {
			self.full.push(full);
		}
		if let Some(r) = reduced.filter(|r| !r.is_empty() && !self.reduced.contains(r)) {
			self.reduced.push(r);
		}
	}
}

/// Forms of a text: (only stop words, full form, accepted reduced form).
fn forms(text: &str) -> (bool, String, Option<String>) {
	let tokens = answer_tokens(text);
	let full = tokens.concat();
	let kept: Vec<&String> = tokens.iter().filter(|t| !is_stop(t)).collect();
	let all_stop = !tokens.is_empty() && kept.is_empty();
	let reduced: String = kept.into_iter().map(String::as_str).collect();
	let long_enough = reduced.chars().count() * 100 >= full.chars().count() * REDUCED_MIN_PERCENT;
	(all_stop, full, (!all_stop && long_enough).then_some(reduced))
}

/// Items to find for an answer: title, main artist, then featured artists.
pub fn targets(answer: &Answer) -> Vec<Target> {
	let mut out = vec![Target::new(Kind::Title, 0, &answer.title, &[])];
	if let Some(a) = &answer.artist {
		out.push(Target::new(Kind::Artist, 0, a, &answer.artist_alt));
	}
	for (i, f) in answer.feats.iter().enumerate() {
		out.push(Target::new(Kind::Feat, i as u8, f, &[]));
	}
	out
}

fn is_stop(t: &str) -> bool {
	STOP.contains(&t)
}

fn is_number(t: &str) -> bool {
	!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

/// Folded words of a text, with spelled-out numbers replaced by their digits and "no / n /
/// number / numero" dropped before a number.
pub fn answer_tokens(s: &str) -> Vec<String> {
	let w = words(s);
	let mut out: Vec<String> = Vec::with_capacity(w.len());
	let mut i = 0;
	while i < w.len() {
		let hit = NUMBERS
			.iter()
			.find(|(seq, _)| w.len() - i >= seq.len() && w[i..i + seq.len()].iter().zip(seq.iter()).all(|(a, b)| a == b));
		match hit {
			Some((seq, digits)) => {
				out.push(digits.to_string());
				i += seq.len();
			}
			None => {
				out.push(w[i].clone());
				i += 1;
			}
		}
	}
	let mut result = Vec::with_capacity(out.len());
	for (i, t) in out.iter().enumerate() {
		let before_number = out.get(i + 1).is_some_and(|n| is_number(n));
		if !(before_number && NUMBER_PREFIXES.contains(&t.as_str())) {
			result.push(t.clone());
		}
	}
	result
}

/// Checks a guess before matching it. Returns its words, or the error message to show (in
/// `l`; only the message depends on the language, never the words).
pub fn check_guess(text: &str, l: Lang) -> Result<Vec<String>, String> {
	let text = text.trim();
	if text.chars().count() > MAX_GUESS_CHARS {
		return Err(tr!(l,
			en: format!("Answer too long ({} characters at most).", MAX_GUESS_CHARS),
			fr: format!("Réponse trop longue ({} caractères au plus).", MAX_GUESS_CHARS),
		));
	}
	let tokens = answer_tokens(text);
	if tokens.is_empty() {
		return Err(tr!(l, en: "Write an answer.", fr: "Écris une réponse.").into());
	}
	if tokens.len() > MAX_GUESS_WORDS {
		return Err(tr!(l,
			en: format!("Answer too long ({} words at most).", MAX_GUESS_WORDS),
			fr: format!("Réponse trop longue ({} mots au plus).", MAX_GUESS_WORDS),
		));
	}
	Ok(tokens)
}

/// Typos tolerated for a form of `len` characters.
pub fn tolerance(len: usize) -> usize {
	match len {
		0..=4 => 0,
		5..=7 => 1,
		8..=12 => 2,
		_ => (len * 18 / 100).min(5),
	}
}

/// Edit distance where swapping two adjacent letters counts as a single typo (restricted
/// Damerau-Levenshtein).
fn distance(a: &[char], b: &[char]) -> usize {
	let (n, m) = (a.len(), b.len());
	let mut prev2 = vec![0usize; m + 1];
	let mut prev: Vec<usize> = (0..=m).collect();
	let mut cur = vec![0usize; m + 1];
	for i in 1..=n {
		cur[0] = i;
		for j in 1..=m {
			let cost = usize::from(a[i - 1] != b[j - 1]);
			let mut d = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
			if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
				d = d.min(prev2[j - 2] + 1);
			}
			cur[j] = d;
		}
		std::mem::swap(&mut prev2, &mut prev);
		std::mem::swap(&mut prev, &mut cur);
	}
	prev[m]
}

/// Outcome of a guess.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuessOutcome {
	/// Items (indices into `targets`) unlocked by this guess.
	pub found: Vec<usize>,
	/// Items already found by this player that this guess also names.
	pub covered_already: Vec<usize>,
}

/// Contiguous run of words in a guess.
struct Window {
	start: usize,
	end: usize,
	full: Vec<char>,
	reduced: Vec<char>,
	all_stop: bool,
}

/// Items unlocked by a guess. `already`: items already found by this player (they cover words
/// of the guess but are not returned in `found`).
///
/// A guess in which more than two words (stop words aside) match no item unlocks nothing:
/// pasting a list of candidates earns no points.
pub fn matches(guess: &str, targets: &[Target], already: &[usize]) -> GuessOutcome {
	let tokens = answer_tokens(guess);
	if tokens.is_empty() || tokens.len() > MAX_GUESS_WORDS {
		return GuessOutcome::default();
	}
	let stop: Vec<bool> = tokens.iter().map(|t| is_stop(t)).collect();
	let whole: String = tokens.concat();
	let mut windows = Vec::new();
	for start in 0..tokens.len() {
		for end in start + 1..=tokens.len() {
			let slice = &tokens[start..end];
			windows.push(Window {
				start,
				end,
				full: slice.concat().chars().collect(),
				reduced: slice.iter().zip(&stop[start..end]).filter(|(_, s)| !**s).flat_map(|(t, _)| t.chars()).collect(),
				all_stop: stop[start..end].iter().all(|s| *s),
			});
		}
	}

	let mut covered = vec![false; tokens.len()];
	let mut outcome = GuessOutcome::default();
	for (ti, target) in targets.iter().enumerate() {
		let mut cover = vec![false; tokens.len()];
		let mut hit = false;
		let families = [(&target.full, true), (&target.reduced, false)];
		for (forms, is_full) in families {
			for form in forms.iter() {
				let f: Vec<char> = form.chars().collect();
				match f.len() {
					0 => {}
					1 => {
						if whole == *form {
							hit = true;
							cover.iter_mut().for_each(|c| *c = true);
						}
					}
					2 => {
						for (k, t) in tokens.iter().enumerate() {
							if t == form && (!stop[k] || target.all_stop) {
								hit = true;
								cover[k] = true;
							}
						}
					}
					len => {
						let k = tolerance(len);
						for w in &windows {
							if w.all_stop && !target.all_stop {
								continue;
							}
							let text = if is_full { &w.full } else { &w.reduced };
							if text.is_empty() || text.len() + k < len || text.len() > len + k {
								continue;
							}
							if distance(text, &f) <= k {
								hit = true;
								cover[w.start..w.end].iter_mut().for_each(|c| *c = true);
							}
						}
					}
				}
			}
		}
		if hit {
			covered.iter_mut().zip(&cover).for_each(|(c, n)| *c |= *n);
			if already.contains(&ti) {
				outcome.covered_already.push(ti);
			} else {
				outcome.found.push(ti);
			}
		}
	}

	let free = covered.iter().zip(&stop).filter(|(c, s)| !**c && !**s).count();
	if free > FREE_TOKENS {
		return GuessOutcome::default();
	}
	outcome
}

#[cfg(test)]
mod tests {
	use super::*;

	fn t(kind: Kind, display: &str) -> Target {
		Target::new(kind, 0, display, &[])
	}

	/// Unlocked items, as their display texts.
	fn found(guess: &str, targets: &[Target]) -> Vec<String> {
		matches(guess, targets, &[]).found.iter().map(|i| targets[*i].display.clone()).collect()
	}

	fn ok(guess: &str, targets: &[Target], expected: &[&str]) {
		assert_eq!(found(guess, targets), expected, "guess {:?}", guess);
	}

	#[test]
	fn tokens() {
		assert_eq!(answer_tokens("Seven Nation Army"), ["7", "nation", "army"]);
		assert_eq!(answer_tokens("Twenty One Pilots"), ["20", "one", "pilots"]);
		assert_eq!(answer_tokens("Mambo No. 5"), ["mambo", "5"]);
		assert_eq!(answer_tokens("mambo number 5"), ["mambo", "5"]);
		assert_eq!(answer_tokens("Numéro deux"), ["2"]);
		assert_eq!(answer_tokens("N°5"), ["5"]);
		assert_eq!(answer_tokens("No Woman No Cry"), ["no", "woman", "no", "cry"]);
		assert_eq!(answer_tokens("Dix-sept ans"), ["17", "ans"]);
		assert_eq!(answer_tokens("Quatre-vingt-dix"), ["90"]);
		assert_eq!(answer_tokens("quatre vingts"), ["80"]);
		assert_eq!(answer_tokens("soixante dix"), ["70"]);
		assert_eq!(answer_tokens("soixante"), ["60"]);
		assert_eq!(answer_tokens("Les Trois Cloches"), ["les", "3", "cloches"]);
		assert_eq!(answer_tokens("One Love"), ["one", "love"]);
		assert_eq!(answer_tokens("Un jour une femme zero cent"), ["un", "jour", "une", "femme", "zero", "cent"]);
		assert_eq!(answer_tokens("hundred"), ["100"]);
	}

	#[test]
	fn target_forms() {
		let beatles = t(Kind::Artist, "The Beatles");
		assert_eq!(beatles.full, ["thebeatles"]);
		assert_eq!(beatles.reduced, ["beatles"]);
		assert_eq!(t(Kind::Artist, "AC/DC").full, ["acdc"]);
		assert_eq!(t(Kind::Artist, "Jay-Z").full, ["jayz"]);
		let aziza = t(Kind::Title, "L'Aziza");
		assert_eq!((aziza.full.as_slice(), aziza.reduced.as_slice()), (&["laziza".to_string()][..], &["aziza".to_string()][..]));
		let temps = t(Kind::Title, "Avec le temps");
		assert_eq!(temps.full, ["avecletemps"]);
		assert!(temps.reduced.is_empty(), "5 < 0,6 × 11");
		let mer = t(Kind::Title, "La Mer");
		assert_eq!((mer.full[0].as_str(), mer.reduced[0].as_str()), ("lamer", "mer"));
		let the = t(Kind::Artist, "The The");
		assert!(the.all_stop);
		assert_eq!(the.full, ["thethe"]);
		assert!(the.reduced.is_empty());
		assert_eq!(t(Kind::Title, "Seven Nation Army").full, ["7nationarmy"]);
		let pink = t(Kind::Artist, "P!nk");
		assert!(pink.full.contains(&"pink".to_string()) && pink.reduced.contains(&"pink".to_string()));
		let simon = Target::new(Kind::Artist, 0, "Simon & Garfunkel", &["Simon".into()]);
		assert_eq!(simon.full, ["simongarfunkel", "simon"]);
		assert!(t(Kind::Artist, "M").whole_guess_only);
		let u2 = t(Kind::Artist, "U2");
		assert!(u2.single_token_only && !u2.whole_guess_only);
		assert!(!beatles.whole_guess_only && !beatles.single_token_only);
	}

	#[test]
	fn tolerances() {
		assert_eq!((tolerance(4), tolerance(5), tolerance(7), tolerance(8), tolerance(12)), (0, 1, 1, 2, 2));
		assert_eq!((tolerance(13), tolerance(23), tolerance(28), tolerance(40)), (2, 4, 5, 5));
		let c = |s: &str| s.chars().collect::<Vec<_>>();
		assert_eq!(distance(&c("beyonce"), &c("beyonse")), 1);
		assert_eq!(distance(&c("abcd"), &c("abdc")), 1, "inversion");
		assert_eq!(distance(&c("alorsondanse"), &c("alorondance")), 2);
		assert_eq!(distance(&c(""), &c("abc")), 3);
		assert_eq!(distance(&c("kitten"), &c("sitting")), 3);
	}

	#[test]
	fn reference_examples() {
		use Kind::*;
		let lucky = [t(Title, "Get Lucky")];
		// 1
		ok("get lucky", &lucky, &["Get Lucky"]);
		// 2
		let daft = [t(Artist, "Daft Punk"), t(Title, "Get Lucky")];
		ok("daft punk get lucky", &daft, &["Daft Punk", "Get Lucky"]);
		// 3
		ok("beyonse", &[t(Artist, "Beyoncé")], &["Beyoncé"]);
		// 4
		ok("beatles", &[t(Artist, "The Beatles")], &["The Beatles"]);
		// 5
		ok("alor on dance", &[t(Title, "Alors on danse")], &["Alors on danse"]);
		// 6
		ok("u3", &[t(Artist, "U2")], &[]);
		// 7
		ok("live", &[t(Title, "Love")], &[]);
		// 8
		ok("jay z", &[t(Artist, "Jay-Z")], &["Jay-Z"]);
		// 9
		ok("pharrell", &[t(Feat, "Pharrell Williams")], &[]);
		// 10, 11
		let weeknd = [t(Artist, "The Weeknd")];
		ok("the", &weeknd, &[]);
		ok("the weekend", &weeknd, &["The Weeknd"]);
		// 12
		let boheme = [t(Title, "La Bohème")];
		ok("la boheme", &boheme, &["La Bohème"]);
		ok("la", &boheme, &[]);
		// 13, 14
		ok("acdc", &[t(Artist, "AC/DC")], &["AC/DC"]);
		ok("mylene farmer", &[t(Artist, "Mylène Farmer")], &["Mylène Farmer"]);
		// 15
		ok("tox", &[t(Title, "Toxic")], &[]);
		// 16
		let m = [t(Artist, "M")];
		ok("m pokora", &m, &[]);
		ok("m", &m, &["M"]);
		// 17
		ok("somebody that i use to know", &[t(Title, "Somebody That I Used to Know")], &["Somebody That I Used to Know"]);
		// 18
		let simon = [Target::new(Artist, 0, "Simon & Garfunkel", &["Simon".into()])];
		ok("simon and garfunkel", &simon, &["Simon & Garfunkel"]);
		ok("simon", &simon, &["Simon & Garfunkel"]);
		// 19
		ok("pink", &[t(Artist, "P!nk")], &["P!nk"]);
		// 20
		ok("stromae papa outai", &[t(Artist, "Stromae"), t(Title, "Papaoutai")], &["Stromae", "Papaoutai"]);
		// 21, 22
		ok("7 nation army", &[t(Title, "Seven Nation Army")], &["Seven Nation Army"]);
		ok("mambo number 5", &[t(Title, "Mambo No. 5")], &["Mambo No. 5"]);
		// 23
		let the = [t(Artist, "The The")];
		ok("the the", &the, &["The The"]);
		ok("the", &the, &[]);
		// 24
		let aziza = [t(Title, "L'Aziza")];
		for g in ["l’aziza", "l'azizza", "laziza"] {
			ok(g, &aziza, &["L'Aziza"]);
		}
		// 25
		ok("u2 one", &[t(Artist, "U2"), t(Title, "One")], &["U2", "One"]);
		// 26
		let stay = [t(Title, "Stay"), t(Feat, "Justin Bieber")];
		ok("love baby stay girl night", &stay, &[]);
		ok("stay justin bieber", &stay, &["Stay", "Justin Bieber"]);
		// 27
		let temps = [t(Title, "Avec le temps")];
		ok("le temps des cerises", &temps, &[]);
		ok("avec le temps", &temps, &["Avec le temps"]);
		// 28
		ok("get lucky one more time around the world", &lucky, &[]);
		// 29
		ok("c est toxic", &[t(Title, "Toxic")], &["Toxic"]);
		// 30
		let r = matches("daft punk get lucky", &daft, &[0]);
		assert_eq!(r, GuessOutcome { found: vec![1], covered_already: vec![0] });
	}

	#[test]
	fn coverage_rule() {
		use Kind::*;
		let targets = [t(Artist, "Daft Punk"), t(Title, "Get Lucky")];
		// Two free words pass, three do not; stop words do not count.
		ok("get lucky de daft", &targets, &["Get Lucky"]);
		ok("get lucky one more", &targets, &["Get Lucky"]);
		ok("get lucky one more time", &targets, &[]);
		ok("the get lucky of the a", &targets, &["Get Lucky"]);
		// An item already found covers its words without being returned in `found`.
		let r = matches("daft punk one more get lucky", &targets, &[0]);
		assert_eq!(r, GuessOutcome { found: vec![1], covered_already: vec![0] });
		let r = matches("daft punk", &targets, &[0]);
		assert_eq!(r, GuessOutcome { found: vec![], covered_already: vec![0] });
		// A guess rejected by the coverage rule returns nothing at all.
		let r = matches("daft punk love baby girl night", &targets, &[0]);
		assert_eq!(r, GuessOutcome::default());
	}

	#[test]
	fn guess_limits() {
		assert_eq!(check_guess("  Get Lucky ", Lang::Fr).unwrap(), ["get", "lucky"]);
		assert_eq!(check_guess("  Get Lucky ", Lang::En).unwrap(), ["get", "lucky"], "same words in every language");
		assert!(check_guess("   ", Lang::Fr).is_err());
		assert!(check_guess("?!", Lang::Fr).is_err());
		assert_eq!(check_guess("?!", Lang::Fr).unwrap_err(), "Écris une réponse.");
		assert_eq!(check_guess("?!", Lang::En).unwrap_err(), "Write an answer.");
		assert_eq!(check_guess(&"a".repeat(81), Lang::Fr).unwrap_err(), "Réponse trop longue (80 caractères au plus).");
		assert_eq!(check_guess(&"a".repeat(81), Lang::En).unwrap_err(), "Answer too long (80 characters at most).");
		assert!(check_guess(&"a".repeat(80), Lang::Fr).is_ok());
		let eleven = "un deux trois quatre cinq six sept huit neuf dix onze";
		assert_eq!(check_guess(eleven, Lang::Fr).unwrap_err(), "Réponse trop longue (10 mots au plus).");
		assert_eq!(check_guess(eleven, Lang::En).unwrap_err(), "Answer too long (10 words at most).");
		assert!(check_guess("a b c d e f g h i j", Lang::Fr).is_ok());
		// `matches` also rejects guesses that are too long.
		let targets = [t(Kind::Title, "Get Lucky")];
		assert_eq!(matches("get lucky a a a a a a a a a", &targets, &[]), GuessOutcome::default());
		assert_eq!(matches("", &targets, &[]), GuessOutcome::default());
	}

	#[test]
	fn targets_of_answer() {
		let a = Answer {
			title: "Get Lucky".into(),
			artist: Some("Daft Punk".into()),
			artist_alt: vec![],
			feats: vec!["Pharrell Williams".into(), "Nile Rodgers".into()],
		};
		let ts = targets(&a);
		let kinds: Vec<(Kind, u8)> = ts.iter().map(|t| (t.kind, t.index)).collect();
		assert_eq!(kinds, [(Kind::Title, 0), (Kind::Artist, 0), (Kind::Feat, 0), (Kind::Feat, 1)]);
		assert_eq!(serde_json::to_string(&Kind::Feat).unwrap(), "\"feat\"");
		let r = matches("nile rodgers", &ts, &[]);
		assert_eq!(r.found, [3]);
	}
}
