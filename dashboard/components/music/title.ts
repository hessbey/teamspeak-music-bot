import type { Lang } from '../../lib/i18n/core.ts';
import { musicMessages } from './messages.ts';

/** Splits "Artist - Title" (dash surrounded by spaces); otherwise everything is the title. */
export function splitTitle(full: string): { artist: string | null; song: string } {
  const m = full.match(/^(.+?)\s+[-–—]\s+(.+)$/);
  if (m && m[1].length <= 80) return { artist: m[1].trim(), song: m[2].trim() };
  return { artist: null, song: full };
}

/** Describes what the add-track box received (link or search), for its label. */
export function describeInput(
  lang: Lang,
  q: string,
): { label: string; kind: 'youtube' | 'spotify' | 'apple' | 'soundcloud' | 'link' | 'search' } | null {
  const t = musicMessages(lang).input;
  const v = q.trim();
  if (!v) return null;
  if (/^https?:\/\/(www\.|m\.|music\.)?(youtube\.com|youtu\.be)\//i.test(v)) {
    return { label: /[?&]list=/.test(v) ? t.youtubePlaylist : t.youtubeLink, kind: 'youtube' };
  }
  if (/^(https?:\/\/open\.spotify\.com\/|spotify:)/i.test(v)) {
    return { label: /playlist|album/i.test(v) ? t.spotifyList : t.spotifyTrack, kind: 'spotify' };
  }
  if (/^https?:\/\/(music|itunes)\.apple\.com\//i.test(v)) {
    return { label: /playlist|album/i.test(v) ? t.appleList : t.appleTrack, kind: 'apple' };
  }
  if (/^https?:\/\/(www\.|m\.|on\.)?soundcloud\.com\//i.test(v))
    return { label: t.soundcloudLink, kind: 'soundcloud' };
  if (/^https?:\/\//i.test(v)) return { label: t.directLink, kind: 'link' };
  return { label: t.search, kind: 'search' };
}
