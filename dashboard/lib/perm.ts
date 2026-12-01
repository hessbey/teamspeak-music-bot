// Permissions of the logged-in person, as computed by the bot (`me.can`, `me.channel_id`) and
// depending on the blind test in progress. Denied controls stay visible but disabled, with the
// reason in a tooltip; the bot re-checks every action anyway. Reasons are in the viewer's language
// (`lang`, first parameter).

import { isLang, type Lang } from './i18n/core.ts';
import { messages } from './perm.messages.ts';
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

/** Reasons in every language (lib/perm.messages.ts). */
export { messages as permMessages, type PermMessages } from './perm.messages.ts';

// ---------- Transition ----------
// Pages not converted yet still call these helpers without the language (former signatures) and
// get French, as before. Those forms are marked deprecated; once every caller passes the
// language, delete them, `withLang` and BLIND_TEST_RUNNING: the type check then lists any caller
// left behind.

/** Arguments with or without the language first; without it, French. */
type LangArgs<T extends unknown[]> = [Lang, ...T] | T;
function withLang<T extends unknown[]>(args: LangArgs<T>): [Lang, ...T] {
  return isLang(args[0]) ? (args as [Lang, ...T]) : ['fr', ...(args as T)];
}

/** @deprecated Use `permMessages[lang].blindTestRunning`. */
export const BLIND_TEST_RUNNING = messages.fr.blindTestRunning;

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
export function joinChannelHint(lang: Lang, s: Snapshot): string {
  return messages[lang].joinChannel(botChannelName(s));
}

/** Why `me.can.control` is false (bot offline, user not on the server, not in the channel). */
function controlReason(lang: Lang, s: Snapshot): string | null {
  const me = s.me;
  const t = messages[lang];
  if (me.can.control) return null;
  if (!s.connected || me.presence === 'unknown') return t.botOffline;
  if (me.presence === 'absent') return t.tsAbsent;
  if (!me.in_channel) return joinChannelHint(lang, s);
  // The bot refuses for an unknown reason (state not up to date yet): most likely case.
  return t.botOffline;
}

/**
 * Why a control is disabled, or null if it is allowed.
 * Null exactly when the matching permission is granted: `canControl` (control),
 * `canAdminMusic` (admin), `me.can.library`, `me.can.settings`; with `duringGame`,
 * a running game is not a reason to refuse (`canSetVolume` for admin).
 */
export function disabledReason(lang: Lang, s: Snapshot, need: Need, opts?: ReasonOptions): string | null;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function disabledReason(s: Snapshot, need: Need, opts?: ReasonOptions): string | null;
export function disabledReason(...args: LangArgs<[Snapshot, Need, ReasonOptions?]>): string | null {
  const [lang, s, need, opts = {}] = withLang(args);
  const me = s.me;
  const t = messages[lang];
  const game = !opts.duringGame && s.blindtest !== null;
  switch (need) {
    case 'control':
      if (game) return t.blindTestRunning;
      return controlReason(lang, s);
    case 'admin':
      if (game) return t.blindTestRunning;
      if (!me.can.admin) return t.adminOnly;
      return controlReason(lang, s);
    case 'library':
      return me.can.library ? null : t.adminOnly;
    case 'settings':
      if (me.can.settings) return null;
      if (me.kind === 'teamspeak' && me.admins_open) return t.settingsOpenList;
      return me.kind === 'teamspeak' ? t.adminOnly : t.passwordOnly;
  }
}

/** Why seeking in the current track is not possible (karaoke lines not clickable), or null:
 *  same permissions as pause and skip, plus a known duration. */
export function seekReason(lang: Lang, s: Snapshot): string | null;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function seekReason(s: Snapshot): string | null;
export function seekReason(...args: LangArgs<[Snapshot]>): string | null {
  const [lang, s] = withLang(args);
  const denied = disabledReason(lang, s, 'control');
  if (denied) return denied;
  const d = s.current?.duration;
  return d != null && d > 0 ? null : messages[lang].notSeekable;
}

/** Maximum number of links the API accepts in a single import; for a member: src/library.rs,
 *  MAX_MEMBER_LINKS. */
export const MAX_LINKS = 20;
export const MEMBER_MAX_LINKS = 5;

/** Number of links an import may contain for this person. */
export const importLinkLimit = (s: Snapshot) => (s.me.can.admin ? MAX_LINKS : MEMBER_MAX_LINKS);

/** Editing a playlist reserved to others: names the person who added it. */
export const adderOnly = (lang: Lang, name: string) => messages[lang].adderOnly(name);

type EditablePlaylist = Pick<PlaylistSummary, 'added_by' | 'mine'>;

/** Rename, delete or update this playlist (src/library.rs, may_edit): admins and the password
 *  session, or the person who added it (`mine`, computed by the bot for the session). A playlist
 *  without a known author is left to admins. */
export function canEditPlaylist(s: Snapshot, p: EditablePlaylist): boolean {
  return s.me.can.admin || (p.mine && !!p.added_by);
}

/** Why this playlist cannot be edited, or null (see `canEditPlaylist`). */
export function playlistEditReason(lang: Lang, s: Snapshot, p: EditablePlaylist): string | null;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function playlistEditReason(s: Snapshot, p: EditablePlaylist): string | null;
export function playlistEditReason(...args: LangArgs<[Snapshot, EditablePlaylist]>): string | null {
  const [lang, s, p] = withLang(args);
  if (canEditPlaylist(s, p)) return null;
  return p.added_by ? adderOnly(lang, p.added_by.name) : messages[lang].adminOnly;
}

/** Note under the import field, and the button tooltip. */
export interface LockedNote {
  note: string;
  title: string;
}

/** Several pasted links whose playlist is already in the library and cannot be updated by this
 *  person: warning note, plus the button tooltip when all of them are. `locked`: those playlists
 *  (with or without a known author). */
export function lockedLinksNote(lang: Lang, locked: Pick<PlaylistSummary, 'added_by'>[]): LockedNote | null;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function lockedLinksNote(locked: Pick<PlaylistSummary, 'added_by'>[]): LockedNote | null;
export function lockedLinksNote(...args: LangArgs<[Pick<PlaylistSummary, 'added_by'>[]]>): LockedNote | null {
  const [lang, locked] = withLang(args);
  const n = locked.length;
  if (n === 0) return null;
  const t = messages[lang].locked;
  const known = locked.filter((p) => p.added_by).length;
  // Playlists without a known author: admins only.
  if (known === 0) return n > 1 ? t.noAuthorMany(n) : t.noAuthorOne;
  if (known === n) return n > 1 ? t.othersMany(n) : t.othersOne;
  // Mixed: some have a known author, others do not.
  return t.mixed(n);
}

/** Why the "bring the bot here" button is disabled for this channel, or null (see
 *  `canJoinChannel`). */
export function joinChannelReason(lang: Lang, s: Snapshot, channelId: number): string | null;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function joinChannelReason(s: Snapshot, channelId: number): string | null;
export function joinChannelReason(...args: LangArgs<[Snapshot, number]>): string | null {
  const [lang, s, channelId] = withLang(args);
  const t = messages[lang];
  if (s.blindtest) return t.blindTestRunning;
  if (s.me.role === 'owner') return null;
  if (!s.me.can.admin) return t.adminOnly;
  if (channelId === s.me.channel_id) return null;
  if (!s.connected || s.me.presence === 'unknown') return t.botOffline;
  return s.me.channel_id === null ? t.tsAbsent : t.ownChannelOnly;
}
