// Blind test hall of fame: ranks, texts of the cells and of the latest games.
// Pure functions with no runtime imports (tested by leaderboard.test.ts under Node).

import type { LeaderEntry, LeaderGame, Leaderboard } from '../../lib/types';

/** Anchor of the card: /stats#tableau-d-honneur leads straight to it. */
export const BOARD_ANCHOR = 'tableau-d-honneur';

/** Rows shown before "Voir les N joueurs". */
export const FIRST_ROWS = 10;

/** Recent games shown before "Voir les N parties". */
export const FIRST_GAMES = 5;

export const SOLO_NOTE = 'Seules les parties à deux joueurs ou plus comptent dans le classement.';

/** No-break space before "pts" and between a number and its unit. */
const NBSP = ' ';

const num = (n: number) => n.toLocaleString('fr-FR');

/** Like plural() in lib/format.ts, with a no-break space (this module keeps no runtime imports). */
function plural(n: number, one: string, many: string): string {
  return `${num(n)}${NBSP}${n > 1 ? many : one}`;
}

/** "1 240 pts", "1 pt". */
export function fmtPts(n: number): string {
  return `${num(n)}${NBSP}${Math.abs(n) > 1 ? 'pts' : 'pt'}`;
}

/** Average per round: at most one decimal ("124,5"), "—" with no round played. */
export function fmtAvg(avg: number, rounds: number): string {
  if (rounds <= 0 || !Number.isFinite(avg)) return '—';
  return avg.toLocaleString('fr-FR', { maximumFractionDigits: 1 });
}

/** Nothing to show for the period: no ranked player, no game (not even solo). */
export function isEmpty(board: Leaderboard): boolean {
  return board.entries.length === 0 && board.recent_games.length === 0;
}

/** Empty state text depending on the period. */
export function emptyText(days: number): string {
  return days >= 3650 ? "Aucune partie de blind test pour l'instant." : 'Aucune partie de blind test sur cette période.';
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

/** Rank read to screen readers: "1er", "2e", "3e ex æquo". */
export function rankText(r: RankedEntry): string {
  return `${r.rank === 1 ? '1er' : `${r.rank}e`}${r.tied ? ' ex æquo' : ''}`;
}

/** "Parties" cell: all games, with the share played alone shown separately (unranked). */
export function gamesCell(e: LeaderEntry): { total: string; solo: string | null } {
  return {
    total: num(e.games + e.solo_games),
    solo: e.solo_games > 0 ? `dont ${num(e.solo_games)} en solo` : null,
  };
}

/** Number of items found, spelled out: "7 titres, 9 artistes, 2 featurings". */
export function foundSpoken(e: LeaderEntry): string {
  return [plural(e.titles, 'titre', 'titres'), plural(e.artists, 'artiste', 'artistes'), plural(e.feats, 'featuring', 'featurings')].join(
    ', ',
  );
}

/** Best single-game score over the period and who holds it (first in leaderboard order). */
export function record(entries: LeaderEntry[]): { name: string; points: number } | null {
  let best: LeaderEntry | null = null;
  for (const e of entries) if (e.best_game > 0 && (!best || e.best_game > best.best_game)) best = e;
  return best ? { name: best.name, points: best.best_game } : null;
}

/** Card subtitle: "4 joueurs classés · 12 parties · record : 1 480 pts (Arthur)"
 *  (without the ranked players if there are none: the card already says so in full). */
export function summary(board: Leaderboard): string {
  const parts: string[] = [];
  if (board.entries.length) parts.push(plural(board.entries.length, 'joueur classé', 'joueurs classés'));
  if (board.games > 0) parts.push(plural(board.games, 'partie', 'parties'));
  const best = record(board.entries);
  if (best) parts.push(`record : ${fmtPts(best.points)} (${best.name})`);
  return parts.join(' · ');
}

/** Playlists of a game, truncated beyond `max`: "Années 80, Rap FR et 2 autres". */
export function playlistsText(list: string[], max = 2): string {
  if (list.length === 0) return '—';
  if (list.length <= max) return list.join(', ');
  const rest = list.length - max;
  return `${list.slice(0, max).join(', ')} et ${rest} ${rest > 1 ? 'autres' : 'autre'}`;
}

/** Players of a game: "en solo" or "3 joueurs". */
export function playersText(g: LeaderGame): string {
  return g.solo ? 'en solo' : plural(g.players, 'joueur', 'joueurs');
}

/** Rounds of a game: "10 manches", "arrêtée après 4 manches sur 10". */
export function roundsText(g: LeaderGame): string {
  if (g.aborted) return `arrêtée après ${plural(g.played, 'manche', 'manches')} sur ${num(g.rounds)}`;
  return plural(g.played, 'manche', 'manches');
}

/** Winner of a game: "Arthur · 1 240 pts", or null if there is none. */
export function winnerText(g: LeaderGame): string | null {
  return g.winner ? `${g.winner} · ${fmtPts(g.winner_points)}` : null;
}

/** "Vainqueur" column for a game without a winner: nobody scored a single point (the bot then
 *  names no winner), or nobody played. */
export function noWinnerText(g: LeaderGame): string {
  return g.players > 0 ? 'Personne n’a marqué' : 'Sans vainqueur';
}

const timeFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });
const dayFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });
const yearFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' });

function dayStart(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/**
 * Date of a game relative to the bot's clock (`now`, Unix s): "aujourd'hui à 21:40",
 * "hier à 21:40", "12 nov. à 21:40", "12 nov. 2025" for another year.
 */
export function whenText(t: number, now: number): string {
  const d = new Date(t * 1000);
  const n = new Date(now * 1000);
  const days = Math.round((dayStart(n) - dayStart(d)) / 86_400_000);
  const at = timeFmt.format(d);
  if (days <= 0) return `aujourd'hui à ${at}`;
  if (days === 1) return `hier à ${at}`;
  if (d.getFullYear() !== n.getFullYear()) return yearFmt.format(d);
  return `${dayFmt.format(d)} à ${at}`;
}

/** A player's last game, as a tooltip: "Dernière partie : hier à 21:40". */
export function lastPlayedText(e: LeaderEntry, now: number): string {
  return e.last_played > 0 ? `Dernière partie : ${whenText(e.last_played, now)}` : '';
}
