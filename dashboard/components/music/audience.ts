// Who is listening to the bot in its channel, for the Music page header.

import { LOCALES, type Lang } from '../../lib/i18n/core.ts';
import { musicMessages } from './messages.ts';

const listFmts = new Map<Lang, Intl.ListFormat | null>();
function listFmt(lang: Lang): Intl.ListFormat | null {
  if (!listFmts.has(lang)) {
    listFmts.set(
      lang,
      typeof Intl !== 'undefined' && 'ListFormat' in Intl ? new Intl.ListFormat(LOCALES[lang], { type: 'conjunction' }) : null,
    );
  }
  return listFmts.get(lang) ?? null;
}

/** "Arthur, Merlin, and Perceval"; beyond 4 names: "Arthur, Merlin, Perceval, and 2 others" (en). */
export function nameList(lang: Lang, names: string[]): string {
  if (names.length <= 4) {
    const f = listFmt(lang);
    return f ? f.format(names) : names.join(', ');
  }
  return musicMessages(lang).audience.others(names.slice(0, 3).join(', '), names.length - 3);
}

/**
 * Continuation of "In <channel>": the present people (`present`, excluding the bot) who are
 * listening (`listening`, same definition as listening time: sound not muted, not away, bot not
 * muted for them), in channel order.
 */
export function audienceText(lang: Lang, present: string[], listening: string[]): string {
  const t = musicMessages(lang).audience;
  const ears = new Set(listening);
  const names = present.filter((n) => ears.has(n));
  if (names.length > 0) return t.with(nameList(lang, names));
  if (present.length > 0) return t.nobodyListening;
  return t.alone;
}
