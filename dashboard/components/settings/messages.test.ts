// Tests for the settings page texts (components/settings/messages.ts):
// node --test components/settings/messages.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import { messages } from './messages.ts';

/** Every key path of a catalogue, to compare languages. */
function keys(v: unknown, prefix = ''): string[] {
  if (!v || typeof v !== 'object') return [];
  return Object.entries(v).flatMap(([k, x]) => [`${prefix}${k}`, ...keys(x, `${prefix}${k}.`)]);
}

test('every English settings text is English', () => {
  const en = messages.en;
  for (const s of walk(en)) assertEnglish(s);
  // Texts built from several parts.
  for (const n of [0, 1, 2]) {
    const u = en.saveBar.unsaved(n);
    [u.count, u.rest, en.changes(n), en.toc.pending(n), en.page.restore.found(n)].forEach(assertEnglish);
  }
  for (const h of [24, 36, 168, 2160, 5]) assertEnglish(en.sessionHours(h));
});

test('the same keys in every language', () => {
  for (const l of LANGS) assert.deepEqual(keys(messages[l]), keys(messages.en), `keys of ${l}`);
});

test('plurals and durations in each language', () => {
  assert.equal(messages.en.changes(1), '1 change');
  assert.equal(messages.en.changes(3), '3 changes');
  assert.equal(messages.fr.changes(1), '1 modification');
  assert.equal(messages.fr.changes(3), '3 modifications');
  assert.deepEqual(messages.fr.saveBar.unsaved(2), { count: '2 modifications', rest: 'non enregistrées' });
  assert.equal(messages.fr.page.restore.found(2), '2 modifications non enregistrées retrouvées');
  assert.equal(messages.en.page.restore.found(1), '1 unsaved change found');
  assert.equal(messages.fr.sessionHours(24), '1 jour');
  assert.equal(messages.fr.sessionHours(168), '7 jours');
  assert.equal(messages.fr.sessionHours(36), '1 j 12 h');
  assert.equal(messages.en.sessionHours(24), '1 day');
  assert.equal(messages.en.sessionHours(36), '1 d 12 h');
  assert.equal(messages.fr.idleDelay(65), '1 h 05');
  assert.equal(messages.en.idleDelay(65), '1 h 5 min');
  assert.equal(messages.en.idleDelay(120), '2 h');
  assert.equal(messages.fr.idleDelay(30), '30 min');
  assert.equal(messages.fr.pct(40), '40 %');
  assert.equal(messages.en.pct(40), '40%');
});

test('French contraction in the accessible name of the remove button', () => {
  assert.equal(messages.fr.fields.secret.undoWhat('le mot de passe du serveur'), 'Annuler le retrait du mot de passe du serveur');
  assert.equal(messages.fr.fields.secret.undoWhat('le client secret Spotify'), 'Annuler le retrait du client secret Spotify');
  assert.equal(messages.en.fields.secret.undoWhat('the server password'), 'Undo removing the server password');
});

test('texts of the statistics members section', () => {
  const [en, fr] = [messages.en.members, messages.fr.members];
  for (const n of [0, 1, 2]) [en.requested(n), en.heard(n), en.mergeAll(n), en.mergeAllTitle(n), en.truncated(n)].forEach(assertEnglish);
  [en.older('Merlin'), en.mergeOf('Arthur', 'Merlin'), en.seen('3 days ago'), en.mergedRow('Arthur', 'Merlin')].forEach(assertEnglish);
  [en.mergedShown('Arthur'), en.mergedOn('November 2, 2026'), en.undoOf('Arthur', 'Merlin')].forEach(assertEnglish);
  assert.equal(fr.requested(1), '1 titre demandé');
  assert.equal(fr.requested(4), '4 titres demandés');
  assert.equal(en.requested(1), '1 track requested');
  assert.equal(fr.mergeAll(3), 'Tout fusionner (3)');
  // « Séparer Testeur de Sire Testeur », « Séparer Merlin d’Arthur ».
  assert.equal(fr.undoOf('Testeur', 'Sire Testeur'), 'Testeur de Sire Testeur');
  assert.equal(fr.undoOf('Merlin', 'Arthur'), 'Merlin d’Arthur');
  assert.equal(fr.mergedRow(fr.older('Testeur'), 'Testeur'), 'Testeur (anciennes écoutes) et Testeur : même personne');
  [en.playsSpan('May 1, 2025', 'June 2, 2025'), en.since('December 9, 2026'), en.alsoKnown('Lance'), en.andMore(4)].forEach(assertEnglish);
  [en.mergedTwin('Arthur'), en.undoTwin('Arthur')].forEach(assertEnglish);
  assert.equal(fr.playsSpan('1 mai 2025', '2 juin 2025'), 'écoutes du 1 mai 2025 au 2 juin 2025');
  assert.equal(fr.playsSpan('1 mai 2025', '1 mai 2025'), 'écoutes le 1 mai 2025');
  assert.equal(fr.andMore(1), 'et 1 autre');
  // Two identities under one nickname: the row says so rather than « Arthur et Arthur ».
  assert.equal(fr.mergedTwin('Arthur'), 'Deux identités TeamSpeak d’Arthur : même personne');
  assert.equal(fr.undoTwin('Merlin'), 'les deux identités de Merlin');
  // The Statistics page points to this section.
  assert.equal(messages.fr.sections.membres.label, 'Membres des statistiques');
});

test('the address of the administrator list matches the section and field names', () => {
  // components/access.messages.ts points to Settings › Chat and commands › Administrators.
  assert.equal(messages.en.sections.chat.label, 'Chat and commands');
  assert.equal(messages.en.chat.admins, 'Administrators');
  assert.equal(messages.fr.sections.chat.label, 'Chat et commandes');
  assert.equal(messages.fr.chat.admins, 'Administrateurs');
});
