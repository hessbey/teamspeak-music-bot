// Computations for the Statistics page: grouping of plays by day / week / month and by
// (weekday × hour), in the browser's time zone.

import { fmtHours } from '@/lib/format';
import type { StatsView } from '@/lib/types';

export type Granularity = 'day' | 'week' | 'month';

export interface Bucket {
  /** Start of the slot (ms, local time). */
  start: number;
  /** Exclusive end (ms). */
  end: number;
  /** Short label for the axis ("3 nov."). */
  short: string;
  /** Full label ("mardi 3 novembre 2026"). */
  long: string;
  /** Wording for a sentence ("le mardi 3 novembre 2026", "celle du 19 au 25 octobre 2026"). */
  phrase: string;
  /** Slot cut by the start or end of the period (current day, sliding window). */
  partial: 'start' | 'end' | null;
  plays: number;
  secs: number;
}

export interface Series {
  granularity: Granularity;
  buckets: Bucket[];
  max: number;
  /** Busiest slot (null if none). */
  peak: Bucket | null;
  /** Actual duration covered, in days (at least 1): basis of the "per day" averages. */
  spanDays: number;
  /** Average plays per slot, computed over the actual duration (partial slots included). */
  mean: number;
}

const DAY = 86_400_000;

const fmtShortDay = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });
const fmtLongDay = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
const fmtMonth = new Intl.DateTimeFormat('fr-FR', { month: 'short', year: '2-digit' });
const fmtLongMonth = new Intl.DateTimeFormat('fr-FR', { month: 'long', year: 'numeric' });
const fmtLongNoYear = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long' });
const fmtLongDate = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' });

/** "1 novembre" → "1er novembre" (Intl does not write the ordinal). */
export function premier(s: string): string {
  return s.replace(/(^|\s)1(?=\s)/, (_, sp: string) => `${sp}1er`);
}

/** "du 19 au 25 octobre 2026", "du 28 septembre au 4 octobre 2026", "du 29 décembre 2025 au 4 janvier 2026". */
function spanText(a: Date, b: Date): string {
  const end = premier(fmtLongDate.format(b));
  if (a.getFullYear() !== b.getFullYear()) return `du ${premier(fmtLongDate.format(a))} au ${end}`;
  if (a.getMonth() !== b.getMonth()) return `du ${premier(fmtLongNoYear.format(a))} au ${end}`;
  return `du ${a.getDate() === 1 ? '1er' : a.getDate()} au ${end}`;
}

function startOfDay(ms: number): Date {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

function startOfWeek(ms: number): Date {
  const d = startOfDay(ms);
  const shift = (d.getDay() + 6) % 7; // Monday = 0
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() - shift);
}

function startOfMonth(ms: number): Date {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), 1);
}

function next(d: Date, g: Granularity): Date {
  if (g === 'day') return new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1);
  if (g === 'week') return new Date(d.getFullYear(), d.getMonth(), d.getDate() + 7);
  return new Date(d.getFullYear(), d.getMonth() + 1, 1);
}

function labels(d: Date, end: Date, g: Granularity): { short: string; long: string; phrase: string } {
  if (g === 'day') {
    const long = premier(fmtLongDay.format(d));
    return { short: fmtShortDay.format(d), long, phrase: `le ${long}` };
  }
  if (g === 'week') {
    const span = spanText(d, new Date(end.getTime() - 1));
    return { short: fmtShortDay.format(d), long: `semaine ${span}`, phrase: `celle ${span}` };
  }
  const long = fmtLongMonth.format(d);
  return { short: fmtMonth.format(d), long, phrase: long };
}

const UNIT_MS: Record<Granularity, number> = { day: DAY, week: 7 * DAY, month: 30.4375 * DAY };

/** Actual start of the displayed period (ms). */
export function periodStart(view: StatsView): number {
  const since = (view.now - view.days * 86_400) * 1000;
  const first = view.first_play != null ? view.first_play * 1000 : null;
  return first != null && first > since ? first : since;
}

export function buildSeries(view: StatsView): Series {
  const endMs = view.now * 1000;
  const startMs = Math.min(periodStart(view), endMs);
  const calendarDays = Math.max(1, Math.ceil((endMs - startOfDay(startMs).getTime()) / DAY));
  const granularity: Granularity = calendarDays <= 95 ? 'day' : calendarDays <= 800 ? 'week' : 'month';
  const spanMs = Math.max(DAY, endMs - startMs);

  const first = granularity === 'day' ? startOfDay(startMs) : granularity === 'week' ? startOfWeek(startMs) : startOfMonth(startMs);
  const buckets: Bucket[] = [];
  for (let d = first; d.getTime() <= endMs && buckets.length < 2000; ) {
    const n = next(d, granularity);
    buckets.push({ start: d.getTime(), end: n.getTime(), ...labels(d, n, granularity), partial: null, plays: 0, secs: 0 });
    d = n;
  }
  if (buckets.length === 0) {
    const n = next(first, granularity);
    buckets.push({ start: first.getTime(), end: n.getTime(), ...labels(first, n, granularity), partial: null, plays: 0, secs: 0 });
  }
  // Cut slots: the server window is sliding (now - days), and the current slot is not over.
  if (buckets[0].start < startMs) buckets[0].partial = 'start';
  if (buckets[buckets.length - 1].end > endMs) buckets[buckets.length - 1].partial = 'end';

  // Binary search: slots are sorted and contiguous.
  const find = (ms: number): number => {
    let lo = 0;
    let hi = buckets.length - 1;
    if (ms < buckets[0].start || ms >= buckets[hi].end) return -1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (buckets[mid].start <= ms) lo = mid;
      else hi = mid - 1;
    }
    return lo;
  };
  for (const [t, secs] of view.events) {
    const i = find(t * 1000);
    if (i >= 0) {
      buckets[i].plays += 1;
      buckets[i].secs += secs;
    }
  }
  let max = 0;
  let peak: Bucket | null = null;
  for (const b of buckets) {
    if (b.plays > max) {
      max = b.plays;
      peak = b;
    }
  }
  const total = buckets.reduce((a, b) => a + b.plays, 0);
  const units = Math.max(1, spanMs / UNIT_MS[granularity]);
  return { granularity, buckets, max, peak, spanDays: spanMs / DAY, mean: total / units };
}

/** Name of the partial slot for the tooltip and the table ("jour partiel", "semaine partielle"). */
export function partialLabel(g: Granularity): string {
  return g === 'week' ? 'semaine partielle' : g === 'month' ? 'mois partiel' : 'jour partiel';
}

export const WEEKDAYS = ['lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi', 'dimanche'];
export const WEEKDAYS_SHORT = ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'];

export interface HeatCell {
  day: number;
  hour: number;
  plays: number;
  secs: number;
}

export interface Heat {
  /** cells[day][hour], day 0 = Monday. */
  cells: HeatCell[][];
  max: number;
  peak: HeatCell | null;
  byDay: number[];
  byHour: number[];
}

export function buildHeat(view: StatsView): Heat {
  const cells: HeatCell[][] = Array.from({ length: 7 }, (_, day) =>
    Array.from({ length: 24 }, (_, hour) => ({ day, hour, plays: 0, secs: 0 })),
  );
  for (const [t, secs] of view.events) {
    const d = new Date(t * 1000);
    const c = cells[(d.getDay() + 6) % 7][d.getHours()];
    c.plays += 1;
    c.secs += secs;
  }
  let max = 0;
  let peak: HeatCell | null = null;
  const byDay = new Array(7).fill(0);
  const byHour = new Array(24).fill(0);
  for (const row of cells) {
    for (const c of row) {
      byDay[c.day] += c.plays;
      byHour[c.hour] += c.plays;
      if (c.plays > max) {
        max = c.plays;
        peak = c;
      }
    }
  }
  return { cells, max, peak, byDay, byHour };
}

/** "Round" ticks from 0 to at least `max` (about `target` intervals). */
export function niceTicks(max: number, target = 4): number[] {
  if (max <= 0) return [0, 1];
  const raw = max / target;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw && Number.isInteger(s)) ?? Math.ceil(raw);
  const top = Math.ceil(max / step) * step;
  const ticks: number[] = [];
  for (let v = 0; v <= top + 1e-9; v += step) ticks.push(Math.round(v));
  return ticks;
}

/** "2 h – 3 h": for the tooltip and the table. */
export function hourRange(h: number): string {
  return `${h}\u00a0h – ${(h + 1) % 24}\u00a0h`;
}

/** Hour in a sentence: "2 h", "midi", "minuit". */
export function hourName(h: number): string {
  const x = ((h % 24) + 24) % 24;
  return x === 0 ? 'minuit' : x === 12 ? 'midi' : `${x}\u00a0h`;
}

/** "entre 2 h et 3 h", "entre 23 h et minuit": for sentences. */
export function hourPhrase(h: number): string {
  return `entre ${hourName(h)} et ${hourName(h + 1)}`;
}

/** No-break spaces between a number and its unit ("9 échecs", "22 min" no longer wrap). */
export function nb(s: string): string {
  return s.replace(/(\d) (?=\S)/g, '$1\u00a0').replace(/ (?=[%»:;!?])/g, '\u00a0');
}

export function pct(part: number, whole: number): number {
  return whole > 0 ? (part / whole) * 100 : 0;
}

export function fmtPct(p: number): string {
  if (p > 0 && p < 1) return '<\u00a01\u00a0%';
  return `${Math.round(p).toLocaleString('fr-FR')}\u00a0%`;
}

/** Compact number: 1 284 / 12,9 k / 4,2 M. */
export function compact(n: number): string {
  if (n < 10_000) return n.toLocaleString('fr-FR');
  if (n < 1_000_000) return `${(n / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })}\u00a0k`;
  return `${(n / 1_000_000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })}\u00a0M`;
}

/** Short, readable listening time: "45 s", "12 min", "3 h 05". */
export function fmtListen(secs: number): string {
  if (secs <= 0) return '—';
  if (secs < 60) return `${Math.round(secs)}\u00a0s`;
  return fmtHours(secs).replace(/ /g, '\u00a0');
}

