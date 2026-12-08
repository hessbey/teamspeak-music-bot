// Tests for the texts of the Statistics page in both languages (compute.ts, locale.ts,
// members.ts, sources.ts and their catalogues): node --test components/stats/stats.test.ts
// (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS, type Catalog } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import type { StatsView, UserStats } from '../../lib/types';
import { buildSeries, compact, fmtListen, fmtPct, nb, partialLabel } from './compute.ts';
import { dayAt, hourLabel, hourName, hourPhrase, hourRange, ordinal, premier, shownName, WEEKDAYS } from './locale.ts';
import { awardHonors, dePrefix, honorsOf, mergeChoices, metricDef, metrics, nameMarker, sharedNames, sortMembers } from './members.ts';
import { messages as membersMessages } from './members.messages.ts';
import { messages } from './messages.ts';
import { sourceDef, sourceShares } from './sources.ts';

/** Spaces in French numbers (no-break or narrow no-break) replaced by a plain space. */
const plain = (s: string) => s.replace(/[  ]/g, ' ');

function view(over: Partial<StatsView> = {}): StatsView {
  const now = new Date(2026, 10, 28, 22, 0).getTime() / 1000;
  return {
    now,
    days: 7,
    first_play: null,
    events: [[now - 3600, 200]],
    ...over,
  } as StatsView;
}

function user(over: Partial<UserStats> = {}): UserStats {
  return {
    id: '0000000000000001',
    name: 'Arthur',
    aka: [],
    linked: true,
    listened_secs: 3 * 3600 + 5 * 60,
    requested: 12,
    requested_secs: 2 * 3600,
    tracks_heard: 40,
    distinct_requested: 9,
    skips: 4,
    favorite: { title: 'Get Lucky', link: null, plays: 5 },
    top_source: 'youtube',
    first_seen: 0,
    last_seen: 0,
    ...over,
  } as UserStats;
}

test('numbers, shares and durations', () => {
  assert.equal(plain(fmtPct('fr', 12.4)), '12 %');
  assert.equal(fmtPct('en', 12.4), '12%');
  assert.equal(plain(fmtPct('fr', 0.3)), '< 1 %');
  assert.equal(fmtPct('en', 0.3), '<1%');
  assert.equal(plain(compact('fr', 12_900)), '12,9 k');
  assert.equal(compact('en', 12_900), '12.9k');
  assert.equal(compact('en', 1284), '1,284');
  assert.equal(plain(fmtListen('fr', 3 * 3600 + 5 * 60)), '3 h 05');
  assert.equal(plain(fmtListen('en', 3 * 3600 + 5 * 60)), '3 h 5 min');
  assert.equal(fmtListen('en', 0), '—');
  assert.equal(nb('12 lectures'), '12 lectures');
});

test('ordinals, hours and stored names', () => {
  assert.deepEqual([1, 2, 3, 4, 11, 12, 13, 21, 102].map((n) => ordinal('en', n)), ['1st', '2nd', '3rd', '4th', '11th', '12th', '13th', '21st', '102nd']);
  assert.deepEqual([1, 2, 10].map((n) => ordinal('fr', n)), ['1er', '2e', '10e']);
  assert.equal(plain(hourLabel('fr', 21)), '21 h');
  assert.equal(plain(hourLabel('en', 21)), '9 PM');
  assert.equal(plain(hourLabel('en', 0)), '12 AM');
  assert.equal(plain(hourRange('fr', 23)), '23 h – 0 h');
  assert.equal(plain(hourRange('en', 23)), '11 PM – 12 AM');
  assert.equal(plain(hourPhrase('fr', 23)), 'entre 23 h et minuit');
  assert.equal(plain(hourPhrase('en', 11)), 'between 11 AM and noon');
  assert.equal(hourName('en', 24), 'midnight');
  assert.equal(WEEKDAYS.fr[0], 'lundi');
  assert.equal(WEEKDAYS.en[6], 'Sunday');
  assert.equal(premier('1 novembre 2026'), '1er novembre 2026');
  const d = new Date(2026, 10, 12, 21, 40);
  assert.equal(plain(dayAt('fr', d)), '12 nov. à 21:40');
  assert.equal(plain(dayAt('en', d)), 'Nov 12 at 9:40 PM');
  assert.equal(shownName('en', 'Tableau de bord'), 'Dashboard');
  assert.equal(shownName('en', 'Administrateur'), 'Administrator');
  assert.equal(shownName('fr', 'Administrateur'), 'Administrateur');
  assert.equal(shownName('en', 'Merlin'), 'Merlin');
  assert.equal(dePrefix('Arthur'), 'd’');
  assert.equal(dePrefix('Lancelot'), 'de ');
});

test('slot labels by day, week and month', () => {
  const v = view();
  const fr = buildSeries('fr', v);
  const en = buildSeries('en', v);
  assert.equal(fr.granularity, 'day');
  const lastFr = fr.buckets[fr.buckets.length - 1];
  const lastEn = en.buckets[en.buckets.length - 1];
  assert.equal(lastFr.long, 'samedi 28 novembre 2026');
  assert.equal(lastFr.phrase, 'le samedi 28 novembre 2026');
  assert.equal(lastEn.long, 'Saturday, November 28, 2026');
  assert.equal(lastEn.short, 'Nov 28');
  assert.equal(lastEn.plays, 1);
  // Weeks: a period of about half a year.
  const w = view({ days: 365, first_play: v.now - 200 * 86_400 });
  const wf = buildSeries('fr', w);
  const we = buildSeries('en', w);
  assert.equal(wf.granularity, 'week');
  const i = wf.buckets.findIndex((b) => new Date(b.start).getMonth() === 9 && new Date(b.start).getDate() === 19);
  assert.equal(wf.buckets[i].long, 'semaine du 19 au 25 octobre 2026');
  assert.equal(wf.buckets[i].phrase, 'celle du 19 au 25 octobre 2026');
  assert.equal(we.buckets[i].long, 'week of October 19–25, 2026');
  assert.equal(we.buckets[i].phrase, 'October 19–25, 2026');
  const j = wf.buckets.findIndex((b) => new Date(b.start).getMonth() === 8 && new Date(b.start).getDate() === 28);
  assert.equal(wf.buckets[j].long, 'semaine du 28 septembre au 4 octobre 2026');
  assert.equal(we.buckets[j].long, 'week of September 28 – October 4, 2026');
  // Months: a period of several years.
  const m = view({ days: 3650, first_play: v.now - 1000 * 86_400 });
  const mf = buildSeries('fr', m);
  const me = buildSeries('en', m);
  assert.equal(mf.granularity, 'month');
  assert.equal(mf.buckets[mf.buckets.length - 1].long, 'novembre 2026');
  assert.equal(me.buckets[me.buckets.length - 1].long, 'November 2026');
  assert.equal(me.buckets[me.buckets.length - 1].short, "Nov '26");
  assert.equal(partialLabel('fr', 'week'), 'semaine partielle');
  assert.equal(partialLabel('en', 'week'), 'partial week');
});

test('members: measures and honorary titles in both languages', () => {
  assert.equal(metricDef('fr', 'requested').spoken(12), '12 titres demandés');
  assert.equal(metricDef('en', 'requested').spoken(1), '1 track requested');
  assert.equal(plain(metricDef('fr', 'listened_secs').spoken(3 * 3600 + 300)), "3 h 05 d'écoute");
  assert.equal(plain(metricDef('en', 'listened_secs').spoken(3 * 3600 + 300)), '3 h 5 min of listening');
  assert.deepEqual(metrics('en').map((m) => m.label), ['Listening time', 'Tracks requested', 'Time requested', 'Tracks heard', 'Different tracks', 'Tracks skipped']);
  const users = [user(), user({ name: 'Merlin', listened_secs: 600, requested: 3, tracks_heard: 6, distinct_requested: 2, skips: 0, favorite: null })];
  const fr = awardHonors('fr', users);
  const en = awardHonors('en', users);
  assert.equal(fr.length, en.length);
  const dj = fr.find((h) => h.def.key === 'dj');
  assert.equal(dj?.def.title, 'Le DJ de la taverne');
  assert.deepEqual(dj?.def.show(users[0]), { big: '12', unit: 'titres demandés' });
  assert.equal(plain(dj?.def.phrase(users[0]) ?? ''), '2 h 00 de musique à son nom.');
  const djEn = en.find((h) => h.def.key === 'dj');
  assert.deepEqual(djEn?.def.show(users[0]), { big: '12', unit: 'tracks requested' });
  const raye = fr.find((h) => h.def.key === 'raye');
  assert.deepEqual(raye?.def.show(users[0]), { big: '5 fois', unit: 'le même titre' });
  assert.equal(raye?.def.phrase(users[0]), 'Encore et toujours « Get Lucky ».');
  for (const h of en) {
    assertEnglish(h.def.title);
    assertEnglish(h.def.show(users[0]).unit);
    assertEnglish(h.def.phrase(users[0]));
  }
});

test('members are told apart by their identifier, not their nickname', () => {
  // An old nickname nobody could tie to an identity, next to the member who uses it today.
  const old = user({ id: 'ffff000000000000', linked: false, listened_secs: 0, requested: 3, tracks_heard: 0, skips: 0, favorite: null });
  const today = user({ id: '0000ffff00000000', listened_secs: 0, requested: 3, tracks_heard: 0, skips: 0, favorite: null });
  const merlin = user({ id: 'aaaa000000000000', name: 'Merlin', listened_secs: 0, requested: 9, tracks_heard: 0, skips: 0 });
  const sorted = sortMembers([old, merlin, today], 'requested');
  assert.deepEqual(sorted.map((u) => u.id), [merlin.id, today.id, old.id], 'same numbers and name: by identifier');
  assert.deepEqual(sortMembers([today, merlin, old], 'requested').map((u) => u.id), sorted.map((u) => u.id), 'stable');
  const honors = awardHonors('en', [old, merlin, today]);
  const dj = honors.find((h) => h.def.key === 'dj');
  assert.equal(dj?.winner.id, merlin.id);
  assert.deepEqual(honorsOf(honors, merlin.id).map((h) => h.key), honors.filter((h) => h.winner.id === merlin.id).map((h) => h.def.key));
  assert.deepEqual(honorsOf(honors, old.id), [], 'the namesake does not inherit the titles of the other');
  assert.equal(membersMessages.en.aka('Arthur, Merlin'), 'Other nicknames: Arthur, Merlin');
  assert.equal(
    membersMessages.fr.mergeText('Arthur'),
    'Arthur et le membre choisi compteront comme un seul, sous le plus récent de leurs pseudos. Tu pourras les séparer plus tard.',
  );
  // « Séparer Testeur de Sire Testeur », « Séparer Merlin d’Arthur ».
  assert.equal(messages.fr.page.undoOf('Testeur', 'Sire Testeur'), 'Testeur de Sire Testeur');
  assert.equal(messages.fr.page.undoOf('Merlin', 'Arthur'), 'Merlin d’Arthur');
  assert.equal(messages.fr.page.mergedRow(messages.fr.page.bare('Testeur'), 'Testeur'), 'Testeur (anciennes écoutes) et Testeur : même personne');
});

test('members of the same name are told apart for everyone', () => {
  const old = user({ id: 'ffff000000000000', linked: false });
  const today = user({ id: '0000ffff00000000' });
  const merlin = user({ id: 'aaaa000000000000', name: 'Merlin', linked: false });
  const shared = sharedNames([old, today, merlin]);
  assert.deepEqual([...shared], ['Arthur']);
  // Everyone: the older plays of a nickname shared with a member.
  assert.equal(nameMarker('en', old, shared, false), 'older plays');
  assert.equal(nameMarker('fr', old, shared, false), 'anciennes écoutes');
  assert.equal(nameMarker('en', today, shared, false), null, 'the member with an identity keeps a plain name');
  assert.equal(nameMarker('en', merlin, shared, false), null, 'a name of its own needs no marker');
  // Administrators: every nickname-only member, with the wording of the merge tool.
  assert.equal(nameMarker('en', old, shared, true), 'nickname only');
  assert.equal(nameMarker('fr', merlin, shared, true), 'pseudo seul');
  assert.equal(nameMarker('en', today, shared, true), null);
  assert.deepEqual([...sharedNames([today, user({ id: '1111000000000000' })])], ['Arthur'], 'two identities under one nickname');
  assert.equal(sharedNames([merlin, today]).size, 0);
});

test('the merge dialog tells members of the same name apart', () => {
  const now = view().now;
  const users = [
    user({ id: 'a000000000000000', name: 'Kay', last_seen: now - 2 * 3600 }),
    user({ id: 'b000000000000000', name: 'Kay', aka: ['Sir Kay', 'Keu', 'K'], last_seen: now - 600 }),
    user({ id: 'c000000000000000', name: 'Kay', linked: false, last_seen: now - 86_400 * 30 }),
    user({ id: 'd000000000000000', name: 'Bob', last_seen: now - 60 }),
    user({ id: 'e000000000000000', name: 'Bob', last_seen: now - 60 }),
    user({ id: 'f000000000000000', name: 'Gareth', last_seen: now - 60 }),
  ];
  const en = mergeChoices('en', users, now);
  assert.deepEqual(
    en.map((c) => [c.value[0], c.label]),
    [
      ['d', 'Bob · seen 1\u00a0min ago #1'],
      ['e', 'Bob · seen 1\u00a0min ago #2'],
      ['f', 'Gareth'],
      ['b', 'Kay · also Sir Kay, Keu · seen 10\u00a0min ago'],
      ['a', 'Kay · seen 2\u00a0h ago'],
      ['c', 'Kay (nickname only)'],
    ],
  );
  const fr = mergeChoices('fr', users, now).map((c) => c.label);
  assert.ok(fr.includes('Kay · aussi Sir Kay, Keu · vu il y a 10\u00a0min'), fr.join(' | '));
  assert.ok(fr.includes('Kay (pseudo seul)'));
  assert.equal(new Set(fr).size, users.length, 'every label differs');
  for (const l of en) assertEnglish(l.label);
});

test('sources follow the language', () => {
  assert.equal(sourceDef('fr', 'inconnue').label, 'Autre');
  assert.equal(sourceDef('en', 'inconnue').label, 'Other');
  assert.deepEqual(
    sourceShares('en', [
      { name: 'spotify', plays: 2, secs: 10 },
      { name: 'youtube', plays: 3, secs: 20 },
      { name: 'x', plays: 1, secs: 5 },
    ]).map((s) => [s.label, s.plays]),
    [
      ['YouTube', 3],
      ['Spotify', 2],
      ['Other', 1],
    ],
  );
});

test('English statistics texts contain no French', () => {
  const catalogs: Catalog<unknown>[] = [messages, membersMessages];
  for (const c of catalogs) {
    for (const s of walk(c.en)) assertEnglish(s);
    for (const l of LANGS) assert.deepEqual(Object.keys(c[l] as object).sort(), Object.keys(c.en as object).sort());
  }
  const t = messages.en;
  const seg = (list: ReturnType<typeof t.chronicle.played>) => list.map((s) => (typeof s === 'string' ? s : 'b' in s ? s.b : s.q)).join('');
  const out = [
    seg(t.chronicle.played(t.chronicle.lastDays(7), t.chronicle.theBot, t.chronicle.tracks(12), '3 h', '20 min')),
    seg(t.chronicle.busiest('week', 'October 19–25, 2026', t.chronicle.plays(3), t.chronicle.peakWhen('Monday', hourName('en', 21)))),
    seg(t.chronicle.favorite('Get Lucky', t.chronicle.times(1))),
    seg(t.chronicle.fan('Merlin', t.chronicle.requests(4), t.chronicle.lovers(3))),
    seg(t.chronicle.heard(t.chronicle.listeners(2), '3 h', { name: 'Merlin', time: '1 h' })),
    seg(t.chronicle.source('YouTube', '60%')),
    t.chronicle.skipped(1, '5%'),
    t.chronicle.failed(2),
    t.daily.summary('per day', 'Nov 1', 'Nov 28', { plays: 3, long: 'Monday, November 2, 2026' }, '1.5'),
    t.kpi.durationText(2, 3, 0),
    t.kpi.durationText(0, 1, 5),
    ...WEEKDAYS.en,
    ...[0, 6, 12, 23].map((h) => hourPhrase('en', h)),
    ...buildSeries('en', view()).buckets.flatMap((b) => [b.long, b.short, b.phrase]),
    ...metrics('en').map((m) => m.spoken(2)),
    t.page.mergedRow('Arthur', t.page.bare('Merlin')),
    t.page.mergedShown('Arthur'),
    t.page.mergedOn('November 2, 2026'),
    t.page.undoOf('Arthur', 'Merlin'),
    membersMessages.en.nicknameOnlyHint,
    membersMessages.en.olderPlays,
    membersMessages.en.mergePlaceholder,
    membersMessages.en.mergeTitle('Arthur'),
    membersMessages.en.mergeText('Arthur'),
  ];
  for (const s of out) assertEnglish(s);
});
