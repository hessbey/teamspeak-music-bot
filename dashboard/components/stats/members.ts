// Per-member statistics: measures, sorting, honorary titles and badge colours.
// Pure module (Node tests load it directly): runtime imports keep their `.ts` extension.

import type { Lang } from '../../lib/i18n/core.ts';
import { fmtNumber } from '../../lib/i18n/format.ts';
import type { UserStats } from '../../lib/types';
import { fmtListen } from './compute.ts';
import { dayAt, ordinal as rankOrdinal, shownName } from './locale.ts';
import { messages } from './members.messages.ts';

export { dePrefix } from './members.messages.ts';

export type MetricKey = 'listened_secs' | 'requested' | 'requested_secs' | 'tracks_heard' | 'distinct_requested' | 'skips';

export interface MetricDef {
  key: MetricKey;
  /** Label of the sort option and the column header. */
  label: string;
  /** Short label (table header on mobile). */
  short: string;
  /** Displayed value ("3 h 05", "12"). */
  fmt: (v: number) => string;
  /** Value spelled out ("12 titres demandés", "12 tracks requested"). */
  spoken: (v: number) => string;
  /** A duration: shown as "—" when it is zero. */
  time: boolean;
}

const METRIC_KEYS: { key: MetricKey; time: boolean }[] = [
  { key: 'listened_secs', time: true },
  { key: 'requested', time: false },
  { key: 'requested_secs', time: true },
  { key: 'tracks_heard', time: false },
  { key: 'distinct_requested', time: false },
  { key: 'skips', time: false },
];

/** The measures, in the order of the sort options, labelled in the language. */
export function metrics(lang: Lang): MetricDef[] {
  const t = messages[lang].metrics;
  const listen = (v: number) => fmtListen(lang, v);
  const num = (v: number) => fmtNumber(lang, v);
  return METRIC_KEYS.map(({ key, time }) => {
    const m = t[key];
    // Durations are spelled out from their displayed value, counts from the number.
    return { key, label: m.label, short: m.short, fmt: time ? listen : num, spoken: (v: number) => m.spoken({ n: v, time: listen(v) }), time };
  });
}

export function metricDef(lang: Lang, key: MetricKey): MetricDef {
  const all = metrics(lang);
  return all.find((m) => m.key === key) ?? all[0];
}

/** Descending sort on the chosen measure, then listening time, requests, name and identifier
 *  (stable order, even for two members with the same nickname). */
export function sortMembers(users: UserStats[], key: MetricKey): UserStats[] {
  return [...users].sort(
    (a, b) =>
      b[key] - a[key] ||
      b.listened_secs - a.listened_secs ||
      b.requested - a.requested ||
      a.name.localeCompare(b.name, 'fr', { sensitivity: 'base' }) ||
      (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
  );
}

/* ------------------------------------------------------------------ */
/* Honorary titles                                                     */
/* ------------------------------------------------------------------ */

type HonorKey = keyof (typeof messages)['en']['honors'];

export interface HonorDef {
  key: HonorKey;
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

interface HonorRule {
  key: HonorKey;
  icon: string;
  metric: MetricKey;
  measure?: MetricKey;
  value: (u: UserStats) => number;
  min: number;
  /** Big value; a count also decides the plural of the unit. */
  big: (lang: Lang, u: UserStats) => { text: string; count: number };
  /** Value given to the tavern sentence. */
  arg: (lang: Lang, u: UserStats) => string;
}

const countBig = (field: 'requested' | 'tracks_heard' | 'distinct_requested' | 'skips') => (lang: Lang, u: UserStats) => ({
  text: fmtNumber(lang, u[field]),
  count: u[field],
});
const noArg = () => '';

const HONOR_RULES: HonorRule[] = [
  {
    key: 'auditeur',
    icon: 'horloge',
    metric: 'listened_secs',
    measure: 'listened_secs',
    value: (u) => u.listened_secs,
    min: 5 * 60,
    big: (lang, u) => ({ text: fmtListen(lang, u.listened_secs), count: u.listened_secs }),
    arg: noArg,
  },
  {
    key: 'dj',
    icon: 'note',
    metric: 'requested',
    measure: 'requested',
    value: (u) => u.requested,
    min: 3,
    big: countBig('requested'),
    arg: (lang, u) => fmtListen(lang, u.requested_secs),
  },
  { key: 'fidele', icon: 'coeur', metric: 'tracks_heard', measure: 'tracks_heard', value: (u) => u.tracks_heard, min: 5, big: countBig('tracks_heard'), arg: noArg },
  {
    key: 'eclectique',
    icon: 'etoile',
    metric: 'distinct_requested',
    measure: 'distinct_requested',
    value: (u) => u.distinct_requested,
    min: 3,
    big: countBig('distinct_requested'),
    arg: noArg,
  },
  { key: 'impatient', icon: 'suivant', metric: 'skips', measure: 'skips', value: (u) => u.skips, min: 2, big: countBig('skips'), arg: noArg },
  {
    key: 'raye',
    icon: 'boucle',
    metric: 'requested',
    value: (u) => u.favorite?.plays ?? 0,
    min: 3,
    big: (lang, u) => ({ text: messages[lang].times(fmtNumber(lang, u.favorite?.plays ?? 0)), count: u.favorite?.plays ?? 0 }),
    arg: (_lang, u) => u.favorite?.title ?? '',
  },
];

/** The honorary titles, labelled in the language. */
export function honorDefs(lang: Lang): HonorDef[] {
  const t = messages[lang].honors;
  return HONOR_RULES.map((r) => ({
    key: r.key,
    title: t[r.key].title,
    icon: r.icon,
    metric: r.metric,
    measure: r.measure,
    value: r.value,
    min: r.min,
    show: (u) => {
      const big = r.big(lang, u);
      return { big: big.text, unit: t[r.key].unit(big.count) };
    },
    phrase: (u) => t[r.key].phrase(r.arg(lang, u)),
  }));
}

export interface Honor {
  def: HonorDef;
  /** Winner (the first in server order in case of a tie). */
  winner: UserStats;
  /** Possible tie (two at most, otherwise the title is not awarded). */
  tied: UserStats[];
  /** Runner-up, for "devant …" / "ahead of …". */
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
export function awardHonors(lang: Lang, users: UserStats[], cutBy: MetricKey | null = null): Honor[] {
  const out: Honor[] = [];
  for (const def of honorDefs(lang)) {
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

/** Names shown by more than one member (an identity and the older plays of its nickname, or two
 *  people who picked the same nickname). */
export function sharedNames(users: UserStats[]): Set<string> {
  const seen = new Set<string>();
  const shared = new Set<string>();
  for (const u of users) (seen.has(u.name) ? shared : seen).add(u.name);
  return shared;
}

/** What follows a member's name, if anything. Administrators (`admin`, who may merge members) see
 *  every member known by a nickname only; everyone sees which of the members shown under the same
 *  name holds older plays. */
export function nameMarker(lang: Lang, u: UserStats, shared: Set<string>, admin: boolean): string | null {
  if (u.linked) return null;
  if (admin) return messages[lang].nicknameOnly;
  return shared.has(u.name) ? messages[lang].olderPlays : null;
}

/** "il y a 3 h", "12 nov. à 21:40" (fr); "3 h ago", "Nov 12 at 9:40 PM" (en). */
export function seenText(lang: Lang, t: number, now: number): string {
  const m = messages[lang];
  const d = Math.max(0, now - t);
  if (d < 3600) return m.minutesAgo(Math.max(1, Math.floor(d / 60)));
  if (d < 86_400) return m.hoursAgo(Math.floor(d / 3600));
  return dayAt(lang, new Date(t * 1000));
}

/** What the merge tools need to know of a member (`UserStats` or `MemberBrief`). */
export type MergeCandidate = Pick<UserStats, 'id' | 'name' | 'aka' | 'linked' | 'last_seen'>;

/** The choices of the merge dialog (Settings), sorted by label. Members known by a nickname only
 *  are marked; members whose label is still the same (one person's old and new identity under one
 *  nickname, say) are told apart by their other nicknames and their last visit, then numbered. */
export function mergeChoices(lang: Lang, users: MergeCandidate[], now: number): { value: string; label: string }[] {
  const t = messages[lang];
  const base = (u: MergeCandidate) => `${shownName(lang, u.name)}${u.linked ? '' : ` (${t.nicknameOnly})`}`;
  const detailed = (u: MergeCandidate) => {
    const parts = [base(u)];
    if (u.aka.length) parts.push(t.alsoKnown(u.aka.slice(0, 2).map((n) => shownName(lang, n)).join(', ')));
    if (u.last_seen) parts.push(t.seenWhen(seenText(lang, u.last_seen, now)));
    return parts.join(' · ');
  };
  const count = (labels: string[]) => labels.reduce((m, l) => m.set(l, (m.get(l) ?? 0) + 1), new Map<string, number>());
  const bases = count(users.map(base));
  // Most recent first, so that the numbers follow the last visits.
  const ordered = [...users].sort((a, b) => b.last_seen - a.last_seen || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  const labels = ordered.map((u) => ((bases.get(base(u)) ?? 0) > 1 ? detailed(u) : base(u)));
  const still = count(labels);
  const nth = new Map<string, number>();
  const out = ordered.map((u, i) => {
    const l = labels[i];
    if ((still.get(l) ?? 0) < 2) return { value: u.id, label: l };
    const n = (nth.get(l) ?? 0) + 1;
    nth.set(l, n);
    return { value: u.id, label: `${l} #${n}` };
  });
  return out.sort((a, b) => a.label.localeCompare(b.label, lang, { sensitivity: 'base' }));
}

/** Titles won by a person (`UserStats.id`), for their card. */
export function honorsOf(honors: Honor[], id: string): HonorDef[] {
  return honors.filter((h) => h.winner.id === id || h.tied.some((t) => t.id === id)).map((h) => h.def);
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

/** Rank from a 0-based index: "1er", "2e" (fr), "1st", "2nd" (en). */
export const ordinal = (lang: Lang, i: number) => rankOrdinal(lang, i + 1);
