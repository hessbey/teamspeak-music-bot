// Languages of the dashboard: the list, the catalogue type every `messages.ts` file uses, and the
// rules that pick the language of a viewer. Pure module (no React): Node tests load it directly.

/** Every language, in the order of the EN/FR switch. Adding one here makes TypeScript list every
 *  catalogue (`Catalog<…>`) that misses its translations. */
export const LANGS = ['en', 'fr'] as const;
export type Lang = (typeof LANGS)[number];

/** Language of the static HTML and of a viewer the dashboard knows nothing about. */
export const DEFAULT_LANG: Lang = 'en';

/** BCP 47 locale used by `Intl` for each language (dates, numbers, plural rules). */
export const LOCALES: Record<Lang, string> = { en: 'en-US', fr: 'fr-FR' };

/** Name of each language, written in that language (the switch and the settings show these). */
export const LANG_NAMES: Record<Lang, string> = { en: 'English', fr: 'Français' };

/**
 * Texts of a feature in every language. Write the English object first, take its type, and type
 * the other languages with it, so a missing or extra key fails the type check:
 *
 *   const en = { title: 'Queue', count: (n: number) => `${n} tracks` };
 *   export type Messages = typeof en;
 *   const fr: Messages = { title: "File d'attente", count: (n) => `${n} titres` };
 *   export const messages: Catalog<Messages> = { en, fr };
 */
export type Catalog<T> = { readonly [L in Lang]: T };

export function isLang(v: unknown): v is Lang {
  return typeof v === 'string' && (LANGS as readonly string[]).includes(v);
}

/** Language of a tag ("fr-CH", "en_US", "FR"): its primary subtag, if supported. */
export function langOfTag(tag: string | null | undefined): Lang | null {
  const primary = (tag ?? '').trim().split(/[-_]/)[0].toLowerCase();
  return isLang(primary) ? primary : null;
}

/** First supported language among the browser's preferred ones (`navigator.languages`). */
export function browserLang(tags: readonly string[] | null | undefined): Lang | null {
  for (const t of tags ?? []) {
    const l = langOfTag(t);
    if (l) return l;
  }
  return null;
}

/**
 * Language of a viewer, in this order:
 * 1. their own choice (EN/FR switch, kept in this browser);
 * 2. the bot language (setting "Language" of the bot; last known value while waiting for the bot);
 * 3. the browser language when it is French or English;
 * 4. English.
 */
export function resolveLang(choice: Lang | null, bot: Lang | null, browser: Lang | null): Lang {
  return choice ?? bot ?? browser ?? DEFAULT_LANG;
}

// ---------- Browser storage (wrapped: private mode, blocked storage, Node tests) ----------

/** Viewer's explicit choice. */
export const LANG_KEY = 'tsmb-lang';
/** Last known bot language, so a reload does not flash another language while waiting for it. */
export const BOT_LANG_KEY = 'tsmb-bot-lang';

export function readStored(key: string): Lang | null {
  try {
    const v = globalThis.localStorage?.getItem(key);
    return isLang(v) ? v : null;
  } catch {
    return null;
  }
}

export function writeStored(key: string, v: Lang | null): void {
  try {
    if (v) globalThis.localStorage?.setItem(key, v);
    else globalThis.localStorage?.removeItem(key);
  } catch {
    /* storage unavailable */
  }
}

/** Language of this viewer as far as the browser alone can tell (before the bot answers). */
export function initialLang(): Lang {
  const nav = typeof navigator === 'undefined' ? null : (navigator.languages ?? [navigator.language]);
  return resolveLang(readStored(LANG_KEY), readStored(BOT_LANG_KEY), browserLang(nav));
}
