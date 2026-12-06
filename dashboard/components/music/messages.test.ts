// Translations of the Music page (components/music/*messages.ts, title.ts):
// node --test components/music/messages.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import { messages as lyrics } from './lyrics.messages.ts';
import { DASHBOARD_REQUESTER, messages as music } from './messages.ts';
import { messages as queue } from './queue.messages.ts';
import { describeInput } from './title.ts';

const CATALOGS = { music, lyrics, queue };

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
  for (const q of ['https://youtu.be/abc', 'https://www.youtube.com/watch?v=a&list=PL1', 'spotify:track:x', 'https://open.spotify.com/album/x', 'https://music.apple.com/fr/song/1', 'https://music.apple.com/fr/playlist/x', 'https://soundcloud.com/a/b', 'https://example.com/a.mp3', 'artist title']) {
    assertEnglish(describeInput('en', q)?.label ?? '');
  }
});

test('French texts are unchanged', () => {
  const fr = music.fr;
  assert.equal(fr.page.loading, 'Le ménestrel accorde son luth…');
  assert.equal(fr.add.recognized, 'Source reconnue :');
  assert.equal(fr.channels.online(1), '1 personne connectée');
  assert.equal(fr.channels.online(1200), '1 200 personnes connectées');
  assert.equal(fr.now.stopText(0), "La lecture s'arrête.");
  assert.equal(fr.now.stopText(3), "La lecture s'arrête et la file d'attente (3 titres) est vidée.");
  assert.equal(fr.volume.value(40), '40 %');
  assert.equal(fr.now.dislike('Taverne'), 'Retirer de « Taverne » et passer');
  assert.equal(fr.now.dislikeLabel('Taverne'), 'Retirer ce titre de la playlist « Taverne » et le passer');
  assert.equal(queue.fr.clearText(1), "1 titre sera retiré de la file d'attente. Le titre en cours continue.");
  assert.equal(queue.fr.unknownExtra(2), ' (+ 2 durées inconnues)');
  assert.equal(queue.fr.moved('Toto', 2, 5), '« Toto » déplacé en position 2 sur 5.');
  assert.equal(describeInput('fr', 'https://www.youtube.com/watch?v=a&list=PL1')?.label, 'Playlist YouTube');
  assert.equal(describeInput('fr', 'artiste titre')?.label, 'Recherche');
});

test('English texts of the main paths', () => {
  const en = music.en;
  assert.equal(en.channels.online(1), '1 person online');
  assert.equal(en.channels.online(0), '0 people online');
  assert.equal(en.now.stopText(1), 'Playback stops and the queue (1 track) is cleared.');
  assert.equal(en.volume.value(40), '40%');
  assert.equal(en.now.dislike('Tavern'), 'Remove from "Tavern" and skip');
  assertEnglish(en.now.dislikeLabel('Tavern'));
  assert.equal(queue.en.clearText(2), '2 tracks will be removed from the queue. The current track keeps playing.');
  assert.equal(queue.en.moreTracks(1), '… and 1 more track');
  assert.equal(describeInput('en', 'https://open.spotify.com/album/x')?.label, 'Spotify playlist / album');
});

test('the dashboard requester is shown in the viewer language', () => {
  assert.equal(music.en.requester(DASHBOARD_REQUESTER), 'Dashboard');
  assert.equal(music.fr.requester(DASHBOARD_REQUESTER), 'Tableau de bord');
  assert.equal(music.en.requester('Merlin'), 'Merlin');
  assert.equal(music.en.requester('Administrateur'), 'Administrator');
  assert.equal(music.fr.requester('Administrateur'), 'Administrateur');
});
