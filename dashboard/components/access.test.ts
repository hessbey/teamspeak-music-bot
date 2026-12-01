// Tests for the permission texts (components/access.ts): node --test components/access.test.ts
// (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../lib/i18n/core.ts';
import { assertEnglish, walk } from '../lib/i18n/testing.ts';
import type { BlindBrief, Me } from '../lib/types';
import { messages } from './access.messages.ts';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./access') = await import('./access' + '.ts');
const {
  accessNotice,
  becomeAdmin,
  displayName,
  gameNotice,
  hiddenQueueText,
  keepSelfError,
  meLabel,
  passwordChangeReserved,
  playlistInGame,
  roleBadge,
  roleLabel,
  roleSummary,
  settingsNotice,
} = mod;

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
  assert.equal(accessNotice('fr', OWNER, 'Taverne', true), null);
  assert.equal(accessNotice('fr', { ...OWNER, presence: 'unknown' }, null, true), null);
});

test("in the bot's channel: nothing to report", () => {
  assert.equal(accessNotice('fr', ts(), 'Taverne', true), null);
});

test('outside the channel: reminder on the music pages only', () => {
  const me = ts({ in_channel: false, channel_id: 8, channel_name: 'Donjon' });
  assert.deepEqual(accessNotice('fr', me, 'Taverne', true), {
    text: 'Rejoins le canal « Taverne » dans TeamSpeak pour interagir avec la musique.',
    detail: 'Tu es dans « Donjon ».',
    urgent: false,
  });
  assert.equal(accessNotice('fr', me, 'Taverne', false), null);
  const nowhere = accessNotice('fr', { ...me, channel_name: null }, null, true);
  assert.equal(nowhere?.text, 'Rejoins le canal du bot dans TeamSpeak pour interagir avec la musique.');
  assert.equal(nowhere?.detail, null);
});

test('absent or bot offline: urgent banner on every page', () => {
  const gone = accessNotice('fr', ts({ presence: 'absent', in_channel: false }), 'Taverne', false);
  assert.equal(gone?.text, 'TeamSpeak ne te voit plus sur le serveur : ta session va se fermer.');
  assert.equal(gone?.urgent, true);
  const off = accessNotice('fr', ts({ presence: 'unknown', in_channel: false }), null, false);
  assert.match(off?.text ?? '', /^Le bot n'est pas connecté à TeamSpeak : affichage en lecture seule\./);
  assert.equal(off?.urgent, true);
});

test('game banner', () => {
  assert.equal(gameNotice('fr', null), null);
  assert.equal(gameNotice('fr', brief()), 'Blind test en cours : manche 3/10.');
  assert.equal(gameNotice('fr', brief({ phase: 'lobby', round: 0 })), 'Blind test : la partie va commencer.');
  assert.equal(gameNotice('fr', brief({ phase: 'loading', round: 0 })), 'Blind test : la partie va commencer.');
  assert.equal(gameNotice('fr', brief({ phase: 'reveal', round: 10 })), 'Blind test en cours : manche 10/10.');
});

test('queue set aside: only the number of tracks', () => {
  assert.equal(hiddenQueueText('fr', 0), 'La file reprendra après le blind test.');
  assert.equal(hiddenQueueText('fr', 1), '1 titre reprendra après le blind test.');
  assert.equal(hiddenQueueText('fr', 1250), '1 250 titres reprendront après le blind test.');
});

test('playlists of the game', () => {
  assert.ok(playlistInGame(brief(), '0123456789ab'));
  assert.ok(!playlistInGame(brief(), 'ba9876543210'));
  assert.ok(!playlistInGame(null, '0123456789ab'));
});

test('badge of the signed-in person', () => {
  assert.deepEqual(roleBadge('fr', OWNER), { label: 'Mot de passe', tone: 'muted' });
  assert.deepEqual(roleBadge('fr', ts({ role: 'admin' })), { label: 'Admin', tone: 'accent' });
  assert.deepEqual(roleBadge('fr', ts()), { label: 'Membre', tone: 'muted' });
  assert.equal(meLabel('fr', OWNER), 'Connecté par mot de passe administrateur');
  assert.equal(meLabel('fr', ts({ role: 'admin' })), 'Connecté en tant que Merlin (administrateur du bot)');
  assert.equal(meLabel('fr', ts()), 'Connecté en tant que Merlin (membre)');
});

test('role names and rights', () => {
  assert.equal(roleLabel('fr', OWNER), 'Mot de passe administrateur');
  assert.equal(roleLabel('fr', ts(LISTED_ADMIN)), 'Administrateur du bot');
  assert.equal(roleLabel('fr', ts()), 'Membre');
  assert.equal(roleSummary('fr', OWNER).hint, null);
  // Member: how to become an administrator.
  assert.equal(
    roleSummary('fr', ts()).hint,
    'Pour devenir administrateur, ton identifiant doit figurer dans Réglages › Chat et commandes › Administrateurs.',
  );
  // Member: adds playlists from anywhere and edits their own.
  assert.match(roleSummary('fr', ts()).rights, /en ajouter à la bibliothèque depuis n’importe où, et modifier celles que tu as ajoutées/);
  // Listed administrator: everything except the dashboard password.
  const listed = roleSummary('fr', ts(LISTED_ADMIN));
  assert.equal(listed.hint, null);
  assert.match(listed.rights, /réglages/);
  assert.match(listed.rights, /Seul le mot de passe du tableau de bord/);
  // Empty list: settings stay behind the password, and the text says how to reach them.
  const open = roleSummary('fr', ts(OPEN_ADMIN));
  assert.match(open.rights, /^La liste des administrateurs est vide/);
  assert.match(open.hint ?? '', /Réglages › Chat et commandes › Administrateurs/);
});

test('refused settings notice', () => {
  assert.equal(settingsNotice('fr', OWNER), null);
  assert.equal(settingsNotice('fr', ts(LISTED_ADMIN)), null);
  const member = settingsNotice('fr', ts());
  assert.equal(member?.text, 'Les réglages du bot sont réservés aux administrateurs du bot.');
  assert.match(member?.detail ?? '', /^Pour devenir administrateur, ton identifiant doit figurer dans Réglages › Chat et commandes › Administrateurs\./);
  const open = settingsNotice('fr', ts(OPEN_ADMIN));
  assert.match(open?.text ?? '', /^La liste des administrateurs est vide/);
  assert.match(open?.detail ?? '', /connecte-toi une fois par mot de passe administrateur et ajoute ton identifiant/);
});

test('an administrator signed in through TeamSpeak stays in the list', () => {
  const me = ts({ ...LISTED_ADMIN, uid: 'merlin=' });
  assert.equal(keepSelfError('fr', 'arthur=\nmerlin=', me), null);
  assert.equal(keepSelfError('fr', '  merlin=  \r\n', me), null, 'surrounding spaces ignored');
  assert.match(keepSelfError('fr', 'arthur=', me) ?? '', /^Ton identifiant doit rester dans la liste/);
  assert.ok(keepSelfError('fr', '', me), 'clearing the list removes it too');
  assert.ok(keepSelfError('fr', 'MERLIN=', me), 'exact comparison');
  // The password can remove anyone.
  assert.equal(keepSelfError('fr', '', OWNER), null);
});

test('English texts', () => {
  const me = ts({ in_channel: false, channel_id: 8, channel_name: 'Dungeon' });
  assert.deepEqual(accessNotice('en', me, 'Tavern', true), {
    text: 'Join the channel "Tavern" in TeamSpeak to interact with the music.',
    detail: 'You are in "Dungeon".',
    urgent: false,
  });
  assert.equal(accessNotice('en', { ...me, channel_name: null }, null, true)?.text, "Join the bot's channel in TeamSpeak to interact with the music.");
  assert.equal(gameNotice('en', brief()), 'Blind test in progress: round 3/10.');
  assert.equal(gameNotice('en', brief({ phase: 'lobby', round: 0 })), 'Blind test: the game is about to start.');
  assert.equal(hiddenQueueText('en', 0), 'The queue will resume after the blind test.');
  assert.equal(hiddenQueueText('en', 1), '1 track will resume after the blind test.');
  assert.equal(hiddenQueueText('en', 1250), '1,250 tracks will resume after the blind test.');
  assert.deepEqual(roleBadge('en', OWNER), { label: 'Password', tone: 'muted' });
  assert.equal(meLabel('en', OWNER), 'Logged in with the administrator password');
  assert.equal(meLabel('en', ts({ role: 'admin' })), 'Logged in as Merlin (bot administrator)');
  assert.equal(roleLabel('en', ts()), 'Member');
  assert.equal(becomeAdmin('en'), 'To become an administrator, your identifier must be listed in Settings › Chat and commands › Administrators.');
  assert.equal(roleSummary('en', ts()).hint, becomeAdmin('en'));
  assert.match(settingsNotice('en', ts(OPEN_ADMIN))?.detail ?? '', /Settings › Chat and commands › Administrators\.$/);
  assert.match(keepSelfError('en', 'arthur=', ts({ ...LISTED_ADMIN, uid: 'merlin=' })) ?? '', /^Your identifier must stay in the list/);
  assert.match(passwordChangeReserved('en'), /administrator password login/);
});

test('the password session is shown under a translated name', () => {
  assert.equal(displayName('fr', OWNER), 'Administrateur');
  assert.equal(displayName('en', OWNER), 'Administrator');
  assert.equal(displayName('en', ts()), 'Merlin');
});

test('every English output is English, every language has the same texts', () => {
  for (const s of walk(messages.en)) assertEnglish(s);
  const all: Me[] = [OWNER, ts(), ts(LISTED_ADMIN), ts(OPEN_ADMIN), ts({ presence: 'absent' }), ts({ presence: 'unknown' }), ts({ in_channel: false })];
  for (const me of all) {
    const s = roleSummary('en', me);
    for (const x of [s.role, s.rights, s.hint ?? '', meLabel('en', me), roleBadge('en', me).label, displayName('en', me)]) assertEnglish(x);
    const n = settingsNotice('en', me);
    if (n) [n.text, n.detail].forEach(assertEnglish);
    const a = accessNotice('en', me, 'Tavern', true);
    if (a) [a.text, a.detail ?? ''].forEach(assertEnglish);
  }
  const keys = (v: unknown): string[] =>
    v && typeof v === 'object' ? Object.entries(v).flatMap(([k, x]) => [k, ...keys(x).map((s) => `${k}.${s}`)]) : [];
  for (const l of LANGS) assert.deepEqual(keys(messages[l]), keys(messages.en), `keys of ${l}`);
});

test('former forms without the language still answer in French (pages not converted yet)', () => {
  assert.equal(hiddenQueueText(2), '2 titres reprendront après le blind test.');
  assert.equal(mod.QUEUE_SET_ASIDE, 'La file est mise de côté pendant le blind test.');
  assert.equal(mod.LYRICS_IN_GAME, 'Pas de paroles pendant un blind test.');
  assert.equal(mod.PLAYLIST_IN_GAME, 'Playlist utilisée par le blind test en cours.');
});
