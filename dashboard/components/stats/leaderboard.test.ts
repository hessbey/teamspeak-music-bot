// Tests for the blind test hall of fame (components/stats/leaderboard.ts):
// node --test components/stats/leaderboard.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { LeaderEntry, LeaderGame, Leaderboard } from '../../lib/types';

// Load the source file directly: Node runs it with the types stripped.
const lb: typeof import('./leaderboard') = await import('./leaderboard' + '.ts');
const {
  emptyText,
  fmtAvg,
  fmtPts,
  foundSpoken,
  gamesCell,
  isEmpty,
  lastPlayedText,
  noWinnerText,
  playersText,
  playlistsText,
  rankEntries,
  rankText,
  record,
  roundsText,
  summary,
  whenText,
  winnerText,
} = lb;

/** Spaces in French numbers (no-break or narrow no-break) replaced by a plain space. */
const plain = (s: string) => s.replace(/[  ]/g, ' ');

function entry(over: Partial<LeaderEntry> = {}): LeaderEntry {
  return {
    id: 'a1b2c3d4e5f6',
    name: 'Arthur',
    games: 3,
    solo_games: 0,
    wins: 1,
    podiums: 3,
    points: 2400,
    rounds: 30,
    titles: 12,
    artists: 20,
    feats: 2,
    best_game: 1240,
    avg_round: 80,
    last_played: 1_764_350_000,
    ...over,
  };
}

function game(over: Partial<LeaderGame> = {}): LeaderGame {
  return {
    t: 1_764_350_000,
    rounds: 10,
    played: 10,
    players: 3,
    solo: false,
    winner: 'Arthur',
    winner_points: 1240,
    playlists: ['Années 80'],
    aborted: false,
    ...over,
  };
}

function board(over: Partial<Leaderboard> = {}): Leaderboard {
  return { now: 1_764_400_000, days: 3650, games: 0, entries: [], recent_games: [], ...over };
}

test('points and average in French', () => {
  assert.equal(plain(fmtPts(1240)), '1 240 pts');
  assert.equal(fmtPts(1), '1 pt');
  assert.equal(fmtPts(0), '0 pt');
  assert.equal(fmtAvg(124.56, 10), '124,6');
  assert.equal(fmtAvg(80, 30), '80');
  assert.equal(fmtAvg(0, 0), '—');
  assert.equal(fmtAvg(Number.NaN, 3), '—');
});

test('ranks: bot order kept, ties on points, wins and average', () => {
  const a = entry({ id: 'a', points: 900, wins: 2, avg_round: 90 });
  const b = entry({ id: 'b', points: 900, wins: 2, avg_round: 90 });
  const c = entry({ id: 'c', points: 900, wins: 1, avg_round: 90 });
  const d = entry({ id: 'd', points: 500, wins: 0, avg_round: 50 });
  const r = rankEntries([a, b, c, d]);
  assert.deepEqual(
    r.map((x) => [x.entry.id, x.rank, x.tied]),
    [
      ['a', 1, true],
      ['b', 1, true],
      ['c', 3, false],
      ['d', 4, false],
    ],
  );
  assert.equal(rankText(r[0]), '1er ex æquo');
  assert.equal(rankText(r[2]), '3e');
  assert.deepEqual(rankEntries([]), []);
});

test('games: total with the solo share apart', () => {
  assert.deepEqual(gamesCell(entry({ games: 3, solo_games: 0 })), { total: '3', solo: null });
  assert.deepEqual(gamesCell(entry({ games: 3, solo_games: 2 })), { total: '5', solo: 'dont 2 en solo' });
});

test('found elements spelled out', () => {
  assert.equal(plain(foundSpoken(entry({ titles: 1, artists: 0, feats: 2 }))), '1 titre, 0 artiste, 2 featurings');
});

test('record of the period: the highest, the first in the ranking on a tie', () => {
  assert.equal(record([]), null);
  assert.equal(record([entry({ best_game: 0 })]), null);
  const best = record([entry({ name: 'Merlin', best_game: 900 }), entry({ name: 'Arthur', best_game: 1240 }), entry({ name: 'Perceval', best_game: 1240 })]);
  assert.deepEqual(best, { name: 'Arthur', points: 1240 });
});

test('empty: no player and no game, text depends on the period', () => {
  assert.equal(isEmpty(board()), true);
  assert.equal(isEmpty(board({ recent_games: [game({ solo: true, players: 1 })] })), false);
  assert.equal(isEmpty(board({ entries: [entry()] })), false);
  assert.equal(emptyText(3650), "Aucune partie de blind test pour l'instant.");
  assert.equal(emptyText(30), 'Aucune partie de blind test sur cette période.');
});

test('card subtitle', () => {
  assert.equal(
    plain(summary(board({ games: 12, entries: [entry({ name: 'Arthur', best_game: 1480 }), entry({ id: 'b', name: 'Merlin', best_game: 900 })] }))),
    '2 joueurs classés · 12 parties · record : 1 480 pts (Arthur)',
  );
  assert.equal(summary(board({ games: 1, recent_games: [game({ solo: true })] })), '1\u00a0partie');
  assert.equal(summary(board()), '');
});

test('last games: players, rounds, winner, playlists', () => {
  assert.equal(playersText(game({ solo: true, players: 1 })), 'en solo');
  assert.equal(plain(playersText(game({ players: 3 }))), '3 joueurs');
  assert.equal(plain(roundsText(game())), '10 manches');
  assert.equal(plain(roundsText(game({ aborted: true, played: 4 }))), 'arrêtée après 4 manches sur 10');
  assert.equal(plain(roundsText(game({ aborted: true, played: 1 }))), 'arrêtée après 1 manche sur 10');
  assert.equal(plain(winnerText(game()) ?? ''), 'Arthur · 1 240 pts');
  assert.equal(winnerText(game({ winner: null })), null);
  assert.equal(noWinnerText(game({ winner: null, winner_points: 0 })), 'Personne n’a marqué');
  assert.equal(noWinnerText(game({ winner: null, winner_points: 0, players: 0 })), 'Sans vainqueur');
  assert.equal(playlistsText([]), '—');
  assert.equal(playlistsText(['Années 80', 'Rap FR']), 'Années 80, Rap FR');
  assert.equal(playlistsText(['A', 'B', 'C']), 'A, B et 1 autre');
  assert.equal(playlistsText(['A', 'B', 'C', 'D']), 'A, B et 2 autres');
});

test("game dates relative to the bot's clock", () => {
  const now = new Date(2026, 10, 28, 22, 0).getTime() / 1000;
  const at = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m, d, h, min).getTime() / 1000;
  assert.equal(whenText(at(2026, 10, 28, 21, 40), now), "aujourd'hui à 21:40");
  assert.equal(whenText(at(2026, 10, 27, 23, 5), now), 'hier à 23:05');
  assert.equal(plain(whenText(at(2026, 10, 12, 9, 3), now)), '12 nov. à 09:03');
  assert.equal(plain(whenText(at(2025, 10, 12, 9, 3), now)), '12 nov. 2025');
  // Browser clock behind the bot's: never "demain".
  assert.equal(whenText(now + 120, now), "aujourd'hui à 22:02");
  assert.equal(lastPlayedText(entry({ last_played: at(2026, 10, 27, 20, 0) }), now), 'Dernière partie : hier à 20:00');
  assert.equal(lastPlayedText(entry({ last_played: 0 }), now), '');
});
