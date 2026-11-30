// Permissions of the logged-in person, as computed by the bot (`me.can`, `me.channel_id`) and
// depending on the blind test in progress. Denied controls stay visible but disabled, with the
// reason in a tooltip; the bot re-checks every action anyway.

import type { PlaylistSummary, Snapshot } from './types';

/** What a control requires: controlling the music, an admin-only music action, adding playlists
 *  to the library (any session), or changing the bot's settings (and resetting stats and the
 *  leaderboard: password session or listed admin). Editing an existing playlist:
 *  `playlistEditReason`. */
export type Need = 'control' | 'admin' | 'library' | 'settings';

export interface ReasonOptions {
  /** Control allowed during a blind test (volume, blind test page). */
  duringGame?: boolean;
}

export const BLIND_TEST_RUNNING = 'Blind test en cours.';
export const ADMIN_ONLY = 'Réservé aux administrateurs du bot.';
export const PASSWORD_ONLY = 'Réservé à la connexion par mot de passe administrateur.';
/** Settings denied when the admin list is empty (everyone is an admin for chat commands). */
export const SETTINGS_OPEN_LIST =
  'Liste des administrateurs vide : réservé à la connexion par mot de passe administrateur.';
export const BOT_OFFLINE = "Le bot n'est pas connecté à TeamSpeak.";
export const TS_ABSENT = 'TeamSpeak ne te voit plus sur le serveur.';
export const OWN_CHANNEL_ONLY = 'Tu ne peux faire venir le bot que dans ton propre canal.';
export const NOT_SEEKABLE = 'Impossible de se déplacer dans un direct ou un titre dont la durée est inconnue.';

/** Control the music (playback, queue, adding tracks). */
export const canControl = (s: Snapshot) => s.me.can.control && !s.blindtest;

/** Admin music actions (stop, clear the queue, replace the queue). */
export const canAdminMusic = (s: Snapshot) => s.me.can.admin && s.me.can.control && !s.blindtest;

/** Volume: an admin action, the only one allowed during a game. */
export const canSetVolume = (s: Snapshot) => s.me.can.admin && s.me.can.control;

/** Bring the bot into a channel: the password session anywhere, an admin into their own channel. */
export const canJoinChannel = (s: Snapshot, channelId: number) =>
  !s.blindtest && (s.me.role === 'owner' || (s.me.can.admin && channelId === s.me.channel_id));

/** Name of the bot's current channel, if known. */
export function botChannelName(s: Snapshot): string | null {
  return s.channels.find((c) => c.id === s.channel_id)?.name ?? null;
}

/** "Join the channel" message including the bot's channel name. */
export function joinChannelHint(s: Snapshot): string {
  const name = botChannelName(s);
  return name ? `Rejoins le canal « ${name} » du bot pour interagir.` : 'Rejoins le canal du bot pour interagir.';
}

/** Why `me.can.control` is false (bot offline, user not on the server, not in the channel). */
function controlReason(s: Snapshot): string | null {
  const me = s.me;
  if (me.can.control) return null;
  if (!s.connected || me.presence === 'unknown') return BOT_OFFLINE;
  if (me.presence === 'absent') return TS_ABSENT;
  if (!me.in_channel) return joinChannelHint(s);
  // The bot refuses for an unknown reason (state not up to date yet): most likely case.
  return BOT_OFFLINE;
}

/**
 * Why a control is disabled, or null if it is allowed.
 * Null exactly when the matching permission is granted: `canControl` (control),
 * `canAdminMusic` (admin), `me.can.library`, `me.can.settings`; with `duringGame`,
 * a running game is not a reason to refuse (`canSetVolume` for admin).
 */
export function disabledReason(s: Snapshot, need: Need, opts: ReasonOptions = {}): string | null {
  const me = s.me;
  const game = !opts.duringGame && s.blindtest !== null;
  switch (need) {
    case 'control':
      if (game) return BLIND_TEST_RUNNING;
      return controlReason(s);
    case 'admin':
      if (game) return BLIND_TEST_RUNNING;
      if (!me.can.admin) return ADMIN_ONLY;
      return controlReason(s);
    case 'library':
      return me.can.library ? null : ADMIN_ONLY;
    case 'settings':
      if (me.can.settings) return null;
      if (me.kind === 'teamspeak' && me.admins_open) return SETTINGS_OPEN_LIST;
      return me.kind === 'teamspeak' ? ADMIN_ONLY : PASSWORD_ONLY;
  }
}

/** Why seeking in the current track is not possible (karaoke lines not clickable), or null:
 *  same permissions as pause and skip, plus a known duration. */
export function seekReason(s: Snapshot): string | null {
  const denied = disabledReason(s, 'control');
  if (denied) return denied;
  const d = s.current?.duration;
  return d != null && d > 0 ? null : NOT_SEEKABLE;
}

/** Maximum number of links the API accepts in a single import; for a member: src/library.rs,
 *  MAX_MEMBER_LINKS. */
export const MAX_LINKS = 20;
export const MEMBER_MAX_LINKS = 5;

/** Number of links an import may contain for this person. */
export const importLinkLimit = (s: Snapshot) => (s.me.can.admin ? MAX_LINKS : MEMBER_MAX_LINKS);

/** Editing a playlist reserved to others: names the person who added it. */
export const adderOnly = (name: string) => `Réservé aux administrateurs du bot et à ${name}, qui a ajouté cette playlist.`;

type EditablePlaylist = Pick<PlaylistSummary, 'added_by' | 'mine'>;

/** Rename, delete or update this playlist (src/library.rs, may_edit): admins and the password
 *  session, or the person who added it (`mine`, computed by the bot for the session). A playlist
 *  without a known author is left to admins. */
export function canEditPlaylist(s: Snapshot, p: EditablePlaylist): boolean {
  return s.me.can.admin || (p.mine && !!p.added_by);
}

/** Why this playlist cannot be edited, or null (see `canEditPlaylist`). */
export function playlistEditReason(s: Snapshot, p: EditablePlaylist): string | null {
  if (canEditPlaylist(s, p)) return null;
  return p.added_by ? adderOnly(p.added_by.name) : ADMIN_ONLY;
}

/** Several pasted links whose playlist is already in the library and cannot be updated by this
 *  person: warning note, plus the button tooltip when all of them are. `locked`: those playlists
 *  (with or without a known author). */
export function lockedLinksNote(locked: Pick<PlaylistSummary, 'added_by'>[]): { note: string; title: string } | null {
  const n = locked.length;
  if (n === 0) return null;
  const known = locked.filter((p) => p.added_by).length;
  if (known === 0) {
    // Playlists without a known author: admins only.
    return n > 1
      ? {
          note: `${n} liens sont déjà dans la bibliothèque : ils ne seront pas mis à jour (seuls les administrateurs du bot peuvent les mettre à jour).`,
          title: 'Ces playlists sont déjà dans la bibliothèque : seuls les administrateurs du bot peuvent les mettre à jour.',
        }
      : {
          note: 'Un lien est déjà dans la bibliothèque : il ne sera pas mis à jour (seuls les administrateurs du bot peuvent la mettre à jour).',
          title: 'Cette playlist est déjà dans la bibliothèque : seuls les administrateurs du bot peuvent la mettre à jour.',
        };
  }
  if (known === n) {
    return n > 1
      ? {
          note: `${n} liens sont déjà dans la bibliothèque, ajoutés par quelqu’un d’autre : ils ne seront pas mis à jour (réservé aux administrateurs et à la personne qui les a ajoutés).`,
          title: 'Ces playlists sont déjà dans la bibliothèque, ajoutées par d’autres personnes.',
        }
      : {
          note: 'Un lien est déjà dans la bibliothèque, ajouté par quelqu’un d’autre : il ne sera pas mis à jour (réservé aux administrateurs et à la personne qui l’a ajouté).',
          title: 'Cette playlist est déjà dans la bibliothèque, ajoutée par quelqu’un d’autre.',
        };
  }
  // Mixed: some have a known author, others do not.
  return {
    note: `${n} liens sont déjà dans la bibliothèque : ils ne seront pas mis à jour (réservé aux administrateurs et, quand elle est connue, à la personne qui a ajouté la playlist).`,
    title: 'Ces playlists sont déjà dans la bibliothèque : seuls les administrateurs du bot et les personnes qui les ont ajoutées peuvent les mettre à jour.',
  };
}

/** Why « Venir ici » is disabled for this channel, or null (see `canJoinChannel`). */
export function joinChannelReason(s: Snapshot, channelId: number): string | null {
  if (s.blindtest) return BLIND_TEST_RUNNING;
  if (s.me.role === 'owner') return null;
  if (!s.me.can.admin) return ADMIN_ONLY;
  if (channelId === s.me.channel_id) return null;
  if (!s.connected || s.me.presence === 'unknown') return BOT_OFFLINE;
  return s.me.channel_id === null ? TS_ABSENT : OWN_CHANNEL_ONLY;
}
