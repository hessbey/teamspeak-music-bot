// Permission texts shown in the frame and the pages (banners, signed-in person's badge, queue
// set aside, playlists used by the game), in the viewer's language. Pure functions, tested by
// access.test.ts; the permissions themselves come from lib/perm.ts.

import { isLang, type Lang } from '../lib/i18n/core.ts';
import { fmtNumber, isPlural } from '../lib/i18n/format.ts';
import type { BlindBrief, Me } from '../lib/types';
import { messages } from './access.messages.ts';

// ---------- Transition ----------
// Pages not converted yet still use the former French constants and `hiddenQueueText(count)`.
// Those are marked deprecated; once every caller passes the language, delete them: the type
// check then lists any caller left behind.

/** @deprecated Use `lyricsInGame(lang)`. */
export const LYRICS_IN_GAME = messages.fr.lyricsInGame;
/** @deprecated Use `playlistInGameText(lang)`. */
export const PLAYLIST_IN_GAME = messages.fr.playlistInGame;
/** @deprecated Use `queueSetAside(lang)`. */
export const QUEUE_SET_ASIDE = messages.fr.queueSetAside;

/** Lyrics refused by the bot during a game (anti-cheat). */
export const lyricsInGame = (lang: Lang) => messages[lang].lyricsInGame;
/** Playlist drawn by the current game: its tracks cannot be viewed. */
export const playlistInGameText = (lang: Lang) => messages[lang].playlistInGame;
/** The queue from before the game is set aside: it cannot be saved. */
export const queueSetAside = (lang: Lang) => messages[lang].queueSetAside;
/** Where the bot's administrator list is found (Settings › Chat and commands › Administrators). */
export const adminListPlace = (lang: Lang) => messages[lang].adminListPlace;
/** Sentence for a member: how to become an administrator. */
export const becomeAdmin = (lang: Lang) => messages[lang].becomeAdmin(adminListPlace(lang));
/** Password section of Settings for an administrator signed in through TeamSpeak. */
export const passwordChangeReserved = (lang: Lang) => messages[lang].passwordChangeReserved;

/** Name shown for the signed-in person. The bot stores the password session under the name
 *  "Administrateur" (stored data, see src/access.rs, OWNER_NAME): it is shown translated. */
export function displayName(lang: Lang, me: Me): string {
  return me.kind === 'password' ? messages[lang].ownerName : me.name;
}

/** Role name, as displayed. */
export function roleLabel(lang: Lang, me: Me): string {
  return messages[lang].role[me.role];
}

export interface RoleSummary {
  /** Role name (`roleLabel`). */
  role: string;
  /** What the role allows. */
  rights: string;
  /** How to get more, or null. */
  hint: string | null;
}

/** Role and permissions of the signed-in person (header badge, Settings page). */
export function roleSummary(lang: Lang, me: Me): RoleSummary {
  const t = messages[lang].rights;
  const role = roleLabel(lang, me);
  if (me.role === 'owner') return { role, rights: t.owner, hint: null };
  if (me.role === 'member') return { role, rights: t.member, hint: becomeAdmin(lang) };
  if (me.admins_open) return { role, rights: t.open, hint: t.openHint(adminListPlace(lang)) };
  return { role, rights: t.admin, hint: null };
}

/** Notice on the Settings page when settings are denied, or null when they are allowed. */
export function settingsNotice(lang: Lang, me: Me): { text: string; detail: string } | null {
  if (me.can.settings) return null;
  const t = messages[lang].settings;
  if (me.kind === 'teamspeak' && me.admins_open) {
    return { text: t.openText, detail: t.openDetail(adminListPlace(lang)) };
  }
  return { text: t.memberText, detail: t.memberDetail(becomeAdmin(lang)) };
}

export interface AccessNotice {
  /** Main sentence of the banner. */
  text: string;
  /** Optional detail (channel the person is in). */
  detail: string | null;
  /** The session may close: announced right away to screen readers. */
  urgent: boolean;
}

/**
 * Access banner for a TeamSpeak session, or null (password, or nothing to report).
 * `channelPage`: a page that acts on the music (Music, Playlists, Blind test), the only kind
 * where the person is reminded to join the bot's channel.
 */
export function accessNotice(lang: Lang, me: Me, botChannel: string | null, channelPage: boolean): AccessNotice | null {
  if (me.kind !== 'teamspeak') return null;
  const t = messages[lang].presence;
  if (me.presence === 'absent') return { text: t.absent, detail: null, urgent: true };
  if (me.presence === 'unknown') return { text: t.unknown, detail: null, urgent: true };
  if (me.in_channel || !channelPage) return null;
  return {
    text: t.join(botChannel),
    detail: me.channel_name ? t.youAreIn(me.channel_name) : null,
    urgent: false,
  };
}

/** Banner for the current game (pages other than Blind test), or null without a game. */
export function gameNotice(lang: Lang, b: BlindBrief | null): string | null {
  if (!b) return null;
  const t = messages[lang].game;
  if (b.phase === 'lobby' || b.round === 0) return t.starting;
  return t.round(b.round, b.rounds);
}

/** In place of the queue during a game: only the number of tracks set aside. */
export function hiddenQueueText(lang: Lang, count: number): string;
/** @deprecated Pass the viewer's language first: this former form answers in French. */
export function hiddenQueueText(count: number): string;
export function hiddenQueueText(...args: [Lang, number] | [number]): string {
  const [lang, count] = isLang(args[0]) ? (args as [Lang, number]) : (['fr', args[0]] as [Lang, number]);
  const t = messages[lang].hiddenQueue;
  if (count <= 0) return t.none;
  const n = fmtNumber(lang, count);
  return isPlural(lang, count) ? t.many(n) : t.one(n);
}

/** The playlist is drawn by the current game (locked by the bot). */
export function playlistInGame(b: BlindBrief | null, id: string): boolean {
  return !!b && b.playlists.includes(id);
}

/** Role chip of the header badge (short version of `roleLabel`). */
export function roleBadge(lang: Lang, me: Me): { label: string; tone: 'accent' | 'muted' } {
  return { label: messages[lang].badge[me.role], tone: me.role === 'admin' ? 'accent' : 'muted' };
}

/** Full description of the badge (tooltip and screen readers). */
export function meLabel(lang: Lang, me: Me): string {
  const t = messages[lang].me;
  if (me.role === 'owner') return t.owner;
  return t.as(me.name, roleLabel(lang, me).toLowerCase());
}

/** Administrator list as entered (one identifier per line, surrounding spaces ignored):
 *  the identifier of an administrator signed in through TeamSpeak must stay in it. */
export function keepSelfError(lang: Lang, adminsText: string, me: Me): string | null {
  if (me.kind !== 'teamspeak' || !me.uid || !me.can.settings) return null;
  const uid = me.uid.trim();
  const list = adminsText.split(/\r?\n/).map((l) => l.trim());
  return list.includes(uid) ? null : messages[lang].keepSelf;
}
