// Blind test hall of fame: ranks, texts of the cells and of the latest games, in the viewer's
// language. Pure module (tested by leaderboard.test.ts under Node): runtime imports keep their
// `.ts` extension.

import type { Lang } from '../../lib/i18n/core.ts';
import { fmtNumber, isPlural } from '../../lib/i18n/format.ts';
import type { LeaderEntry, LeaderGame, Leaderboard } from '../../lib/types';
import { dayAt, fmtDay, ordinal, shownName, TIME_OPTS, TODAY_AT } from './locale.ts';
import { messages } from './leaderboard.messages.ts';

/** Anchor of the card: /stats#tableau-d-honneur leads straight to it (kept in both languages:
 *  links to it may exist). */
export const BOARD_ANCHOR = 'tableau-d-honneur';

/** Rows shown before "Voir les N joueurs". */
export const FIRST_ROWS = 10;

/** Recent games shown before "Voir les N parties". */
export const FIRST_GAMES = 5;

/** Note on solo games, in the language. */
export function soloNote(lang: Lang): string {
  return messages[lang].soloNote;
}

/** No-break space before "pts" and between a number and its unit. */
const NBSP = '\u00a0';

/** Like plural() in lib/i18n/format.ts, with a no-break space. */
function count(lang: Lang, n: number, [one, many]: string[]): string {
  return `${fmtNumber(lang, n)}${NBSP}${isPlural(lang, n) ? many : one}`;
}

/** "1 240 pts", "1 pt" (fr); "1,240 pts", "1 pt" (en). */
export function fmtPts(lang: Lang, n: number): string {
  return `${fmtNumber(lang, n)}${NBSP}${messages[lang].pts(n)}`;
}

/** Average per round: at most one decimal ("124,5" / "124.5"), "—" with no round played. */
export function fmtAvg(lang: Lang, avg: number, rounds: number): string {
  if (rounds <= 0 || !Number.isFinite(avg)) return '—';
  return fmtNumber(lang, avg, { maximumFractionDigits: 1 });
}

/** Nothing to show for the period: no ranked player, no game (not even solo). */
export function isEmpty(board: Leaderboard): boolean {
  return board.entries.length === 0 && board.recent_games.length === 0;
}

/** Empty state text depending on the period. */
export function emptyText(lang: Lang, days: number): string {
  return days >= 3650 ? messages[lang].emptyEver : messages[lang].emptyPeriod;
}

export interface RankedEntry {
  entry: LeaderEntry;
  /** Displayed rank, ties included (1, 1, 3). */
  rank: number;
  /** Shares its rank with another player. */
  tied: boolean;
}

const sameScore = (a: LeaderEntry, b: LeaderEntry) => a.points === b.points && a.wins === b.wins && a.avg_round === b.avg_round;

/**
 * Leaderboard ranks, in the bot's order (points, then wins, then average per round): two
 * players equal on all three criteria share their rank (standard competition ranking).
 */
export function rankEntries(entries: LeaderEntry[]): RankedEntry[] {
  const out: RankedEntry[] = [];
  entries.forEach((entry, i) => {
    const prev = out[i - 1];
    const rank = prev && sameScore(prev.entry, entry) ? prev.rank : i + 1;
    if (prev && prev.rank === rank) prev.tied = true;
    out.push({ entry, rank, tied: !!prev && prev.rank === rank });
  });
  return out;
}

/** Rank read to screen readers: "1er", "2e", "3e ex æquo" (fr); "1st", "3rd (tied)" (en). */
export function rankText(lang: Lang, r: RankedEntry): string {
  const rank = ordinal(lang, r.rank);
  return r.tied ? messages[lang].tied(rank) : rank;
}

/** "Parties" cell: all games, with the share played alone shown separately (unranked). */
export function gamesCell(lang: Lang, e: LeaderEntry): { total: string; solo: string | null } {
  return {
    total: fmtNumber(lang, e.games + e.solo_games),
    solo: e.solo_games > 0 ? messages[lang].soloShare(fmtNumber(lang, e.solo_games)) : null,
  };
}

/** Number of items found, spelled out: "7 titres, 9 artistes, 2 featurings". */
export function foundSpoken(lang: Lang, e: LeaderEntry): string {
  const t = messages[lang];
  return [count(lang, e.titles, t.titles), count(lang, e.artists, t.artists), count(lang, e.feats, t.feats)].join(', ');
}

/** Best single-game score over the period and who holds it (first in leaderboard order). */
export function record(entries: LeaderEntry[]): { name: string; points: number } | null {
  let best: LeaderEntry | null = null;
  for (const e of entries) if (e.best_game > 0 && (!best || e.best_game > best.best_game)) best = e;
  return best ? { name: best.name, points: best.best_game } : null;
}

/** Card subtitle: "4 joueurs classés · 12 parties · record : 1 480 pts (Arthur)"
 *  (without the ranked players if there are none: the card already says so in full). */
export function summary(lang: Lang, board: Leaderboard): string {
  const t = messages[lang];
  const parts: string[] = [];
  if (board.entries.length) parts.push(count(lang, board.entries.length, t.rankedPlayers));
  if (board.games > 0) parts.push(count(lang, board.games, t.games));
  const best = record(board.entries);
  if (best) parts.push(t.record(fmtPts(lang, best.points), shownName(lang, best.name)));
  return parts.join(' · ');
}

/** Playlists of a game, truncated beyond `max`: "Années 80, Rap FR et 2 autres". */
export function playlistsText(lang: Lang, list: string[], max = 2): string {
  if (list.length === 0) return '—';
  if (list.length <= max) return list.join(', ');
  return messages[lang].andMore(list.slice(0, max).join(', '), list.length - max);
}

/** Players of a game: "en solo" or "3 joueurs". */
export function playersText(lang: Lang, g: LeaderGame): string {
  return g.solo ? messages[lang].solo : count(lang, g.players, messages[lang].players);
}

/** Rounds of a game: "10 manches", "arrêtée après 4 manches sur 10". */
export function roundsText(lang: Lang, g: LeaderGame): string {
  const t = messages[lang];
  if (g.aborted) return t.stopped(count(lang, g.played, t.rounds), fmtNumber(lang, g.rounds));
  return count(lang, g.played, t.rounds);
}

/** Winner of a game: "Arthur · 1 240 pts", or null if there is none. */
export function winnerText(lang: Lang, g: LeaderGame): string | null {
  return g.winner ? `${shownName(lang, g.winner)} · ${fmtPts(lang, g.winner_points)}` : null;
}

/** "Vainqueur" column for a game without a winner: nobody scored a single point (the bot then
 *  names no winner), or nobody played. */
export function noWinnerText(lang: Lang, g: LeaderGame): string {
  return g.players > 0 ? messages[lang].nobodyScored : messages[lang].noWinner;
}

function dayStart(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/**
 * Date of a game relative to the bot's clock (`now`, Unix s): "aujourd'hui à 21:40",
 * "hier à 21:40", "12 nov. à 21:40", "12 nov. 2025" for another year (fr); "today at 9:40 PM",
 * "Nov 12 at 9:40 PM", "Nov 12, 2025" (en).
 */
export function whenText(lang: Lang, t: number, now: number): string {
  const d = new Date(t * 1000);
  const n = new Date(now * 1000);
  const days = Math.round((dayStart(n) - dayStart(d)) / 86_400_000);
  const at = fmtDay(lang, d, TIME_OPTS[lang]);
  if (days <= 0) return TODAY_AT[lang].today(at);
  if (days === 1) return TODAY_AT[lang].yesterday(at);
  if (d.getFullYear() !== n.getFullYear()) return fmtDay(lang, d, { day: 'numeric', month: 'short', year: 'numeric' });
  return dayAt(lang, d);
}

/** A player's last game, as a tooltip: "Dernière partie : hier à 21:40". */
export function lastPlayedText(lang: Lang, e: LeaderEntry, now: number): string {
  return e.last_played > 0 ? messages[lang].lastGame(whenText(lang, e.last_played, now)) : '';
}
