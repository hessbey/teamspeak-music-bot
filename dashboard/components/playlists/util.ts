// Helpers for the Playlists page: analysis of pasted links, relative dates, search.
// Loaded by Node tests (util.test.ts): runtime imports keep a relative path and their `.ts`.

import { safeHref } from '../../lib/api.ts';
import { LOCALES, type Lang } from '../../lib/i18n/core.ts';
import type { PlaylistSource, PlaylistSummary } from '../../lib/types';
import { messages } from './messages.ts';

export interface LinkLine {
  /** Link as it will be sent (BBCode removed, https:// added if needed). */
  url: string;
  /** Original text in the input area (given back as is if it is not imported). */
  raw: string;
  /** Line number (from 0) in the text. */
  line: number;
  /** null: not a recognised link. */
  source: PlaylistSource | null;
  /** The link seems to point to a single track (video, song) rather than a playlist. */
  single: boolean;
  duplicate: boolean;
  /** https:// was added automatically. */
  fixed: boolean;
  /** YouTube video opened inside a playlist (watch?v=…&list=…): the bot imports the whole playlist. */
  videoInList: boolean;
  /** Comparison key (duplicates, links already in the library). */
  key: string;
}

/** Same detection as the bot (src/library.rs, source_of). */
export function detectSource(url: string): PlaylistSource | null {
  const l = url.toLowerCase();
  if (l.startsWith('spotify:')) return 'spotify';
  if (!/^https?:\/\//.test(l)) return null;
  if (l.includes('youtube.com/') || l.includes('youtu.be/')) return 'youtube';
  if (l.includes('spotify.com/') || l.includes('spotify.link/')) return 'spotify';
  if (l.includes('music.apple.com/') || l.includes('itunes.apple.com/')) return 'apple';
  if (l.includes('soundcloud.com/')) return 'soundcloud';
  return 'autre';
}

function looksSingle(url: string, source: PlaylistSource | null): boolean {
  const l = url.toLowerCase();
  switch (source) {
    case 'youtube':
      // On import, the bot turns any link carrying list= (except "RD…" mixes) into the playlist page
      // (src/library.rs, canonical_url): the whole playlist is imported.
      if (l.includes('/playlist') || youtubeListId(url)) return false;
      // "RD…" mix or single video: a single track (src/resolve.rs, is_youtube_video_in_list).
      return l.includes('list=') || l.includes('watch?') || l.includes('youtu.be/') || l.includes('/shorts/') || l.includes('/live/');
    case 'spotify':
      return l.includes('/track/') || l.startsWith('spotify:track:');
    case 'apple':
      return l.includes('/song/') || /[?&]i=\d/.test(l);
    case 'soundcloud':
      return !l.includes('/sets/') && !l.includes('/likes') && /soundcloud\.com\/[^/?#]+\/[^/?#]+/.test(l);
    default:
      return false;
  }
}

/** Playlist identifier of a YouTube link, read like canonical_url (src/library.rs): first
 *  list= parameter, up to "#". null if it is empty, invalid or an "RD…" mix. */
function youtubeListId(url: string): string | null {
  const kv = url.split(/[?&]/).find((p) => p.startsWith('list='));
  const id = kv?.slice(5).split('#')[0] ?? '';
  return id && !id.startsWith('RD') && /^[A-Za-z0-9_-]+$/.test(id) ? id : null;
}

/** Spotify links recognised by the bot (src/spotify/mod.rs, parse_link). */
const SPOTIFY_WEB =
  /^(?:https?:\/\/)?(?:open|play)\.spotify\.com\/(?:intl-[a-z]{2}(?:-[a-z]{2})?\/)?(?:embed\/)?(track|album|playlist|artist|episode|show)\/([A-Za-z0-9]{22})(?:[/?#].*)?$/i;
const SPOTIFY_URI = /^spotify:(track|album|playlist|artist|episode|show):([A-Za-z0-9]{22})$/i;

/** Apple Music links recognised by the bot (src/apple.rs, parse_link). */
const APPLE_LINK =
  /^https?:\/\/(?:music|itunes|geo\.music)\.apple\.com\/[a-z]{2}\/(playlist|album|song)\/(?:[^/?#]+\/)?([A-Za-z0-9.-]+)\/?(?:\?[^#]*)?(?:#.*)?$/i;

function isAppleLink(url: string): boolean {
  const m = APPLE_LINK.exec(url);
  // A /song/ link must end with a numeric identifier.
  return !!m && (m[1].toLowerCase() !== 'song' || /^\d+$/.test(m[2]));
}

/** Form in which the bot stores the link of an imported playlist (src/library.rs,
 *  canonical_url): this is what is compared with the library's playlists. */
function canonicalUrl(raw: string): string {
  const url = raw.trim();
  const sp = SPOTIFY_WEB.exec(url) ?? SPOTIFY_URI.exec(url);
  if (sp) return `https://open.spotify.com/${sp[1].toLowerCase()}/${sp[2]}`;
  const l = url.toLowerCase();
  if (l.includes('youtube.com/') || l.includes('youtu.be/')) {
    // list=ID → playlist page (except automatic "RD…" mixes, which belong to a single video).
    const list = youtubeListId(url);
    if (list) return `https://www.youtube.com/playlist?list=${list}`;
  }
  if (isAppleLink(url)) {
    // Without the share parameters, except "i=" (a specific track of an album).
    const q = url.indexOf('?');
    if (q < 0) return url;
    const keep = url
      .slice(q + 1)
      .split('&')
      .filter((kv) => kv.startsWith('i='));
    return keep.length ? `${url.slice(0, q)}?${keep.join('&')}` : url.slice(0, q);
  }
  return url.split('#')[0];
}

/** Domains recognised even without "https://" in front. */
const BARE_DOMAIN =
  /^(?:(?:www|m|music)\.)?(?:youtube\.com|youtu\.be|(?:open\.)?spotify\.com|spotify\.link|music\.apple\.com|itunes\.apple\.com|(?:on\.)?soundcloud\.com)\//i;

/** Removes TeamSpeak BBCode ([URL]…[/URL], [URL=…]text[/URL]), like clean_input on the bot side. */
export function stripBBCode(s: string): string {
  return s
    .replace(/\[url=([^\]]+)\][\s\S]*?\[\/url\]/gi, (_, u: string) => u.replace(/^["']|["']$/g, ''))
    .replace(/\[\/?url\]/gi, '');
}

/** Tracking parameters with no effect on the content (share links). */
const NOISE_PARAMS = /^(si|feature|pp|ab_channel|index|t|nd|pi|context|ref|fbclid|igshid|utm_.*)$/i;

/** Comparison key: form stored by the bot, then normalised scheme and host, and share
 *  parameters removed. The path and identifiers keep their case (they are case-sensitive). */
export function linkKey(raw: string): string {
  const url = canonicalUrl(raw);
  if (/^spotify:/i.test(url)) return 'spotify:' + url.slice(8);
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return url;
  }
  const host = u.hostname.toLowerCase().replace(/^(www|m)\./, '');
  const authority = u.port ? `${host}:${u.port}` : host;
  let path = u.pathname.replace(/\/+$/, '');
  const params: string[] = [];
  if (host === 'spotify.com' || host.endsWith('.spotify.com')) {
    path = path.replace(/^\/intl-[a-z-]+/i, '');
  } else {
    u.searchParams.forEach((v, k) => {
      if (!NOISE_PARAMS.test(k)) params.push(`${encodeURIComponent(k)}=${encodeURIComponent(v)}`);
    });
    params.sort();
  }
  return `https://${authority}${path}${params.length ? '?' + params.join('&') : ''}`;
}

/** Cleans up a word of the pasted text; returns the link and whether https:// had to be added. */
function asLink(token: string): { url: string; fixed: boolean } | null {
  const t = token.replace(/^[<("'«]+/, '').replace(/[>)"'».,;:!?]+$/, '');
  if (!t) return null;
  if (/^https?:\/\/\S+$/i.test(t)) return { url: t, fixed: false };
  if (/^spotify:[a-z]+:[A-Za-z0-9]+$/i.test(t)) return { url: t, fixed: false };
  if (BARE_DOMAIN.test(t)) return { url: `https://${t}`, fixed: true };
  return null;
}

/** Analyses the pasted text. Each line may contain one or more links (separated by spaces or
 *  commas); a line without any link counts as a single ignored item. */
export function parseLinks(text: string): LinkLine[] {
  const seen = new Set<string>();
  const out: LinkLine[] = [];
  text.split('\n').forEach((rawLine, line) => {
    const clean = stripBBCode(rawLine).trim();
    if (!clean) return;
    let found = false;
    for (const token of clean.split(/[\s,;]+/)) {
      const link = asLink(token);
      if (!link) continue;
      found = true;
      const source = detectSource(link.url);
      const single = looksSingle(link.url, source);
      const key = linkKey(link.url);
      const raw = link.fixed ? link.url.slice(8) : link.url;
      out.push({
        url: link.url,
        raw,
        line,
        source,
        single,
        duplicate: seen.has(key),
        fixed: link.fixed,
        videoInList: source === 'youtube' && !link.url.toLowerCase().includes('/playlist') && youtubeListId(link.url) !== null,
        key,
      });
      seen.add(key);
    }
    if (!found) {
      out.push({ url: clean, raw: rawLine.trim(), line, source: null, single: false, duplicate: false, fixed: false, videoInList: false, key: '' });
    }
  });
  return out;
}

/** First letter in upper case (except tool names written in lower case, like yt-dlp). */
export function upperFirst(s: string): string {
  if (!s || /^(yt-dlp|ffmpeg|https?:)/i.test(s)) return s;
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Bot error message, formatted for a toast: `failed` (the sentence saying what failed, in the
 *  viewer's language), then the bot's reason: "Could not resync "X". The playlist is private." */
export function errorText(failed: string, e: unknown): string {
  let msg = e instanceof Error ? e.message.trim() : '';
  if (!msg) return failed;
  if (!/[.!?…)]$/.test(msg)) msg += '.';
  return `${failed} ${upperFirst(msg)}`;
}

const rtfs = new Map<Lang, Intl.RelativeTimeFormat>();

/** "just now", "3 hours ago", "yesterday", "2 months ago"… (en); "à l’instant", "il y a 3 heures",
 *  "hier"… (fr). */
export function fmtAgo(lang: Lang, unixSecs: number, nowSecs = Date.now() / 1000): string {
  let rtf = rtfs.get(lang);
  if (!rtf) {
    rtf = new Intl.RelativeTimeFormat(LOCALES[lang], { numeric: 'auto' });
    rtfs.set(lang, rtf);
  }
  const d = unixSecs - nowSecs;
  const a = Math.abs(d);
  if (a < 45) return messages[lang].justNow;
  if (a < 3600) return rtf.format(Math.round(d / 60), 'minute');
  if (a < 86400) return rtf.format(Math.round(d / 3600), 'hour');
  if (a < 86400 * 30) return rtf.format(Math.round(d / 86400), 'day');
  if (a < 86400 * 365) return rtf.format(Math.round(d / (86400 * 30)), 'month');
  return rtf.format(Math.round(d / (86400 * 365)), 'year');
}

/** Lower case without accents, for a tolerant search. */
export function fold(s: string): string {
  return s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
}

export type SortKey = 'updated' | 'name' | 'count' | 'duration' | 'imported';

/** Sort orders, in the order of the menu (labels: messages.ts, `sort`). */
export const SORT_KEYS: readonly SortKey[] = ['updated', 'imported', 'name', 'count', 'duration'];

const collators = new Map<Lang, Intl.Collator>();

export function sortPlaylists(lang: Lang, list: PlaylistSummary[], key: SortKey): PlaylistSummary[] {
  let collator = collators.get(lang);
  if (!collator) {
    collator = new Intl.Collator(LOCALES[lang], { sensitivity: 'base', numeric: true });
    collators.set(lang, collator);
  }
  const l = [...list];
  switch (key) {
    case 'name':
      return l.sort((a, b) => collator.compare(a.name, b.name));
    case 'count':
      return l.sort((a, b) => b.count - a.count || collator.compare(a.name, b.name));
    case 'duration':
      return l.sort((a, b) => b.duration - a.duration || collator.compare(a.name, b.name));
    case 'imported':
      return l.sort((a, b) => b.imported_at - a.imported_at);
    default:
      return l.sort((a, b) => b.updated_at - a.updated_at);
  }
}

/** Readable total duration, empty if unknown: "3 h 5 min" (en), "3 h 05" (fr). */
export function fmtTotal(lang: Lang, secs: number): string {
  if (!secs || secs <= 0) return '';
  const t = messages[lang].total;
  if (secs < 60) return t.underMinute;
  const mins = Math.round(secs / 60);
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (h === 0) return t.minutes(m);
  if (h >= 24) return t.days(Math.floor(h / 24), h % 24);
  return t.hours(h, m);
}

/** Clickable link to the source: https as is, or a Spotify URI converted to an open.spotify.com link. */
export function sourceHref(url: string | null | undefined): string | undefined {
  if (!url) return undefined;
  const m = /^spotify:(?:user:[^:]+:)?(playlist|album|track|artist|show|episode):([A-Za-z0-9]+)$/i.exec(url.trim());
  return safeHref(m ? `https://open.spotify.com/${m[1].toLowerCase()}/${m[2]}` : url);
}

/** The playlist can be updated from its source (it has an original link): the Refresh button, and
 *  the note that removed tracks stay out of those updates. */
export function updatesFromSource(p: Pick<PlaylistSummary, 'source_url'>): boolean {
  return !!p.source_url;
}
