// Tests for the displayed permissions (lib/perm.ts): node --test lib/perm.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { assertEnglish, walk } from './i18n/testing.ts';
import { messages } from './perm.messages.ts';
import type { BlindBrief, Me, Snapshot } from './types';

// Load the source file directly: Node runs it with the types stripped.
const perm: typeof import('./perm') = await import('./perm' + '.ts');
const {
  canAdminMusic,
  canControl,
  canDislike,
  canEditPlaylist,
  canJoinChannel,
  canSetVolume,
  disabledReason,
  dislikeReason,
  importLinkLimit,
  joinChannelReason,
  lockedLinksNote,
  MAX_LINKS,
  MEMBER_MAX_LINKS,
  playlistEditReason,
  seekReason,
} = perm;

const GAME: BlindBrief = { phase: 'round', round: 3, rounds: 10, launcher: 'Arthur', players: 2, playlists: ['0123456789ab'] };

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

function ts(role: 'admin' | 'member', over: Partial<Me> = {}): Me {
  const admin = role === 'admin';
  const base: Me = {
    kind: 'teamspeak',
    name: 'Merlin',
    uid: 'merlin=',
    role,
    presence: 'present',
    in_channel: true,
    channel_id: 5,
    channel_name: 'Taverne',
    admins_open: false,
    can: { control: true, admin, library: true, settings: admin },
  };
  return { ...base, ...over };
}

function snap(me: Me, blindtest: BlindBrief | null = null, connected = true): Snapshot {
  return {
    version: '1.8.0',
    video: null, video_enabled: false, video_failed: false,
    connected,
    server_name: 'Royaume',
    bot_name: 'WEJDENE',
    channel_id: 5,
    home_channel_id: 5,
    channels: [
      { id: 5, name: 'Taverne', depth: 0, users: ['Merlin'] },
      { id: 8, name: 'Donjon', depth: 0, users: [] },
    ],
    current: null,
    position: 0,
    paused: false,
    seeking: false,
    auto_paused: false,
    away: false,
    volume: 50,
    max_volume: 100,
    loop_mode: 'off',
    queue: [],
    queue_len: 0,
    queue_duration: 0,
    idle: { pause_when_alone: true, stop_when_alone_minutes: 0, return_home_minutes: 0, away_minutes: 0 },
    youtube_blocked: false,
    configured: true,
    public_messages: false,
    listening: ['Merlin'],
    queue_hidden: blindtest !== null,
    blindtest,
    me,
  };
}

const NEEDS = ['control', 'admin', 'library', 'settings'] as const;

test('password: everything allowed outside a game, settings included', () => {
  const s = snap(OWNER);
  assert.ok(canControl(s));
  assert.ok(canAdminMusic(s));
  assert.ok(canJoinChannel(s, 8));
  for (const n of NEEDS) assert.equal(disabledReason('fr', s, n), null);
});

test('listed administrator: settings and resets allowed', () => {
  const s = snap(ts('admin', { in_channel: false, can: { control: false, admin: true, library: true, settings: true } }));
  assert.equal(disabledReason('fr', s, 'settings'), null);
});

test('empty administrator list: settings for the password only', () => {
  const s = snap(ts('admin', { admins_open: true, can: { control: true, admin: true, library: true, settings: false } }));
  assert.ok(canAdminMusic(s));
  assert.equal(disabledReason('fr', s, 'library'), null);
  assert.equal(disabledReason('fr', s, 'settings'), 'Liste des administrateurs vide : réservé à la connexion par mot de passe administrateur.');
});

test('member in the channel: music yes, administration and settings no', () => {
  const s = snap(ts('member'));
  assert.ok(canControl(s));
  assert.ok(!canAdminMusic(s));
  assert.ok(!canSetVolume(s));
  assert.equal(disabledReason('fr', s, 'control'), null);
  assert.equal(disabledReason('fr', s, 'admin'), 'Réservé aux administrateurs du bot.');
  // Adding playlists: open to everyone.
  assert.equal(disabledReason('fr', s, 'library'), null);
  assert.equal(disabledReason('fr', s, 'settings'), 'Réservé aux administrateurs du bot.');
  assert.ok(!canJoinChannel(s, 5));
  assert.equal(joinChannelReason('fr', s, 5), 'Réservé aux administrateurs du bot.');
});

test("outside the bot's channel: the channel name is given", () => {
  const s = snap(ts('admin', { in_channel: false, channel_id: 8, channel_name: 'Donjon', can: { control: false, admin: true, library: true, settings: true } }));
  assert.ok(!canControl(s));
  assert.equal(disabledReason('fr', s, 'control'), 'Rejoins le canal « Taverne » du bot pour interagir.');
  assert.equal(disabledReason('fr', s, 'admin'), 'Rejoins le canal « Taverne » du bot pour interagir.');
  // The library does not depend on the channel.
  assert.equal(disabledReason('fr', s, 'library'), null);
  // An admin can only bring the bot into their own channel.
  assert.ok(canJoinChannel(s, 8));
  assert.equal(joinChannelReason('fr', s, 8), null);
  assert.ok(!canJoinChannel(s, 5));
  assert.equal(joinChannelReason('fr', s, 5), 'Tu ne peux faire venir le bot que dans ton propre canal.');
});

test('bot offline or person absent', () => {
  const off = snap(ts('member', { presence: 'unknown', in_channel: false, channel_id: null, channel_name: null, can: { control: false, admin: false, library: true, settings: false } }), null, false);
  assert.equal(disabledReason('fr', off, 'control'), "Le bot n'est pas connecté à TeamSpeak.");
  const gone = snap(ts('member', { presence: 'absent', in_channel: false, channel_id: null, channel_name: null, can: { control: false, admin: false, library: true, settings: false } }));
  assert.equal(disabledReason('fr', gone, 'control'), 'TeamSpeak ne te voit plus sur le serveur.');
  const admin = snap(ts('admin', { presence: 'absent', in_channel: false, channel_id: null, channel_name: null, can: { control: false, admin: true, library: true, settings: false } }));
  assert.equal(joinChannelReason('fr', admin, 5), 'TeamSpeak ne te voit plus sur le serveur.');
});

test('unknown bot channel: message without a name', () => {
  const s = snap(ts('member', { in_channel: false, can: { control: false, admin: false, library: true, settings: false } }));
  s.channels = [];
  assert.equal(disabledReason('fr', s, 'control'), 'Rejoins le canal du bot pour interagir.');
});

test('during a game: music blocked, except volume and the game', () => {
  for (const me of [OWNER, ts('admin')]) {
    const s = snap(me, GAME);
    assert.ok(!canControl(s));
    assert.ok(!canAdminMusic(s));
    assert.ok(!canJoinChannel(s, me.channel_id ?? 5));
    assert.ok(canSetVolume(s));
    assert.equal(disabledReason('fr', s, 'control'), 'Blind test en cours.');
    assert.equal(disabledReason('fr', s, 'admin'), 'Blind test en cours.');
    assert.equal(joinChannelReason('fr', s, 5), 'Blind test en cours.');
    assert.equal(disabledReason('fr', s, 'admin', { duringGame: true }), null);
    assert.equal(disabledReason('fr', s, 'control', { duringGame: true }), null);
  }
  const outside = snap(ts('member', { in_channel: false, channel_id: 8, can: { control: false, admin: false, library: true, settings: false } }), GAME);
  assert.equal(disabledReason('fr', outside, 'control', { duringGame: true }), 'Rejoins le canal « Taverne » du bot pour interagir.');
});

test('the reason is null exactly when the right is granted', () => {
  const roles: Me[] = [
    OWNER,
    ts('admin'),
    ts('admin', { admins_open: true, can: { control: true, admin: true, library: true, settings: false } }),
    ts('member'),
  ];
  for (const base of roles) {
    for (const control of [true, false]) {
      for (const game of [null, GAME]) {
        const me: Me = { ...base, in_channel: control, can: { ...base.can, control } };
        const s = snap(me, game);
        assert.equal(disabledReason('fr', s, 'control') === null, canControl(s));
        assert.equal(disabledReason('fr', s, 'admin') === null, canAdminMusic(s));
        assert.equal(disabledReason('fr', s, 'admin', { duringGame: true }) === null, canSetVolume(s));
        assert.equal(disabledReason('fr', s, 'library') === null, me.can.library);
        assert.equal(disabledReason('fr', s, 'settings') === null, me.can.settings);
        for (const ch of [5, 8]) assert.equal(joinChannelReason('fr', s, ch) === null, canJoinChannel(s, ch));
      }
    }
  }
});

test('seek to a line: pause and skip rights, known duration', () => {
  const track = (duration: number | null) => ({ id: 3, title: 'A - B', link: null, duration, requested_by: 'Merlin' });
  const s = snap(ts('member'));
  s.current = track(200);
  assert.equal(seekReason('fr', s), null);
  s.current = track(null);
  assert.equal(seekReason('fr', s), 'Impossible de se déplacer dans un direct ou un titre dont la durée est inconnue.');
  s.current = track(0);
  assert.equal(seekReason('fr', s), 'Impossible de se déplacer dans un direct ou un titre dont la durée est inconnue.');
  const outside = snap(ts('member', { in_channel: false, can: { control: false, admin: false, library: true, settings: false } }));
  outside.current = track(200);
  assert.equal(seekReason('fr', outside), 'Rejoins le canal « Taverne » du bot pour interagir.');
  const game = snap(OWNER, GAME);
  game.current = track(30);
  assert.equal(seekReason('fr', game), 'Blind test en cours.');
  const owner = snap(OWNER);
  owner.current = track(200);
  assert.equal(seekReason('fr', owner), null);
});

test('edit a playlist: administrators and the person who added it', () => {
  // `mine` is computed by the bot for the session: the author's identifier is never sent.
  const mine = { added_by: { name: 'Merlin' }, mine: true };
  const theirs = { added_by: { name: 'Arthur' }, mine: false };
  const legacy = { added_by: null, mine: false };
  // Member, even outside the bot's channel: only their own.
  for (const me of [ts('member'), ts('member', { in_channel: false, channel_id: 8, can: { control: false, admin: false, library: true, settings: false } })]) {
    const s = snap(me);
    assert.equal(playlistEditReason('fr', s, mine), null);
    assert.equal(playlistEditReason('fr', s, theirs), 'Réservé aux administrateurs du bot et à Arthur, qui a ajouté cette playlist.');
    assert.equal(playlistEditReason('fr', s, legacy), 'Réservé aux administrateurs du bot.');
  }
  // Admins (including with an empty list) and the password session: all of them, even old ones.
  const admins = [OWNER, ts('admin'), ts('admin', { admins_open: true, can: { control: true, admin: true, library: true, settings: false } })];
  for (const me of admins) {
    for (const p of [mine, theirs, legacy]) assert.equal(playlistEditReason('fr', snap(me), p), null);
  }
  // The reason is null exactly when editing is allowed.
  for (const me of [...admins, ts('member')]) {
    for (const p of [mine, theirs, legacy]) assert.equal(playlistEditReason('fr', snap(me), p) === null, canEditPlaylist(snap(me), p));
  }
  // A playlist without a known author is never "their own".
  assert.ok(!canEditPlaylist(snap(ts('member')), { added_by: null, mine: true }));
});

test('links already in the library: the reason follows whether the author is known', () => {
  const theirs = { added_by: { name: 'Perceval' } };
  const legacy = { added_by: null };
  assert.equal(lockedLinksNote('fr', []), null);
  // An old playlist (without an author) is not presented as « ajoutée par quelqu’un d’autre ».
  for (const list of [[legacy], [legacy, legacy]]) {
    const n = lockedLinksNote('fr', list)!;
    assert.doesNotMatch(n.note + n.title, /quelqu’un d’autre|d’autres personnes/);
    assert.match(n.note, /seuls les administrateurs du bot/);
  }
  assert.match(lockedLinksNote('fr', [theirs, theirs])!.note, /^2 liens .* ajoutés par quelqu’un d’autre/);
  assert.match(lockedLinksNote('fr', [theirs])!.title, /ajoutée par quelqu’un d’autre/);
  const mixed = lockedLinksNote('fr', [theirs, legacy])!;
  assert.doesNotMatch(mixed.note + mixed.title, /quelqu’un d’autre|d’autres personnes/);
  assert.match(mixed.note, /^2 liens .* quand elle est connue/);
});

test('links per import: 5 for a member, 20 for an administrator', () => {
  assert.equal(importLinkLimit(snap(ts('member'))), MEMBER_MAX_LINKS);
  assert.equal(MEMBER_MAX_LINKS, 5);
  assert.equal(importLinkLimit(snap(ts('admin'))), MAX_LINKS);
  assert.equal(importLinkLimit(snap(OWNER)), 20);
});

test('English reasons', () => {
  const outside = snap(ts('admin', { in_channel: false, channel_id: 8, channel_name: 'Dungeon', can: { control: false, admin: true, library: true, settings: true } }));
  assert.equal(disabledReason('en', outside, 'control'), 'Join the bot\'s channel "Taverne" to interact.');
  assert.equal(joinChannelReason('en', outside, 5), 'You can only bring the bot to your own channel.');
  const member = snap(ts('member'));
  assert.equal(disabledReason('en', member, 'admin'), 'Reserved for bot administrators.');
  assert.equal(disabledReason('en', snap(OWNER, GAME), 'control'), 'Blind test in progress.');
  const open = snap(ts('admin', { admins_open: true, can: { control: true, admin: true, library: true, settings: false } }));
  assert.equal(disabledReason('en', open, 'settings'), 'Empty administrator list: reserved for the administrator password login.');
  assert.equal(playlistEditReason('en', member, { added_by: { name: 'Arthur' }, mine: false }), 'Reserved for bot administrators and Arthur, who added this playlist.');
  member.current = { id: 3, title: 'A - B', link: null, duration: null, requested_by: 'Merlin' };
  assert.equal(seekReason('en', member), 'Cannot seek in a live stream or in a track of unknown length.');
  assert.match(lockedLinksNote('en', [{ added_by: { name: 'Perceval' } }, { added_by: { name: 'Perceval' } }])!.note, /^2 links .* added by someone else/);
});

test('every English reason is English', () => {
  for (const s of walk(messages.en)) assertEnglish(s);
  const theirs = { added_by: { name: 'Perceval' } };
  const legacy = { added_by: null };
  for (const list of [[theirs], [theirs, theirs], [legacy], [legacy, legacy], [theirs, legacy]]) {
    const n = lockedLinksNote('en', list)!;
    assertEnglish(n.note);
    assertEnglish(n.title);
  }
  const s = snap(ts('member', { presence: 'unknown', in_channel: false, can: { control: false, admin: false, library: false, settings: false } }), null, false);
  for (const need of NEEDS) assertEnglish(disabledReason('en', s, need) ?? '');
});

test('remove the current track from its playlist: control and the right to edit that playlist', () => {
  const origin = (added_by: string | null, mine: boolean) => ({ id: '0123456789ab', name: 'Taverne', added_by: added_by ? { name: added_by } : null, mine });
  const member = snap(ts('member'));
  // Track added by hand: nothing to remove it from, no button.
  assert.equal(canDislike(member), false);
  assert.equal(dislikeReason('fr', member), null);
  member.origin = origin('Merlin', true);
  assert.equal(canDislike(member), true);
  assert.equal(dislikeReason('fr', member), null);
  // A playlist this member may not edit: no button at all.
  member.origin = origin('Perceval', false);
  assert.equal(canDislike(member), false);
  member.origin = origin(null, false);
  assert.equal(canDislike(member), false);
  // Administrators and the password session: any playlist.
  for (const me of [OWNER, ts('admin')]) {
    const s = snap(me);
    s.origin = origin('Perceval', false);
    assert.equal(canDislike(s), true);
    assert.equal(dislikeReason('fr', s), null);
  }
  // Shown but disabled, like skipping: outside the bot's channel, during a game.
  const outside = snap(ts('member', { in_channel: false, can: { control: false, admin: false, library: true, settings: false } }));
  outside.origin = origin('Merlin', true);
  assert.equal(canDislike(outside), true);
  assert.equal(dislikeReason('fr', outside), 'Rejoins le canal « Taverne » du bot pour interagir.');
  const game = snap(OWNER, GAME);
  game.origin = origin('Merlin', true);
  assert.equal(dislikeReason('fr', game), 'Blind test en cours.');
});
