// Pure functions of the TeamSpeak sign-in page (tested by code.test.ts): code input, countdowns,
// wait delays and the part of the nickname to show in bold.

import type { Lang } from '../../lib/i18n/core.ts';
import { messages } from './messages.ts';

/** Length of a sign-in code. */
export const CODE_LENGTH = 6;

/** Code input: only digits and spaces remain ("482 913" is accepted, as by the bot), 7
 *  characters at most. Dashes in a pasted code ("482-913") become spaces. */
export function sanitizeCode(raw: string): string {
  return raw.replace(/-/g, ' ').replace(/[^0-9 ]/g, '').slice(0, CODE_LENGTH + 1);
}

/** Code digits, without spaces. */
export function codeDigits(value: string): string {
  return value.replace(/\D/g, '');
}

/** The code is complete: exactly 6 digits. */
export function isCompleteCode(value: string): boolean {
  return codeDigits(value).length === CODE_LENGTH;
}

/** Seconds left before `deadline` (timestamp in ms), rounded up, never negative. */
export function secondsLeft(deadline: number, now: number): number {
  return Math.max(0, Math.ceil((deadline - now) / 1000));
}

/** "4:59" countdown. */
export function fmtClock(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** Readable delay: "42 s" under one minute, otherwise "3 min" (rounded up to the minute). */
export function fmtWait(secs: number): string {
  const s = Math.max(1, Math.ceil(secs));
  return s < 60 ? `${s} s` : `${Math.ceil(s / 60)} min`;
}

/** Duration written in a bot message, in either language: "28 s", "15 minute(s)", "2 h",
 *  "quelques minutes", "15 minutes", "2 hours", "a few minutes". */
const STATED_DELAY =
  /\d+\s*(?:s|sec|secs|secondes?|seconds?|min|mins|minutes?|h|heures?|hours?)(?![\p{L}\p{N}])|\bquelques\s+(?:secondes|minutes|instants)\b|\ba\s+few\s+(?:seconds|minutes|moments)\b/iu;

/** Error message completed with the wait delay ("Trop d'essais. Réessaie dans 15 min.",
 *  "Too many attempts. Try again in 15 min."). The bot does not write the duration in its
 *  messages: the caller passes the remaining time, for a delay that counts down. A message that
 *  already gives one is left as is, so as not to repeat it. */
export function withWait(lang: Lang, message: string, retryIn: number | undefined): string {
  if (retryIn === undefined || retryIn <= 0 || STATED_DELAY.test(message)) return message;
  const base = message.trim();
  const sep = base === '' || /[.!?…]$/.test(base) ? ' ' : '. ';
  return `${base}${sep}${messages[lang].retryIn(fmtWait(retryIn))}`.trim();
}

/** No-break spaces before ": ; ! ?" and after "«" (and before "»"): a bot message does not
 *  wrap right before its punctuation. */
export function frenchSpaces(text: string): string {
  return text.replace(/ ([:;!?»])/g, '\u00a0$1').replace(/« /g, '«\u00a0');
}

/** A bot message as displayed: French typography in French, unchanged otherwise. */
export function botText(lang: Lang, text: string): string {
  switch (lang) {
    case 'fr':
      return frenchSpaces(text);
    case 'en':
      return text;
  }
}

/** Folding of a character, the way the bot compares nicknames: lowercase, no accents, ligatures
 *  expanded; anything that is neither a letter nor a digit becomes a space. */
function foldChar(c: string): string {
  const special: Record<string, string> = { œ: 'oe', æ: 'ae', ß: 'ss', ø: 'o', ł: 'l', đ: 'd', $: 's' };
  const lower = c.toLowerCase();
  if (special[lower]) return special[lower];
  const bare = lower.normalize('NFKD').replace(/\p{M}/gu, '');
  return bare.replace(/[^\p{L}\p{N}]/gu, ' ');
}

/** Folded text, with the index of the original character for each folded character. Spaces
 *  collapsed, none at the start. */
function foldWithMap(s: string): { text: string; from: number[] } {
  let text = '';
  const from: number[] = [];
  let i = 0;
  for (const ch of s) {
    for (const f of foldChar(ch)) {
      if (f === ' ' && (text === '' || text.endsWith(' '))) continue;
      text += f;
      from.push(i);
    }
    i += ch.length;
  }
  return { text, from };
}

/** Part of `name` matching what was typed (`[start, end)` as indices into `name`): start of the
 *  nickname, otherwise start of one of its words, like the bot's autocompletion. `null` if
 *  nothing matches or if fewer than 2 characters are typed. */
export function matchRange(name: string, typed: string): [number, number] | null {
  const q = foldWithMap(typed).text.trimEnd();
  if (q.length < 2) return null;
  const { text, from } = foldWithMap(name);
  let at = -1;
  if (text.startsWith(q)) at = 0;
  else {
    for (let p = text.indexOf(' '); p !== -1; p = text.indexOf(' ', p + 1)) {
      if (text.startsWith(q, p + 1)) {
        at = p + 1;
        break;
      }
    }
  }
  if (at === -1) return null;
  const last = at + q.length - 1;
  // End: after the original character of the last folded character (an "œ" counts in full even
  // if only "o" was typed) and after any separately written accents that follow it.
  let end = nextBoundary(name, from[last]);
  while (end < name.length && isMark(name, end)) end += 1;
  return [from[at], end];
}

/** Index right after the character (whole code point) starting at `i`. */
function nextBoundary(s: string, i: number): number {
  const cp = s.codePointAt(i);
  return i + (cp !== undefined && cp > 0xffff ? 2 : 1);
}

/** Isolated combining mark (accent written separately), attached to the preceding letter. */
function isMark(s: string, i: number): boolean {
  return /\p{M}/u.test(s[i]);
}

/** The typed nickname (surrounding spaces ignored) is exactly one of the suggestions: the list
 *  adds nothing and would stay over the submit button. */
export function typedIsSuggestion(names: readonly string[], typed: string): boolean {
  const t = typed.trim();
  return t !== '' && names.includes(t);
}

/** Next or previous option of the list, wrapping around; -1 = none highlighted. */
export function moveActive(active: number, count: number, dir: 1 | -1): number {
  if (count <= 0) return -1;
  if (active < 0 || active >= count) return dir === 1 ? 0 : count - 1;
  return (active + dir + count) % count;
}
