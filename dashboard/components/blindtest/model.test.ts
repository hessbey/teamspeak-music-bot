// Tests for the rules and texts of the Blind test page (components/blindtest/model.ts):
// node --test components/blindtest/model.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import type { BlindReveal, BlindStanding, PlaylistSummary } from '../../lib/types';
import { messages } from './messages.ts';
import {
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
  phaseLabel,
  plusPoints,
  pointsText,
  sortPlayers,
  startBody,
} from './model.ts';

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
  assert.equal(nameProblem('fr', 'Arthur'), null);
  assert.equal(nameProblem('fr', 'Émile'), null);
  assert.equal(nameProblem('fr', '42'), null);
  assert.match(nameProblem('fr', '   ') ?? '', /Choisis/);
  assert.match(nameProblem('fr', '***') ?? '', /lettre ou un chiffre/);
  assert.match(nameProblem('fr', 'a'.repeat(25)) ?? '', /24 caractères/);
  assert.equal(nameProblem('fr', 'é'.repeat(24)), null);
  assert.match(nameProblem('fr', 'Art\u0007hur') ?? '', /invisibles/);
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
  assert.equal(slotLabel('fr', 'title', 0), 'Titre');
  assert.equal(slotLabel('fr', 'artist', 0), 'Artiste');
  assert.equal(slotLabel('fr', 'feat', 0, 1), 'Featuring');
  assert.equal(slotLabel('fr', 'feat', 1, 2), 'Featuring 2');
  assert.equal(findersText('fr', 0, false), 'Personne pour l’instant');
  assert.equal(findersText('fr', 0, true), 'Personne n’a trouvé');
  assert.equal(findersText('fr', 1, true), 'Trouvé par 1 joueur');
  assert.equal(findersText('fr', 3, false), 'Trouvé par 3 joueurs');
  assert.equal(rankLabel('fr', 1), '1er');
  assert.equal(rankLabel('fr', 3), '3e');
  assert.equal(foundNotice('fr', { kind: 'title', index: 0, points: 128, rank: 1 }, 0), '+128 · Titre (1er)');
  assert.equal(foundNotice('fr', { kind: 'feat', index: 0, points: 40, rank: 2 }, 2), '+40 · Featuring 1 (2e)');
  assert.equal(fmtAnswerTime('fr', 6_200), '6,2 s');
  assert.equal(fmtAnswerTime('fr', 12_000), '12,0 s');
  assert.equal(fmtSecs('fr', 0), 'aucune');
  assert.equal(fmtSecs('fr', 30), '30 s');
  assert.equal(fmtSecs('fr', 120), '2 min');
  assert.equal(fmtSecs('fr', 90), '1 min 30 s');
});

test('tab and round titles', () => {
  assert.equal(pageTitle('fr', 'round', 3, 10), 'Blind test — manche 3/10');
  assert.equal(pageTitle('fr', 'lobby', 0, 10), "Blind test — salle d'attente");
  assert.equal(pageTitle('fr', 'idle', 0, null), 'Blind test');
  assert.equal(roundLabel('fr', { round: 3, settings: { rounds: 10 } }), 'Manche 3 / 10');
  assert.equal(roundLabel('fr', { round: 0, settings: { rounds: 10 } }), 'Avant la première manche');
});

test('guess refused without a call outside the round', () => {
  const slots = [{ found_by_me: true }, { found_by_me: false }];
  assert.equal(guessBlocked('fr', 'round', slots), null);
  assert.equal(guessBlocked('fr', 'countdown', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('fr', 'loading', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('fr', 'lobby', slots), 'Attends le début de la manche.');
  assert.equal(guessBlocked('fr', 'reveal', slots), 'La manche est terminée.');
  assert.match(guessBlocked('fr', 'round', [{ found_by_me: true }]) ?? '', /tout trouvé/);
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

test('a password session player is shown under its translated name', () => {
  const owner: BlindStanding[] = [{ ...STANDINGS[1], name: 'Administrateur' }];
  assert.equal(podiumEntries('en', owner)[0].title, 'Administrator');
  assert.equal(podiumEntries('fr', owner)[0].title, 'Administrateur');
});

test('final podium', () => {
  const p = podiumEntries('fr', STANDINGS);
  assert.deepEqual(
    p.map((e) => [e.title, e.plays, nbsp(e.caption), e.rank, e.detail]),
    [
      ['Arthur', 1240, '1 240 pts', 1, '7 titres'],
      ['Merlin', 980, '980 pts', 2, '5 titres'],
      ['Perceval', 610, '610 pts', 3, '1 titre'],
    ],
  );
  assert.equal(foundSummary('fr', STANDINGS[1]), '7 titres · 9 artistes · 2 featurings');
  assert.equal(foundSummary('fr', STANDINGS[2]), '1 titre · 4 artistes');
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

test('texts in English', () => {
  assert.match(nameProblem('en', '   ') ?? '', /Choose a game nickname/);
  assert.match(nameProblem('en', 'a'.repeat(25)) ?? '', /24 characters/);
  assert.equal(fmtSecs('en', 0), 'none');
  assert.equal(fmtSecs('en', 90), '1 min 30 s');
  assert.equal(phaseLabel('en', 'countdown'), 'Ready?');
  assert.equal(phaseLabel('fr', 'countdown'), 'Prêts ?');
  assert.equal(phaseLabel('fr', 'idle'), 'Blind test');
  assert.equal(pageTitle('en', 'round', 3, 10), 'Blind test — round 3/10');
  assert.equal(pageTitle('en', 'lobby', 0, 10), 'Blind test — lobby');
  assert.equal(slotLabel('en', 'feat', 1, 2), 'Featured artist 2');
  assert.equal(findersText('en', 1, true), 'Found by 1 player');
  assert.equal(findersText('en', 3, false), 'Found by 3 players');
  assert.equal(findersText('en', 0, false), 'Nobody yet');
  assert.equal(rankLabel('en', 1), '1st');
  assert.equal(rankLabel('en', 2), '2nd');
  assert.equal(rankLabel('en', 3), '3rd');
  assert.equal(rankLabel('en', 11), '11th');
  assert.equal(rankLabel('en', 22), '22nd');
  assert.equal(foundNotice('en', { kind: 'title', index: 0, points: 1280, rank: 1 }, 0), '+1,280 · Title (1st)');
  assert.equal(fmtAnswerTime('en', 6_200), '6.2 s');
  assert.equal(pointsText('en', 1240), '1,240 pts');
  assert.equal(nbsp(plusPoints('fr', 1240)), '+1 240');
  assert.equal(guessBlocked('en', 'countdown', []), 'Wait for the round to start.');
  assert.equal(roundLabel('en', { round: 3, settings: { rounds: 10 } }), 'Round 3 / 10');
  assert.equal(foundSummary('en', STANDINGS[2]), '1 title · 4 artists');
  assert.equal(foundSummary('en', { titles: 0, artists: 1, feats: 1 }), '0 titles · 1 artist · 1 featured artist');
  assert.deepEqual(
    podiumEntries('en', STANDINGS).map((e) => [e.caption, e.detail]),
    [
      ['1,240 pts', '7 titles'],
      ['980 pts', '5 titles'],
      ['610 pts', '1 title'],
    ],
  );
});

test('English blind test texts contain no French', () => {
  for (const s of walk(messages.en)) assertEnglish(s);
  for (const l of LANGS) assert.deepEqual(Object.keys(messages[l]).sort(), Object.keys(messages.en).sort());
  const phases = ['idle', 'lobby', 'loading', 'countdown', 'round', 'reveal', 'finished'] as const;
  const out = [
    ...phases.map((p) => phaseLabel('en', p)),
    ...phases.map((p) => pageTitle('en', p, 2, 10)),
    ...phases.map((p) => guessBlocked('en', p, [{ found_by_me: true }]) ?? ''),
    nameProblem('en', '') ?? '',
    nameProblem('en', '***') ?? '',
    nameProblem('en', 'Art\u0007hur') ?? '',
    fmtSecs('en', 0),
    findersText('en', 0, true),
    foundSummary('en', STANDINGS[1]),
    roundLabel('en', { round: 0, settings: null }),
  ];
  for (const s of out) assertEnglish(s);
});
