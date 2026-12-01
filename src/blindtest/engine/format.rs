//! Formatting helpers for chat messages and views, and player name rules.

use super::*;

pub(super) fn random_hex(n: usize) -> String {
	use rand::RngExt;
	let mut rng = rand::rng();
	(0..n).map(|_| char::from_digit(rng.random_range(0..16), 16).unwrap()).collect()
}

/// Unix milliseconds of the instant `t`, given `wall` for `now`.
pub(super) fn wall_of(t: Instant, now: Instant, wall: u64) -> u64 {
	if t >= now {
		wall + t.duration_since(now).as_millis() as u64
	} else {
		wall.saturating_sub(now.duration_since(t).as_millis() as u64)
	}
}

/// "1 240" (French thousands separator).
pub(super) fn fmt_points(n: u32) -> String {
	let s = n.to_string();
	let mut out = String::new();
	for (i, c) in s.chars().enumerate() {
		if i > 0 && (s.len() - i).is_multiple_of(3) {
			out.push(' ');
		}
		out.push(c);
	}
	out
}

/// "2 minutes", "30 secondes", "1 min 30".
pub(super) fn fmt_wait(secs: u64) -> String {
	match secs {
		s if s < 60 => format!("{} secondes", s),
		60 => "1 minute".to_string(),
		s if s % 60 == 0 => format!("{} minutes", s / 60),
		s => format!("{} min {:02}", s / 60, s % 60),
	}
}

pub(super) fn kind_label(kind: Kind) -> &'static str {
	match kind {
		Kind::Title => "le titre",
		Kind::Artist => "l'artiste",
		Kind::Feat => "un featuring",
	}
}

pub(super) fn ordinal(rank: u32) -> String {
	if rank == 1 {
		"1er".to_string()
	} else {
		format!("{}e", rank)
	}
}

pub(super) fn base_points(kind: Kind, feats: usize) -> u32 {
	match kind {
		Kind::Title => score::TITLE_BASE,
		Kind::Artist => score::ARTIST_BASE,
		Kind::Feat => score::feat_base(feats),
	}
}

/// In-game nickname: 1 to 24 characters after collapsing spaces, no control characters, at
/// least one letter or digit.
pub fn clean_player_name(raw: &str, _l: Lang) -> Result<String, WebError> {
	let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
	let n = name.chars().count();
	if n == 0 || n > MAX_NAME_CHARS || name.chars().any(char::is_control) || !name.chars().any(char::is_alphanumeric) {
		return Err(WebError::new(
			StatusCode::BAD_REQUEST,
			"invalid",
			format!("Pseudo de jeu invalide : de 1 à {} caractères, avec au moins une lettre ou un chiffre.", MAX_NAME_CHARS),
		));
	}
	Ok(name)
}

pub(super) fn no_game(l: Lang) -> WebError {
	WebError::new(StatusCode::CONFLICT, "no_game", msg_no_game(l))
}

pub(super) fn name_taken(msg: &str) -> WebError {
	WebError::new(StatusCode::CONFLICT, "name_taken", msg)
}

/// Competition ranks (1, 1, 3) by score, and display order (score, titles, name).
pub(super) fn standings_order(players: &[Player]) -> Vec<(usize, u32)> {
	let mut idx: Vec<usize> = (0..players.len()).collect();
	idx.sort_by(|&a, &b| {
		let (pa, pb) = (&players[a], &players[b]);
		pb.score
			.cmp(&pa.score)
			.then(pb.found_titles.cmp(&pa.found_titles))
			.then_with(|| pa.name.to_lowercase().cmp(&pb.name.to_lowercase()))
	});
	let mut out = Vec::with_capacity(idx.len());
	let mut rank = 0;
	let mut prev: Option<u32> = None;
	for (pos, &i) in idx.iter().enumerate() {
		if prev != Some(players[i].score) {
			rank = pos as u32 + 1;
			prev = Some(players[i].score);
		}
		out.push((i, rank));
	}
	out
}
