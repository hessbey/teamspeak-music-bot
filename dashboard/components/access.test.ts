// Tests for the permission texts (components/access.ts): node --test components/access.test.ts
// (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { BlindBrief, Me } from '../lib/types';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./access') = await import('./access' + '.ts');
const { accessNotice, gameNotice, hiddenQueueText, keepSelfError, meLabel, playlistInGame, roleBadge, roleLabel, roleSummary, settingsNotice } = mod;

const LISTED_ADMIN: Partial<Me> = { role: 'admin', can: { control: true, admin: true, library: true, settings: true } };
const OPEN_ADMIN: Partial<Me> = { role: 'admin', admins_open: true, can: { control: true, admin: true, library: true, settings: false } };

const OWNER: Me = {
  kind: 'password',
  name: 'Administrateur',
  uid: null,
  role: 'owner',
  presence: 'present',
  in_channel: false,
  channel_id: null,
  channel_name: null,
  admins_open: false,
  can: { control: true, admin: true, library: true, settings: true },
};

function ts(over: Partial<Me> = {}): Me {
  return {
    kind: 'teamspeak',
    name: 'Merlin',
    uid: 'merlin=',
    role: 'member',
    presence: 'present',
    in_channel: true,
    channel_id: 5,
    channel_name: 'Taverne',
    admins_open: false,
    can: { control: true, admin: false, library: false, settings: false },
    ...over,
  };
}

const brief = (over: Partial<BlindBrief> = {}): BlindBrief => ({
  phase: 'round',
  round: 3,
  rounds: 10,
  launcher: 'Arthur',
  players: 2,
  playlists: ['0123456789ab'],
  ...over,
});

test('password: never an access banner', () => {
  assert.equal(accessNotice(OWNER, 'Taverne', true), null);
  assert.equal(accessNotice({ ...OWNER, presence: 'unknown' }, null, true), null);
});

test("in the bot's channel: nothing to report", () => {
  assert.equal(accessNotice(ts(), 'Taverne', true), null);
});

test('outside the channel: reminder on the music pages only', () => {
  const me = ts({ in_channel: false, channel_id: 8, channel_name: 'Donjon' });
  assert.deepEqual(accessNotice(me, 'Taverne', true), {
    text: 'Rejoins le canal « Taverne » dans TeamSpeak pour interagir avec la musique.',
    detail: 'Tu es dans « Donjon ».',
    urgent: false,
  });
  assert.equal(accessNotice(me, 'Taverne', false), null);
  const nowhere = accessNotice({ ...me, channel_name: null }, null, true);
  assert.equal(nowhere?.text, 'Rejoins le canal du bot dans TeamSpeak pour interagir avec la musique.');
  assert.equal(nowhere?.detail, null);
});

test('absent or bot offline: urgent banner on every page', () => {
  const gone = accessNotice(ts({ presence: 'absent', in_channel: false }), 'Taverne', false);
  assert.equal(gone?.text, 'TeamSpeak ne te voit plus sur le serveur : ta session va se fermer.');
  assert.equal(gone?.urgent, true);
  const off = accessNotice(ts({ presence: 'unknown', in_channel: false }), null, false);
  assert.match(off?.text ?? '', /^Le bot n'est pas connecté à TeamSpeak : affichage en lecture seule\./);
  assert.equal(off?.urgent, true);
});

test('game banner', () => {
  assert.equal(gameNotice(null), null);
  assert.equal(gameNotice(brief()), 'Blind test en cours : manche 3/10.');
  assert.equal(gameNotice(brief({ phase: 'lobby', round: 0 })), 'Blind test : la partie va commencer.');
  assert.equal(gameNotice(brief({ phase: 'loading', round: 0 })), 'Blind test : la partie va commencer.');
  assert.equal(gameNotice(brief({ phase: 'reveal', round: 10 })), 'Blind test en cours : manche 10/10.');
});

test('queue set aside: only the number of tracks', () => {
  assert.equal(hiddenQueueText(0), 'La file reprendra après le blind test.');
  assert.equal(hiddenQueueText(1), '1 titre reprendra après le blind test.');
  assert.equal(hiddenQueueText(1250), '1 250 titres reprendront après le blind test.');
});

test('playlists of the game', () => {
  assert.ok(playlistInGame(brief(), '0123456789ab'));
  assert.ok(!playlistInGame(brief(), 'ba9876543210'));
  assert.ok(!playlistInGame(null, '0123456789ab'));
});

test('badge of the signed-in person', () => {
  assert.deepEqual(roleBadge(OWNER), { label: 'Mot de passe', tone: 'muted' });
  assert.deepEqual(roleBadge(ts({ role: 'admin' })), { label: 'Admin', tone: 'accent' });
  assert.deepEqual(roleBadge(ts()), { label: 'Membre', tone: 'muted' });
  assert.equal(meLabel(OWNER), 'Connecté par mot de passe administrateur');
  assert.equal(meLabel(ts({ role: 'admin' })), 'Connecté en tant que Merlin (administrateur du bot)');
  assert.equal(meLabel(ts()), 'Connecté en tant que Merlin (membre)');
});

test('role names and rights', () => {
  assert.equal(roleLabel(OWNER), 'Mot de passe administrateur');
  assert.equal(roleLabel(ts(LISTED_ADMIN)), 'Administrateur du bot');
  assert.equal(roleLabel(ts()), 'Membre');
  assert.equal(roleSummary(OWNER).hint, null);
  // Member: how to become an administrator.
  assert.equal(
    roleSummary(ts()).hint,
    'Pour devenir administrateur, ton identifiant doit figurer dans Réglages › Chat et commandes › Administrateurs.',
  );
  // Member: adds playlists from anywhere and edits their own.
  assert.match(roleSummary(ts()).rights, /en ajouter à la bibliothèque depuis n’importe où, et modifier celles que tu as ajoutées/);
  // Listed administrator: everything except the dashboard password.
  const listed = roleSummary(ts(LISTED_ADMIN));
  assert.equal(listed.hint, null);
  assert.match(listed.rights, /réglages/);
  assert.match(listed.rights, /Seul le mot de passe du tableau de bord/);
  // Empty list: settings stay behind the password, and the text says how to reach them.
  const open = roleSummary(ts(OPEN_ADMIN));
  assert.match(open.rights, /^La liste des administrateurs est vide/);
  assert.match(open.hint ?? '', /Réglages › Chat et commandes › Administrateurs/);
});

test('refused settings notice', () => {
  assert.equal(settingsNotice(OWNER), null);
  assert.equal(settingsNotice(ts(LISTED_ADMIN)), null);
  const member = settingsNotice(ts());
  assert.equal(member?.text, 'Les réglages du bot sont réservés aux administrateurs du bot.');
  assert.match(member?.detail ?? '', /^Pour devenir administrateur, ton identifiant doit figurer dans Réglages › Chat et commandes › Administrateurs\./);
  const open = settingsNotice(ts(OPEN_ADMIN));
  assert.match(open?.text ?? '', /^La liste des administrateurs est vide/);
  assert.match(open?.detail ?? '', /connecte-toi une fois par mot de passe administrateur et ajoute ton identifiant/);
});

test('an administrator signed in through TeamSpeak stays in the list', () => {
  const me = ts({ ...LISTED_ADMIN, uid: 'merlin=' });
  assert.equal(keepSelfError('arthur=\nmerlin=', me), null);
  assert.equal(keepSelfError('  merlin=  \r\n', me), null, 'surrounding spaces ignored');
  assert.match(keepSelfError('arthur=', me) ?? '', /^Ton identifiant doit rester dans la liste/);
  assert.ok(keepSelfError('', me), 'clearing the list removes it too');
  assert.ok(keepSelfError('MERLIN=', me), 'exact comparison');
  // The password can remove anyone.
  assert.equal(keepSelfError('', OWNER), null);
});
