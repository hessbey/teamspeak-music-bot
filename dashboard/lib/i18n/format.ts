// Formatting in the viewer's language: numbers, dates, relative times, long durations and plurals.
// Pure module: Node tests load it directly (runtime imports keep their `.ts` extension).

import { LOCALES, type Lang } from './core.ts';

const cache = new Map<string, Intl.NumberFormat | Intl.DateTimeFormat | Intl.RelativeTimeFormat | Intl.PluralRules>();
function memo<T extends Intl.NumberFormat | Intl.DateTimeFormat | Intl.RelativeTimeFormat | Intl.PluralRules>(
  key: string,
  make: () => T,
): T {
  let f = cache.get(key) as T | undefined;
  if (!f) {
    f = make();
    cache.set(key, f);
  }
  return f;
}

/** 12,345 (en) / 12 345 (fr). */
export function fmtNumber(lang: Lang, n: number, opts?: Intl.NumberFormatOptions): string {
  return memo(`n:${lang}:${JSON.stringify(opts ?? {})}`, () => new Intl.NumberFormat(LOCALES[lang], opts)).format(n);
}

/** Whether `n` takes the plural form: English uses the singular for 1 only, French for 0 and 1. */
export function isPlural(lang: Lang, n: number): boolean {
  return memo(`p:${lang}`, () => new Intl.PluralRules(LOCALES[lang])).select(n) !== 'one';
}

/** "3 tracks" / "1 track" (en), "0 titre" / "3 titres" (fr): the number, formatted, then the word. */
export function plural(lang: Lang, n: number, one: string, many: string): string {
  return `${fmtNumber(lang, n)} ${isPlural(lang, n) ? many : one}`;
}

/** "December 1, 2026" (en) / "1 décembre 2026" (fr). `unixSecs`: Unix time in seconds. */
export function fmtDate(lang: Lang, unixSecs: number, opts: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'long', year: 'numeric' }): string {
  return memo(`d:${lang}:${JSON.stringify(opts)}`, () => new Intl.DateTimeFormat(LOCALES[lang], opts)).format(new Date(unixSecs * 1000));
}

/** "3 minutes ago", "in 2 days" (en) / "il y a 3 minutes", "dans 2 jours" (fr). */
export function fmtRelative(lang: Lang, unixSecs: number, nowSecs: number = Date.now() / 1000): string {
  const diff = unixSecs - nowSecs;
  const abs = Math.abs(diff);
  const rtf = memo(`r:${lang}`, () => new Intl.RelativeTimeFormat(LOCALES[lang], { numeric: 'auto' }));
  if (abs < 60) return rtf.format(Math.round(diff), 'second');
  if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute');
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour');
  if (abs < 86400 * 30) return rtf.format(Math.round(diff / 86400), 'day');
  if (abs < 86400 * 365) return rtf.format(Math.round(diff / (86400 * 30)), 'month');
  return rtf.format(Math.round(diff / (86400 * 365)), 'year');
}

const HOURS: Record<Lang, { days: (d: number, h: number) => string; hours: (h: number, m: number) => string }> = {
  en: { days: (d, h) => `${d} d ${h} h`, hours: (h, m) => `${h} h ${m} min` },
  fr: { days: (d, h) => `${d} j ${h} h`, hours: (h, m) => `${h} h ${String(m).padStart(2, '0')}` },
};

/** Long duration: "3 h 25 min", "42 min", "2 d 3 h" (en); "3 h 25", "42 min", "2 j 3 h" (fr). */
export function fmtHours(lang: Lang, secs: number): string {
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (h >= 24) return HOURS[lang].days(Math.floor(h / 24), h % 24);
  return h > 0 ? HOURS[lang].hours(h, m) : `${m} min`;
}
