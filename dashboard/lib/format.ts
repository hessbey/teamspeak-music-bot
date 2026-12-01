// Display formatting (French locale). Being replaced by the language-aware helpers of
// lib/i18n/format.ts: new code uses those; the French ones below stay until every caller has moved.

export function fmtDuration(secs: number | null | undefined): string {
  if (secs == null || !Number.isFinite(secs)) return '';
  const s = Math.max(0, Math.floor(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(r)}` : `${m}:${pad(r)}`;
}

/** Human-readable long duration: « 3 h 25 », « 42 min ». */
export function fmtHours(secs: number): string {
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (h >= 24) {
    const d = Math.floor(h / 24);
    return `${d} j ${h % 24} h`;
  }
  return h > 0 ? `${h} h ${String(m).padStart(2, '0')}` : `${m} min`;
}

const dateFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' });

export function fmtDate(unixSecs: number): string {
  return dateFmt.format(new Date(unixSecs * 1000));
}

export function plural(n: number, one: string, many: string): string {
  return `${n.toLocaleString('fr-FR')} ${n > 1 ? many : one}`;
}

export const SOURCE_LABELS: Record<string, string> = {
  youtube: 'YouTube',
  spotify: 'Spotify',
  apple: 'Apple Music',
  soundcloud: 'SoundCloud',
  file: "File d'attente",
  autre: 'Autre',
};
