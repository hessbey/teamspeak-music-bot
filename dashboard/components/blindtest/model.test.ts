// Tests for the rules and texts of the Blind test page (components/blindtest/model.ts):
// node --test components/blindtest/model.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { BlindReveal, BlindStanding, PlaylistSummary } from '../../lib/types';

// Load the source file directly: Node runs it with the types stripped.
const model: typeof import('./model') = await import('./model' + '.ts');
const {
  DEFAULT_PREFS,
  SKIP_MARGIN_MS,
  bestFinder,
  clampSetting,
  compactName,
  featLine,
  findersText,
  fmtAnswerTime,
  fmtSecs,
  foundNotice,
  foundSummary,
  guessBlocked,
  nameProblem,
  needsMetaUpdate,
  pageTitle,
  podiumEntries,
  rankLabel,
  readPrefs,
  revealHeadline,
  roundLabel,
  selectedCount,
  skipTooLate,
  skipWait,
  slotLabel,
  sortPlayers,
  startBody,
} = model;

/** Narrow no-break space that fr-FR puts between thousands. */
const nbsp = (s: string) => s.replace(/[  ]/g, ' ');

test('clamped settings and default values', () => {
  assert.equal(clampSetting('rounds', 2), 3);
  assert.equal(clampSetting('rounds', 31), 30);
  assert.equal(clampSetting('rounds', '12'), 12);
  assert.equal(clampSetting('rounds', ''), 10);
  assert.equal(clampSetting('round_secs', 9.6), 10);
  assert.equal(clampSetting('reveal_secs', 'abc'), 5);
  assert.equal(clampSetting('lobby_secs', 0), 0);
  assert.equal(clampSetting('lobby_secs', 999), 300);
  assert.equal(DEFAULT_PREFS.lobby_secs, 120);
});

test('settings read back from the browser', () => {
  assert.deepEqual(readPrefs(null), DEFAULT_PREFS);
  assert.deepEqual(readPrefs('pas du json'), DEFAULT_PREFS);
  assert.deepEqual(readPrefs('[1,2]'), DEFAULT_PREFS);
  const p = readPrefs(JSON.stringify({ rounds: 50, round_secs: 20, playlists: ['0123456789ab', 'mauvais', '0123456789ab', 3] }));
  assert.equal(p.rounds, 30);
  assert.equal(p.round_secs, 20);
  assert.deepEqual(p.playlists, ['0123456789ab']);
  const many = Array.from({ length: 25 }, (_, i) => i.toString(16).padStart(12, '0'));
  assert.equal(readPrefs(JSON.stringify({ playlists: many })).playlists.length, 20);
});

test('game nickname', () => {
  assert.equal(compactName('  Arthur   Pendragon '), 'Arthur Pendragon');
  assert.equal(nameProblem('Arthur'), null);
  assert.equal(nameProblem('Émile'), null);
  assert.equal(nameProblem('42'), null);
  assert.match(nameProblem('   ') ?? '', /Choisis/);
  assert.match(nameProblem('***') ?? '', /lettre ou un chiffre/);
  assert.match(nameProblem('a'.repeat(25)) ?? '', /24 caractères/);
  assert.equal(nameProblem('é'.repeat(24)), null);
  assert.match(nameProblem('Art\u0007hur') ?? '', /invisibles/);
});

test('start request body', () => {
  const body = startBody({ rounds: 99, round_secs: 30, reveal_secs: 5, lobby_secs: 0, playlists: ['0123456789ab'] }, '  Merlin  ');
  assert.deepEqual(body, { playlists: ['0123456789ab'], rounds: 30, round_secs: 30, reveal_secs: 5, lobby_secs: 0, name: 'Merlin' });
});

const LIB: Pick<PlaylistSummary, 'id' | 'count' | 'source' | 'with_meta' | 'source_url'>[] = [
  { id: 'a', count: 40, source: 'spotify', with_meta: 0, source_url: 'https://open.spotify.com/playlist/x' },
  { id: 'b', count: 12, source: 'youtube', with_meta: 0, source_url: 'https://www.youtube.com/playlist?list=y' },
  { id: 'c', count: 7, source: 'apple', with_meta: 7, source_url: 'https://music.apple.com/z' },
  { id: 'd', count: 5, source: 'spotify', with_meta: 0, source_url: '' },
];

test('kept tracks and update hint', () => {
  assert.equal(selectedCount(LIB, ['a', 'c']), 47);
  assert.equal(selectedCount(LIB, []), 0);
  // Spotify without metadata, with a link: advice. YouTube, already up to date, or no link: none.
  assert.deepEqual(needsMetaUpdate(LIB, ['a', 'b', 'c', 'd']).map((p) => p.id), ['a']);
});

test('labels of the elements and ranks', () => {
  assert.equal(slotLabel('title', 0), 'Titre');
  assert.equal(slotLabel('artist', 0), 'Artiste');
  assert.equal(slotLabel('feat', 0, 1), 'Featuring');
  assert.equal(slotLabel('feat', 1, 2), 'Featuring 2');
  assert.equal(findersText(0, false), 'Personne pour l’instant');
  assert.equal(findersText(0, true), 'Personne n’a trouvé');
  assert.equal(findersText(1, true), 'Trouvé par 1 joueur');
  assert.equal(findersText(3, false), 'Trouvé par 3 joueurs');
  assert.equal(rankLabel(1), '1er');
  assert.equal(rankLabel(3), '3e');
  assert.equal(foundNotice({ kind: 'title', index: 0, points: 128, rank: 1 }, 0), '+128 · Titre (1er)');
  assert.equal(foundNotice({ kind: 'feat', index: 0, points: 40, rank: 2 }, 2), '+40 · Featuring 1 (2e)');
  assert.equal(fmtAnswerTime(6_200), '6,2 s');
  assert.equal(fmtAnswerTime(12_000), '12,0 s');
  assert.equal(fmtSecs(0), 'aucune');
  assert.equal(fmtSecs(30), '30 s');
  assert.equal(fmtSecs(120), '2 min');
  assert.equal(fmtSecs(90), '1 min 30 s');
});

test('tab and round titles', () => {
  assert.equal(pageTitle('round', 3, 10), 'Blind test — manche 3/10');
  assert.equal(pageTitle('lobby', 0, 10), "Blind test — salle d'attente");
  assert.equal(pageTitle('idle', 0, null), 'Blind test');
  assert.equal(roundLabel({ round: 3, settings: { rounds: 10 } }), 'Manche 3 / 10');
  assert.equal(roundLabel({ round: 0, settings: { rounds: 10 } }), 'Avant la première manche');
});

test('guess refused without a call outside the round', () => {
  const slots = [{ found_by_me: true }, { found_by_me: false }];
  assert.equal(guessBlocked('round', slots), null);
  assert.equal(guessBlocked('countdown', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('loading', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('lobby', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('reveal', slots), 'La manche est terminée.');
  assert.match(guessBlocked('round', [{ found_by_me: true }]) ?? '', /tout trouvé/);
});

test('live ranking', () => {
  const players = [
    { id: '1', rank: 2, score: 300, name: 'Merlin' },
    { id: '2', rank: 1, score: 500, name: 'Arthur' },
    { id: '3', rank: 2, score: 300, name: 'Lancelot' },
  ];
  assert.deepEqual(sortPlayers(players).map((p) => p.id), ['2', '3', '1']);
});

const STANDINGS: BlindStanding[] = [
  { id: 'm', name: 'Merlin', score: 980, rank: 2, titles: 5, artists: 8, feats: 1, rounds_played: 8, is_me: false },
  { id: 'a', name: 'Arthur', score: 1240, rank: 1, titles: 7, artists: 9, feats: 2, rounds_played: 10, is_me: true },
  { id: 'p', name: 'Perceval', score: 610, rank: 3, titles: 1, artists: 4, feats: 0, rounds_played: 10, is_me: false },
  { id: 'k', name: 'Karadoc', score: 10, rank: 4, titles: 0, artists: 1, feats: 0, rounds_played: 2, is_me: false },
];

test('final podium', () => {
  const p = podiumEntries(STANDINGS);
  assert.deepEqual(
    p.map((e) => [e.title, e.plays, nbsp(e.caption), e.rank, e.detail]),
    [
      ['Arthur', 1240, '1 240 pts', 1, '7 titres'],
      ['Merlin', 980, '980 pts', 2, '5 titres'],
      ['Perceval', 610, '610 pts', 3, '1 titre'],
    ],
  );
  assert.equal(foundSummary(STANDINGS[1]), '7 titres · 9 artistes · 2 featurings');
  assert.equal(foundSummary(STANDINGS[2]), '1 titre · 4 artistes');
});

test('round summary', () => {
  const r: Pick<BlindReveal, 'finds' | 'title' | 'artist'> = {
    title: 'Get Lucky',
    artist: 'Daft Punk',
    finds: [
      { player_id: 'm', name: 'Merlin', kind: 'title', index: 0, points: 100, rank: 1, ms: 3_000 },
      { player_id: 'a', name: 'Arthur', kind: 'title', index: 0, points: 80, rank: 2, ms: 5_000 },
      { player_id: 'a', name: 'Arthur', kind: 'artist', index: 0, points: 60, rank: 1, ms: 6_000 },
    ],
  };
  assert.deepEqual(bestFinder(r), { name: 'Arthur', points: 140 });
  assert.equal(bestFinder({ finds: [] }), null);
  // Tie on points: the first to answer wins.
  assert.deepEqual(
    bestFinder({ finds: [r.finds[1], { ...r.finds[0], points: 80 }] }),
    { name: 'Arthur', points: 80 },
  );
  assert.equal(revealHeadline(r), 'Daft Punk — Get Lucky');
  assert.equal(revealHeadline({ title: 'Inconnu', artist: null }), 'Inconnu');
  assert.equal(featLine(['Pharrell Williams', 'Nile Rodgers']), 'feat. Pharrell Williams, Nile Rodgers');
  assert.equal(featLine([]), null);
});

test('wait before "Passer"', () => {
  assert.equal(skipWait(null, 5_000), 0);
  assert.equal(skipWait(8_000, 5_000), 3_000);
  assert.equal(skipWait(4_000, 5_000), 0);
});

test('"Passer" closed at the end of the displayed phase', () => {
  assert.equal(skipTooLate(null, 5_000), false);
  assert.equal(skipTooLate(10_000, 5_000), false);
  assert.equal(skipTooLate(10_000, 10_000 - SKIP_MARGIN_MS - 1), false);
  assert.equal(skipTooLate(10_000, 10_000 - SKIP_MARGIN_MS), true);
  assert.equal(skipTooLate(10_000, 12_000), true);
});
