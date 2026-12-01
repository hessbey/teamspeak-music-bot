// Tests for the blind test hall of fame (components/stats/leaderboard.ts):
// node --test components/stats/leaderboard.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import type { LeaderEntry, LeaderGame, Leaderboard } from '../../lib/types';
import { messages } from './leaderboard.messages.ts';
import {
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
  soloNote,
  summary,
  whenText,
  winnerText,
} from './leaderboard.ts';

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
  assert.equal(plain(fmtPts('fr', 1240)), '1 240 pts');
  assert.equal(fmtPts('fr', 1), '1 pt');
  assert.equal(fmtPts('fr', 0), '0 pt');
  assert.equal(fmtAvg('fr', 124.56, 10), '124,6');
  assert.equal(fmtAvg('fr', 80, 30), '80');
  assert.equal(fmtAvg('fr', 0, 0), '—');
  assert.equal(fmtAvg('fr', Number.NaN, 3), '—');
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
  assert.equal(rankText('fr', r[0]), '1er ex æquo');
  assert.equal(rankText('fr', r[2]), '3e');
  assert.deepEqual(rankEntries([]), []);
});

test('games: total with the solo share apart', () => {
  assert.deepEqual(gamesCell('fr', entry({ games: 3, solo_games: 0 })), { total: '3', solo: null });
  assert.deepEqual(gamesCell('fr', entry({ games: 3, solo_games: 2 })), { total: '5', solo: 'dont 2 en solo' });
});

test('found elements spelled out', () => {
  assert.equal(plain(foundSpoken('fr', entry({ titles: 1, artists: 0, feats: 2 }))), '1 titre, 0 artiste, 2 featurings');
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
  assert.equal(emptyText('fr', 3650), "Aucune partie de blind test pour l'instant.");
  assert.equal(emptyText('fr', 30), 'Aucune partie de blind test sur cette période.');
});

test('card subtitle', () => {
  assert.equal(
    plain(summary('fr', board({ games: 12, entries: [entry({ name: 'Arthur', best_game: 1480 }), entry({ id: 'b', name: 'Merlin', best_game: 900 })] }))),
    '2 joueurs classés · 12 parties · record : 1 480 pts (Arthur)',
  );
  assert.equal(summary('fr', board({ games: 1, recent_games: [game({ solo: true })] })), '1\u00a0partie');
  assert.equal(summary('fr', board()), '');
});

test('a password session winner is shown under its translated name', () => {
  const owner = game({ winner: 'Administrateur' });
  assert.equal(plain(winnerText('fr', owner) ?? ''), 'Administrateur · 1 240 pts');
  assert.equal(plain(winnerText('en', owner) ?? ''), 'Administrator · 1,240 pts');
  const b = board({ games: 3, entries: [entry({ name: 'Administrateur', best_game: 900 })] });
  assert.match(summary('en', b), /\(Administrator\)/);
  assert.match(summary('fr', b), /\(Administrateur\)/);
  assertEnglish(summary('en', b));
});

test('last games: players, rounds, winner, playlists', () => {
  assert.equal(playersText('fr', game({ solo: true, players: 1 })), 'en solo');
  assert.equal(plain(playersText('fr', game({ players: 3 }))), '3 joueurs');
  assert.equal(plain(roundsText('fr', game())), '10 manches');
  assert.equal(plain(roundsText('fr', game({ aborted: true, played: 4 }))), 'arrêtée après 4 manches sur 10');
  assert.equal(plain(roundsText('fr', game({ aborted: true, played: 1 }))), 'arrêtée après 1 manche sur 10');
  assert.equal(plain(winnerText('fr', game()) ?? ''), 'Arthur · 1 240 pts');
  assert.equal(winnerText('fr', game({ winner: null })), null);
  assert.equal(noWinnerText('fr', game({ winner: null, winner_points: 0 })), 'Personne n’a marqué');
  assert.equal(noWinnerText('fr', game({ winner: null, winner_points: 0, players: 0 })), 'Sans vainqueur');
  assert.equal(playlistsText('fr', []), '—');
  assert.equal(playlistsText('fr', ['Années 80', 'Rap FR']), 'Années 80, Rap FR');
  assert.equal(playlistsText('fr', ['A', 'B', 'C']), 'A, B et 1 autre');
  assert.equal(playlistsText('fr', ['A', 'B', 'C', 'D']), 'A, B et 2 autres');
});

test("game dates relative to the bot's clock", () => {
  const now = new Date(2026, 10, 28, 22, 0).getTime() / 1000;
  const at = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m, d, h, min).getTime() / 1000;
  assert.equal(whenText('fr', at(2026, 10, 28, 21, 40), now), "aujourd'hui à 21:40");
  assert.equal(whenText('fr', at(2026, 10, 27, 23, 5), now), 'hier à 23:05');
  assert.equal(plain(whenText('fr', at(2026, 10, 12, 9, 3), now)), '12 nov. à 09:03');
  assert.equal(plain(whenText('fr', at(2025, 10, 12, 9, 3), now)), '12 nov. 2025');
  // Browser clock behind the bot's: never "demain".
  assert.equal(whenText('fr', now + 120, now), "aujourd'hui à 22:02");
  assert.equal(lastPlayedText('fr', entry({ last_played: at(2026, 10, 27, 20, 0) }), now), 'Dernière partie : hier à 20:00');
  assert.equal(lastPlayedText('fr', entry({ last_played: 0 }), now), '');
});

test('hall of fame in English', () => {
  assert.equal(fmtPts('en', 1240), '1,240 pts');
  assert.equal(fmtPts('en', 1), '1 pt');
  assert.equal(fmtPts('en', 0), '0 pts');
  assert.equal(fmtAvg('en', 124.56, 10), '124.6');
  assert.equal(emptyText('en', 3650), 'No blind test games yet.');
  const r = rankEntries([entry({ id: 'a' }), entry({ id: 'b' }), entry({ id: 'c', points: 1 })]);
  assert.equal(rankText('en', r[0]), '1st (tied)');
  assert.equal(rankText('en', r[2]), '3rd');
  assert.deepEqual(gamesCell('en', entry({ games: 3, solo_games: 2 })), { total: '5', solo: 'incl. 2 solo' });
  assert.equal(plain(foundSpoken('en', entry({ titles: 1, artists: 0, feats: 2 }))), '1 title, 0 artists, 2 featured artists');
  assert.equal(
    plain(summary('en', board({ games: 12, entries: [entry({ name: 'Arthur', best_game: 1480 }), entry({ id: 'b', name: 'Merlin', best_game: 900 })] }))),
    '2 ranked players · 12 games · record: 1,480 pts (Arthur)',
  );
  assert.equal(playersText('en', game({ solo: true, players: 1 })), 'solo');
  assert.equal(plain(roundsText('en', game({ aborted: true, played: 1 }))), 'stopped after 1 round of 10');
  assert.equal(noWinnerText('en', game({ winner: null, winner_points: 0 })), 'Nobody scored');
  assert.equal(playlistsText('en', ['A', 'B', 'C', 'D']), 'A, B and 2 more');
  const now = new Date(2026, 10, 28, 22, 0).getTime() / 1000;
  const at = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m, d, h, min).getTime() / 1000;
  assert.equal(plain(whenText('en', at(2026, 10, 28, 21, 40), now)), 'today at 9:40 PM');
  assert.equal(plain(whenText('en', at(2026, 10, 12, 9, 3), now)), 'Nov 12 at 9:03 AM');
  assert.equal(plain(whenText('en', at(2025, 10, 12, 9, 3), now)), 'Nov 12, 2025');
  assert.equal(plain(lastPlayedText('en', entry({ last_played: at(2026, 10, 27, 20, 0) }), now)), 'Last game: yesterday at 8:00 PM');
});

test('English hall of fame texts contain no French', () => {
  for (const s of walk(messages.en)) assertEnglish(s);
  for (const l of LANGS) assert.deepEqual(Object.keys(messages[l]).sort(), Object.keys(messages.en).sort());
  const b = board({
    games: 3,
    entries: [entry(), entry({ id: 'b', name: 'Merlin', solo_games: 1 })],
    recent_games: [game(), game({ aborted: true, played: 4, winner: null })],
  });
  const now = b.now;
  const out = [
    summary('en', b),
    soloNote('en'),
    ...rankEntries(b.entries).map((r) => rankText('en', r)),
    ...b.entries.flatMap((e) => [foundSpoken('en', e), lastPlayedText('en', e, now), gamesCell('en', e).solo ?? '']),
    ...b.recent_games.flatMap((g) => [playersText('en', g), roundsText('en', g), noWinnerText('en', g), whenText('en', g.t, now)]),
    playlistsText('en', ['a', 'b', 'c']),
  ];
  for (const s of out) assertEnglish(s);
});
