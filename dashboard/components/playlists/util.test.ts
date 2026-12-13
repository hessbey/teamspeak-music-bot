// Helpers of the Playlists page in each language (components/playlists/util.ts):
// node --test components/playlists/util.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { PlaylistSummary } from '../../lib/types';
import { messages } from './messages.ts';
import { errorText, fmtAgo, fmtTotal, linkKey, parseLinks, SORT_KEYS, sortPlaylists, updatesFromSource } from './util.ts';

test('error toast: what failed, then the bot reason', () => {
  assert.equal(errorText('Import impossible.', new Error('la playlist est privée')), 'Import impossible. La playlist est privée.');
  assert.equal(errorText('Import impossible.', null), 'Import impossible.');
  assert.equal(errorText('Import failed.', new Error('the playlist is private.')), 'Import failed. The playlist is private.');
});

test('relative dates', () => {
  const now = 1_800_000_000;
  assert.equal(fmtAgo('fr', now - 10, now), 'à l’instant');
  assert.equal(fmtAgo('fr', now - 3 * 3600, now), 'il y a 3 heures');
  assert.equal(fmtAgo('fr', now - 86400, now), 'hier');
  assert.equal(fmtAgo('en', now - 10, now), 'just now');
  assert.equal(fmtAgo('en', now - 3 * 3600, now), '3 hours ago');
  assert.equal(fmtAgo('en', now - 86400, now), 'yesterday');
});

test('total durations', () => {
  assert.equal(fmtTotal('fr', 0), '');
  assert.equal(fmtTotal('fr', 30), '< 1 min');
  assert.equal(fmtTotal('fr', 42 * 60), '42 min');
  assert.equal(fmtTotal('fr', 3 * 3600 + 5 * 60), '3 h 05');
  assert.equal(fmtTotal('fr', 50 * 3600), '2 j 2 h');
  assert.equal(fmtTotal('en', 3 * 3600 + 5 * 60), '3 h 5 min');
  assert.equal(fmtTotal('en', 50 * 3600), '2 d 2 h');
});

test('sort orders: every key has a label, names sort naturally', () => {
  for (const k of SORT_KEYS) assert.ok(messages.en.sort[k] && messages.fr.sort[k]);
  const p = (name: string) => ({ name, count: 1, duration: 0, imported_at: 0, updated_at: 0 }) as PlaylistSummary;
  const names = (l: PlaylistSummary[]) => l.map((x) => x.name);
  assert.deepEqual(names(sortPlaylists('en', [p('b10'), p('B2'), p('a')], 'name')), ['a', 'B2', 'b10']);
  assert.deepEqual(names(sortPlaylists('fr', [p('été'), p('Ete 2'), p('abc')], 'name')), ['abc', 'été', 'Ete 2']);
});

test('only playlists with an original link are updated from a source', () => {
  assert.equal(updatesFromSource({ source_url: 'https://www.youtube.com/playlist?list=PLx' }), true);
  // Saved from the queue: no source, so no note about updates under its removed tracks.
  assert.equal(updatesFromSource({ source_url: '' }), false);
});

test('import keeps separate ports and encoded query values distinct', () => {
  const base = 'https://radio.example.org';
  const links = parseLinks([
    `${base}:8443/list`,
    `${base}:9443/list`,
    `${base}/list?a=1%26b%3D2`,
    `${base}/list?a=1&b=2`,
    `${base}/list?b=2&a=1&si=share`,
  ].join('\n'));
  assert.deepEqual(links.map((l) => l.duplicate), [false, false, false, false, true]);
  assert.notEqual(linkKey(`${base}/?a%3Db=c`), linkKey(`${base}/?a=b%3Dc`));
  assert.notEqual(linkKey('https://myspotify.com/?list=1'), linkKey('https://myspotify.com/?list=2'));
});

test('shared links to the same playlist still match', () => {
  assert.equal(linkKey('https://youtu.be/X?list=PLabc&t=10'), linkKey('https://www.youtube.com/playlist?list=PLabc'));
  const id = '37i9dQZF1DXcBWIGoYBM5M';
  assert.equal(linkKey(`spotify:playlist:${id}`), linkKey(`https://open.spotify.com/intl-fr/playlist/${id}?si=abc`));
});
