// Language-specific formatting shared by the Statistics and Blind test pages: ordinals, hours,
// weekdays, short dates and date spans, and the stored names shown under a translated label.
// Pure module (Node tests load it directly): runtime imports keep their `.ts` extension.

import type { Lang } from '../../lib/i18n/core.ts';
import { fmtDate } from '../../lib/i18n/format.ts';

const NBSP = ' ';

/** "1 novembre" → "1er novembre" (Intl does not write the French ordinal). */
export function premier(s: string): string {
  return s.replace(/(^|\s)1(?=\s)/, (_, sp: string) => `${sp}1er`);
}

function enOrdinal(n: number): string {
  const tens = n % 100;
  const unit = n % 10;
  const suffix = tens >= 11 && tens <= 13 ? 'th' : unit === 1 ? 'st' : unit === 2 ? 'nd' : unit === 3 ? 'rd' : 'th';
  return `${n}${suffix}`;
}

const ORDINAL: Record<Lang, (n: number) => string> = {
  en: enOrdinal,
  fr: (n) => (n === 1 ? '1er' : `${n}e`),
};

/** Rank as an ordinal (1-based): "1st", "2nd", "11th" (en); "1er", "2e" (fr). */
export function ordinal(lang: Lang, n: number): string {
  return ORDINAL[lang](n);
}

// ---------- Dates ----------

/** A `Date` formatted in the language (Intl through lib/i18n/format.ts). */
export function fmtDay(lang: Lang, d: Date, opts: Intl.DateTimeFormatOptions): string {
  return fmtDate(lang, d.getTime() / 1000, opts);
}

/** Clock time: "21:40" (fr), "9:40 PM" (en). */
export const TIME_OPTS: Record<Lang, Intl.DateTimeFormatOptions> = {
  en: { hour: 'numeric', minute: '2-digit' },
  fr: { hour: '2-digit', minute: '2-digit' },
};

const SHORT_DAY: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'short' };

const AT: Record<Lang, (day: string, time: string) => string> = {
  en: (day, time) => `${day} at ${time}`,
  fr: (day, time) => `${day} à ${time}`,
};

/** "28 nov. à 01:59" (fr), "Nov 28 at 1:59 AM" (en). */
export function dayAt(lang: Lang, d: Date): string {
  return AT[lang](fmtDay(lang, d, SHORT_DAY), fmtDay(lang, d, TIME_OPTS[lang]));
}

/** "aujourd'hui à 21:40" / "hier à 21:40" (fr), "today at 9:40 PM" / "yesterday at 9:40 PM" (en). */
export const TODAY_AT: Record<Lang, { today: (time: string) => string; yesterday: (time: string) => string }> = {
  en: { today: (t) => `today at ${t}`, yesterday: (t) => `yesterday at ${t}` },
  fr: { today: (t) => `aujourd'hui à ${t}`, yesterday: (t) => `hier à ${t}` },
};

/** Weekdays, Monday first. */
export const WEEKDAYS: Record<Lang, readonly string[]> = {
  en: ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'],
  fr: ['lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi', 'dimanche'],
};

export const WEEKDAYS_SHORT: Record<Lang, readonly string[]> = {
  en: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'],
  fr: ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'],
};

// ---------- Hours ----------

function enHour(h: number): string {
  const x = ((h % 24) + 24) % 24;
  if (x === 0) return `12${NBSP}AM`;
  if (x === 12) return `12${NBSP}PM`;
  return x < 12 ? `${x}${NBSP}AM` : `${x - 12}${NBSP}PM`;
}

const HOURS: Record<Lang, { label: (h: number) => string; name: (h: number) => string; between: (a: string, b: string) => string }> = {
  en: {
    label: enHour,
    name: (h) => {
      const x = ((h % 24) + 24) % 24;
      return x === 0 ? 'midnight' : x === 12 ? 'noon' : enHour(x);
    },
    between: (a, b) => `between ${a} and ${b}`,
  },
  fr: {
    label: (h) => `${h}${NBSP}h`,
    name: (h) => {
      const x = ((h % 24) + 24) % 24;
      return x === 0 ? 'minuit' : x === 12 ? 'midi' : `${x}${NBSP}h`;
    },
    between: (a, b) => `entre ${a} et ${b}`,
  },
};

/** Hour on an axis or in a table: "2 h" (fr), "2 AM" (en). */
export function hourLabel(lang: Lang, h: number): string {
  return HOURS[lang].label(h);
}

/** "2 h – 3 h" (fr), "2 AM – 3 AM" (en): for the tooltip and the table. */
export function hourRange(lang: Lang, h: number): string {
  return `${hourLabel(lang, h)} – ${hourLabel(lang, (h + 1) % 24)}`;
}

/** Hour in a sentence: "2 h", "midi", "minuit" (fr); "2 AM", "noon", "midnight" (en). */
export function hourName(lang: Lang, h: number): string {
  return HOURS[lang].name(h);
}

/** "entre 2 h et 3 h", "entre 23 h et minuit" (fr); "between 2 AM and 3 AM" (en). */
export function hourPhrase(lang: Lang, h: number): string {
  return HOURS[lang].between(hourName(lang, h), hourName(lang, h + 1));
}

// ---------- Stored names ----------

/** Requester name the bot stores for tracks started from the dashboard (src/stats.rs). */
export const DASHBOARD_REQUESTER = 'Tableau de bord';
/** Name of the administrator password session (src/access.rs). */
export const OWNER_NAME = 'Administrateur';

const STORED_NAMES: Record<Lang, { dashboard: string; owner: string }> = {
  en: { dashboard: 'Dashboard', owner: 'Administrator' },
  fr: { dashboard: DASHBOARD_REQUESTER, owner: OWNER_NAME },
};

/** A person's name as displayed: the two names the bot stores in French ("Tableau de bord",
 *  "Administrateur") are shown in the viewer's language; any other name is shown as is. */
export function shownName(lang: Lang, name: string): string {
  if (name === DASHBOARD_REQUESTER) return STORED_NAMES[lang].dashboard;
  if (name === OWNER_NAME) return STORED_NAMES[lang].owner;
  return name;
}
