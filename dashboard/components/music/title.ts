/** Splits "Artist - Title" (dash surrounded by spaces); otherwise everything is the title. */
export function splitTitle(full: string): { artist: string | null; song: string } {
  const m = full.match(/^(.+?)\s+[-–—]\s+(.+)$/);
  if (m && m[1].length <= 80) return { artist: m[1].trim(), song: m[2].trim() };
  return { artist: null, song: full };
}

/** Describes what the add-track box received (link or search), for its label. */
export function describeInput(
  q: string,
): { label: string; kind: 'youtube' | 'spotify' | 'apple' | 'soundcloud' | 'link' | 'search' } | null {
  const v = q.trim();
  if (!v) return null;
  if (/^https?:\/\/(www\.|m\.|music\.)?(youtube\.com|youtu\.be)\//i.test(v)) {
    return { label: /[?&]list=/.test(v) ? 'Playlist YouTube' : 'Lien YouTube', kind: 'youtube' };
  }
  if (/^(https?:\/\/open\.spotify\.com\/|spotify:)/i.test(v)) {
    return { label: /playlist|album/i.test(v) ? 'Playlist / album Spotify' : 'Titre Spotify', kind: 'spotify' };
  }
  if (/^https?:\/\/(music|itunes)\.apple\.com\//i.test(v)) {
    return { label: /playlist|album/i.test(v) ? 'Playlist / album Apple Music' : 'Titre Apple Music', kind: 'apple' };
  }
  if (/^https?:\/\/(www\.|m\.|on\.)?soundcloud\.com\//i.test(v))
    return { label: 'Lien SoundCloud', kind: 'soundcloud' };
  if (/^https?:\/\//i.test(v)) return { label: 'Lien direct', kind: 'link' };
  return { label: 'Recherche', kind: 'search' };
}
