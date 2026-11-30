//! Blind test scoring: base points that decrease over time, plus a rank bonus that depends on
//! the share of players beaten.

/// Base points for the title.
pub const TITLE_BASE: u32 = 100;
/// Base points for the main artist.
pub const ARTIST_BASE: u32 = 80;
/// Pool shared between the featured artists.
pub const FEATS_TOTAL: u32 = 80;
/// Minimum per featured artist.
const FEAT_MIN: u32 = 25;
/// Two players who find an item less than 150 ms apart share their rank.
pub const TIE_WINDOW_MS: u64 = 150;

/// Division rounded to the nearest integer (halves up), on non-negative integers.
fn div_round(num: u64, den: u64) -> u64 {
	(2 * num + den) / (2 * den)
}

/// Base points for a featured artist when the round has `k` of them: 80, 40, 27.
pub fn feat_base(k: usize) -> u32 {
	if k == 0 {
		return 0;
	}
	(div_round(FEATS_TOTAL as u64, k as u64) as u32).max(FEAT_MIN)
}

/// Points for the time elapsed since the excerpt started: 100 % at the start, 50 % at the end
/// of the round (and beyond).
pub fn time_points(base: u32, elapsed_ms: u64, round_ms: u64) -> u32 {
	if round_ms == 0 {
		return div_round(base as u64, 2) as u32;
	}
	let elapsed = elapsed_ms.min(round_ms);
	// base × (1 − t/2) with t = elapsed / round.
	div_round(base as u64 * (2 * round_ms - elapsed), 2 * round_ms) as u32
}

/// Bonus for the player ranked `rank` (1 = first) on an item, when `n` players are counted in
/// the round: base × ½ × (1 − 1/n) for the first, then a quadratic decrease with the share of
/// players beaten. Zero in a single-player game and beyond rank `n`.
pub fn rank_bonus(base: u32, rank: u32, n: u32) -> u32 {
	if n < 2 || rank == 0 || rank > n {
		return 0;
	}
	// base × (1 − 1/n) / 2 × ((n − r) / (n − 1))² = base × (n − r)² / (2 n (n − 1))
	let (n, beaten) = (n as u64, (n - rank) as u64);
	div_round(base as u64 * beaten * beaten, 2 * n * (n - 1)) as u32
}

/// Ranks (standard competition ranking: 1, 1, 3) from the arrival times, in the given order. A
/// player arriving less than `window_ms` after the first player of the current group shares
/// that group's rank.
pub fn ranks_with_ties(times_ms: &[u64], window_ms: u64) -> Vec<u32> {
	let mut order: Vec<usize> = (0..times_ms.len()).collect();
	order.sort_by_key(|&i| (times_ms[i], i));
	let mut ranks = vec![0; times_ms.len()];
	let mut group: Option<(u64, u32)> = None;
	for (pos, &i) in order.iter().enumerate() {
		let t = times_ms[i];
		let rank = match group {
			Some((start, rank)) if t - start < window_ms => rank,
			_ => {
				let rank = pos as u32 + 1;
				group = Some((t, rank));
				rank
			}
		};
		ranks[i] = rank;
	}
	ranks
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn feat_bases() {
		assert_eq!((feat_base(1), feat_base(2), feat_base(3)), (80, 40, 27));
		assert_eq!(feat_base(0), 0);
		assert_eq!(feat_base(5), 25);
	}

	#[test]
	fn time_decay() {
		assert_eq!(time_points(100, 0, 30_000), 100);
		assert_eq!(time_points(100, 15_000, 30_000), 75);
		assert_eq!(time_points(100, 30_000, 30_000), 50);
		assert_eq!(time_points(100, 90_000, 30_000), 50);
		assert_eq!(time_points(80, 0, 30_000), 80);
		assert_eq!(time_points(27, 30_000, 30_000), 14);
		assert_eq!(time_points(100, 6_000, 30_000), 90);
		assert_eq!(time_points(100, 9_000, 30_000), 85);
		assert_eq!(time_points(100, 20_000, 30_000), 67);
		assert_eq!(time_points(100, 0, 0), 50);
	}

	#[test]
	fn bonus_table() {
		let table: &[(u32, [&[u32]; 3])] = &[
			(1, [&[0], &[0], &[0]]),
			(2, [&[25, 0], &[20, 0], &[10, 0]]),
			(3, [&[33, 8, 0], &[27, 7, 0], &[13, 3, 0]]),
			(5, [&[40, 23, 10, 3, 0], &[32, 18, 8, 2, 0], &[16, 9, 4, 1, 0]]),
			(
				10,
				[&[45, 36, 27, 20, 14, 9, 5, 2, 1, 0], &[36, 28, 22, 16, 11, 7, 4, 2, 0, 0], &[18, 14, 11, 8, 6, 4, 2, 1, 0, 0]],
			),
			(
				20,
				[
					&[48, 43, 38, 34, 30, 26, 22, 19, 16, 13, 11, 8, 6, 5, 3, 2, 1, 1, 0, 0],
					&[38, 34, 30, 27, 24, 21, 18, 15, 13, 11, 9, 7, 5, 4, 3, 2, 1, 0, 0, 0],
					&[19, 17, 15, 13, 12, 10, 9, 8, 6, 5, 4, 3, 3, 2, 1, 1, 0, 0, 0, 0],
				],
			),
		];
		for (n, rows) in table {
			for (base, row) in [100, 80, 40].into_iter().zip(rows) {
				let got: Vec<u32> = (1..=*n).map(|r| rank_bonus(base, r, *n)).collect();
				assert_eq!(&got, row, "N = {}, base {}", n, base);
			}
		}
	}

	#[test]
	fn bonus_example() {
		// N = 4, 30 s round.
		assert_eq!(time_points(100, 6_000, 30_000) + rank_bonus(100, 1, 4), 128);
		assert_eq!(time_points(100, 9_000, 30_000) + rank_bonus(100, 2, 4), 102);
		assert_eq!(time_points(100, 20_000, 30_000) + rank_bonus(100, 3, 4), 71);
	}

	#[test]
	fn bonus_properties() {
		for base in [100, 80, 40, 27] {
			for n in 1..=50u32 {
				for r in 1..n {
					assert!(rank_bonus(base, r, n) >= rank_bonus(base, r + 1, n), "rank, N = {}", n);
				}
				assert!(rank_bonus(base, 1, n + 1) >= rank_bonus(base, 1, n), "increasing N");
				assert!(rank_bonus(base, 1, n) * 2 <= base, "at most half of the base");
				assert_eq!(rank_bonus(base, n + 1, n), 0);
				assert_eq!(rank_bonus(base, 0, n), 0);
			}
		}
	}

	#[test]
	fn ties() {
		assert_eq!(ranks_with_ties(&[1000, 1000, 2000], TIE_WINDOW_MS), [1, 1, 3]);
		assert_eq!(ranks_with_ties(&[0, 100, 200], TIE_WINDOW_MS), [1, 1, 3]);
		assert_eq!(ranks_with_ties(&[0, 150, 299, 300], TIE_WINDOW_MS), [1, 2, 2, 4]);
		assert_eq!(ranks_with_ties(&[500, 0, 1000], TIE_WINDOW_MS), [2, 1, 3]);
		assert!(ranks_with_ties(&[], TIE_WINDOW_MS).is_empty());
	}
}
