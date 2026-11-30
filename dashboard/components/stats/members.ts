// Per-member statistics: measures, sorting, honorary titles and badge colours.

import { plural } from '@/lib/format';
import type { UserStats } from '@/lib/types';
import { fmtListen } from './compute';

export type MetricKey = 'listened_secs' | 'requested' | 'requested_secs' | 'tracks_heard' | 'distinct_requested' | 'skips';

export interface MetricDef {
  key: MetricKey;
  /** Label of the sort option and the column header. */
  label: string;
  /** Short label (table header on mobile). */
  short: string;
  /** Displayed value ("3 h 05", "12"). */
  fmt: (v: number) => string;
  /** Value spelled out ("12 titres demandés"). */
  spoken: (v: number) => string;
  /** A duration: shown as "—" when it is zero. */
  time: boolean;
}

const count = (one: string, many: string) => (v: number) => plural(v, one, many);
const num = (v: number) => v.toLocaleString('fr-FR');

export const METRICS: MetricDef[] = [
  { key: 'listened_secs', label: "Temps d'écoute", short: 'Écoute', fmt: fmtListen, spoken: (v) => `${fmtListen(v)} d'écoute`, time: true },
  { key: 'requested', label: 'Titres demandés', short: 'Demandés', fmt: num, spoken: count('titre demandé', 'titres demandés'), time: false },
  { key: 'requested_secs', label: 'Durée demandée', short: 'Durée', fmt: fmtListen, spoken: (v) => `${fmtListen(v)} de musique demandée`, time: true },
  { key: 'tracks_heard', label: 'Titres entendus', short: 'Entendus', fmt: num, spoken: count('titre entendu', 'titres entendus'), time: false },
  { key: 'distinct_requested', label: 'Titres différents', short: 'Différents', fmt: num, spoken: count('titre différent', 'titres différents'), time: false },
  { key: 'skips', label: 'Titres passés', short: 'Passés', fmt: num, spoken: count('titre passé', 'titres passés'), time: false },
];

export function metricDef(key: MetricKey): MetricDef {
  return METRICS.find((m) => m.key === key) ?? METRICS[0];
}

/** Descending sort on the chosen measure, then listening time, requests and name (stable order). */
export function sortMembers(users: UserStats[], key: MetricKey): UserStats[] {
  return [...users].sort(
    (a, b) =>
      b[key] - a[key] ||
      b.listened_secs - a.listened_secs ||
      b.requested - a.requested ||
      a.name.localeCompare(b.name, 'fr', { sensitivity: 'base' }),
  );
}

/* ------------------------------------------------------------------ */
/* Honorary titles                                                     */
/* ------------------------------------------------------------------ */

export interface HonorDef {
  key: string;
  title: string;
  /** Pixel icon (.px-icon--…). */
  icon: string;
  /** Leaderboard measure to show when the card is opened from this title. */
  metric: MetricKey;
  /** Column used for the tie-break, when the title is decided directly on one of them. */
  measure?: MetricKey;
  value: (u: UserStats) => number;
  /** Threshold below which the title means nothing (no winner). */
  min: number;
  /** Highlighted value (big digits) and its complement. */
  show: (u: UserStats) => { big: string; unit: string };
  /** Short tavern sentence. */
  phrase: (u: UserStats) => string;
}

export const HONORS: HonorDef[] = [
  {
    key: 'auditeur',
    title: 'Le plus grand auditeur',
    icon: 'horloge',
    metric: 'listened_secs',
    measure: 'listened_secs',
    value: (u) => u.listened_secs,
    min: 5 * 60,
    show: (u) => ({ big: fmtListen(u.listened_secs), unit: "d'écoute" }),
    phrase: () => 'Toujours attablé près du ménestrel.',
  },
  {
    key: 'dj',
    title: 'Le DJ de la taverne',
    icon: 'note',
    metric: 'requested',
    measure: 'requested',
    value: (u) => u.requested,
    min: 3,
    show: (u) => ({ big: num(u.requested), unit: u.requested > 1 ? 'titres demandés' : 'titre demandé' }),
    phrase: (u) => `${fmtListen(u.requested_secs)} de musique à son nom.`,
  },
  {
    key: 'fidele',
    title: 'Le fidèle',
    icon: 'coeur',
    metric: 'tracks_heard',
    measure: 'tracks_heard',
    value: (u) => u.tracks_heard,
    min: 5,
    show: (u) => ({ big: num(u.tracks_heard), unit: u.tracks_heard > 1 ? 'titres entendus' : 'titre entendu' }),
    phrase: () => 'Il ne rate pas une chanson.',
  },
  {
    key: 'eclectique',
    title: "L'éclectique",
    icon: 'etoile',
    metric: 'distinct_requested',
    measure: 'distinct_requested',
    value: (u) => u.distinct_requested,
    min: 3,
    show: (u) => ({ big: num(u.distinct_requested), unit: u.distinct_requested > 1 ? 'titres différents' : 'titre différent' }),
    phrase: () => 'Jamais deux fois le même air.',
  },
  {
    key: 'impatient',
    title: "L'impatient",
    icon: 'suivant',
    metric: 'skips',
    measure: 'skips',
    value: (u) => u.skips,
    min: 2,
    show: (u) => ({ big: num(u.skips), unit: u.skips > 1 ? 'titres passés' : 'titre passé' }),
    phrase: () => 'Pas le temps d’attendre le refrain.',
  },
  {
    key: 'raye',
    title: 'Le disque rayé',
    icon: 'boucle',
    metric: 'requested',
    value: (u) => u.favorite?.plays ?? 0,
    min: 3,
    show: (u) => ({ big: `${num(u.favorite?.plays ?? 0)} fois`, unit: 'le même titre' }),
    phrase: (u) => `Encore et toujours « ${u.favorite?.title ?? ''} ».`,
  },
];

export interface Honor {
  def: HonorDef;
  /** Winner (the first in server order in case of a tie). */
  winner: UserStats;
  /** Possible tie (two at most, otherwise the title is not awarded). */
  tied: UserStats[];
  /** Runner-up, for "devant …". */
  runnerUp: UserStats | null;
}

/**
 * Measure the server ranks members by before truncating the list: listening time, then
 * requests (the only measure that separates members in a history without listening time).
 */
export function serverOrder(hasListening: boolean): MetricKey {
  return hasListening ? 'listened_secs' : 'requested';
}

/**
 * Titles awarded over the period: only if there is a clear winner (at most two tied).
 * `cutBy`: measure by which the list was truncated, if any. Only titles decided on that measure
 * stay accurate (members missing from the list are all behind).
 */
export function awardHonors(users: UserStats[], cutBy: MetricKey | null = null): Honor[] {
  const out: Honor[] = [];
  for (const def of HONORS) {
    if (cutBy && def.measure !== cutBy) continue;
    const ranked = [...users].sort((a, b) => def.value(b) - def.value(a));
    const best = ranked[0];
    if (!best) continue;
    const top = def.value(best);
    if (top < def.min) continue;
    const tied = ranked.filter((u) => def.value(u) === top);
    if (tied.length > 2) continue;
    const runnerUp = ranked.find((u) => def.value(u) < top && def.value(u) > 0) ?? null;
    out.push({ def, winner: tied[0], tied: tied.slice(1), runnerUp });
  }
  return out;
}

/** Titles won by a person (for their card). */
export function honorsOf(honors: Honor[], name: string): HonorDef[] {
  return honors.filter((h) => h.winner.name === name || h.tied.some((t) => t.name === name)).map((h) => h.def);
}

/* ------------------------------------------------------------------ */
/* Badges                                                              */
/* ------------------------------------------------------------------ */

// Dark palette backgrounds, all readable under a cream initial (≥ 4.5:1), day and night.
const CREST = ['var(--c-rouge-1)', 'var(--c-sapin)', 'var(--c-marine)', 'var(--c-bois-5)', 'var(--c-vin)', 'var(--c-bleu)', 'var(--c-herbe-0)', 'var(--c-ardoise)', 'var(--c-rouille)'];

/** Stable badge colour for a name. */
export function crestColor(name: string): string {
  let h = 0;
  for (const ch of name) h = (h * 31 + (ch.codePointAt(0) ?? 0)) >>> 0;
  return CREST[h % CREST.length];
}

export function initial(name: string): string {
  return (Array.from(name.trim())[0] ?? '?').toUpperCase();
}

export const ordinal = (i: number) => (i === 0 ? '1er' : `${i + 1}e`);

/** Preposition before a name: "de" (Lancelot), "d’" (Arthur), elided before a vowel or an h. */
export function dePrefix(name: string): string {
  return /^[aeiouyhàâäéèêëîïôöùûüœæ]/i.test(name.trim()) ? 'd’' : 'de ';
}
