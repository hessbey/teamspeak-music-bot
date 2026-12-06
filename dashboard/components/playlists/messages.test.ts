// Translations of the Playlists page (components/playlists/*messages.ts):
// node --test components/playlists/messages.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import { messages as importTexts } from './import.messages.ts';
import { messages as playlists } from './messages.ts';
import { messages as tracks } from './tracks.messages.ts';

const CATALOGS = { playlists, importTexts, tracks };

/** Shape of a catalogue: its keys, recursively, and the kind of each leaf. */
function shape(v: unknown): unknown {
  if (Array.isArray(v)) return v.map(shape);
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shape(x)]));
  return typeof v;
}

test('every language has the same keys', () => {
  for (const [name, c] of Object.entries(CATALOGS)) {
    for (const l of LANGS) assert.deepEqual(shape(c[l]), shape(c.en), `${name}: ${l}`);
  }
});

test('English texts contain no French', () => {
  for (const c of Object.values(CATALOGS)) for (const s of walk(c.en)) assertEnglish(s);
  // Branches the sample arguments of walk() do not reach.
  const t = importTexts.en;
  for (const s of [
    t.videoInList(1),
    t.invalid(1),
    t.nameHint.locked('Mix', null),
    t.saver.text(0, false),
    t.saver.text(1, true),
    t.saver.text(0, true),
    ...t.waitLines.map((f) => f('Spotify')),
    playlists.en.view.sub(null),
    playlists.en.view.noMatch(null, null),
    tracks.en.searched(true, 3),
  ]) {
    assertEnglish(s);
  }
});

test('French texts are unchanged', () => {
  const fr = playlists.fr;
  assert.equal(fr.view.sub('Barde'), "La bibliothèque de Barde : importe tes playlists, puis joue-les d'un geste.");
  assert.equal(fr.view.sub(null), "La bibliothèque du barde : importe tes playlists, puis joue-les d'un geste.");
  assert.equal(fr.view.noMatch('rock', 'Spotify'), 'Aucune playlist ne correspond à « rock » parmi les playlists Spotify.');
  assert.equal(fr.card.deleteAfter(1), " » et ses 1 titre quitteront la bibliothèque. La file d'attente actuelle n'est pas touchée.");
  assert.equal(fr.card.unit(1), 'titre');
  assert.equal(fr.card.unit(2), 'titres');
  const i = importTexts.fr;
  assert.equal(i.analysis.existing(2), 'dont 2 déjà importés');
  assert.equal(i.analysis.existing(1), 'dont 1 déjà importé');
  assert.equal(i.saver.text(1200, true), 'Enregistre le titre en cours et les 1 200 titres de la file comme nouvelle playlist.');
  assert.equal(i.waitLines[1]('Spotify'), 'Un messager file au galop vers Spotify…');
  assert.equal(i.result.limit(500), 'Limite de 500 titres par playlist atteinte : la suite de la liste n’a pas été importée.');
  assert.equal(tracks.fr.searched(false, 3), '3 titres seront retrouvés par recherche au moment de la lecture.');
  assert.equal(tracks.fr.importedOn('1 décembre 2026'), ' · importée le 1 décembre 2026');
  assert.equal(tracks.fr.removedTitle(2), 'Titres retirés (2)');
  assert.equal(tracks.fr.removedBy('Perceval', '6 décembre 2026'), 'retiré par Perceval le 6 décembre 2026');
  assert.equal(tracks.fr.restoreLabel('Toto'), 'Remettre « Toto » dans la playlist');
});

test('English texts of the main paths', () => {
  const i = importTexts.en;
  assert.equal(i.running(1), 'Importing 1 link. This can take up to half a minute.');
  assert.equal(i.done.created(2), '2 playlists imported');
  assert.equal(i.saver.text(3, false), 'Saves the 3 queued tracks as a new playlist.');
  assert.equal(playlists.en.view.countOf(2, 5), '2 of 5 playlists');
  assert.equal(playlists.en.card.deleteAfter(1), '" and its 1 track will leave the library. The current queue is not affected.');
  assert.equal(tracks.en.unknownExtra(1), ' (+ 1 track of unknown duration)');
  assert.equal(tracks.en.removedTitle(1), 'Removed tracks (1)');
  assert.equal(tracks.en.removedBy('Perceval', 'December 6, 2026'), 'removed by Perceval on December 6, 2026');
});
