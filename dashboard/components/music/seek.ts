// Go to a line of the synced lyrics: position sent to the bot, texts of the line's button, and
// end of the wait for the targeted line. Pure functions (tested by seek.test.ts under Node: runtime
// imports keep a relative path and their `.ts` extension).

import type { Lang } from '../../lib/i18n/core.ts';
import { messages } from './lyrics.messages.ts';

/** A synced line: [start in seconds, text]. */
export type SyncedLine = [number, string];

/** Index of the last line already started at `pos` (−1 before the first). Binary search. */
export function lineAt(lines: readonly SyncedLine[], pos: number): number {
  let lo = 0;
  let hi = lines.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid][0] <= pos) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return found;
}

/** Position (whole seconds) sent to the bot for a line starting at `start`: the second just
 *  before, so as not to miss the start of the line; at most the duration minus one second. */
export function seekTarget(start: number, duration: number | null): number {
  const s = Number.isFinite(start) ? Math.max(0, Math.floor(start)) : 0;
  return duration != null && duration > 0 ? Math.min(s, Math.max(0, Math.floor(duration) - 1)) : s;
}

/** "1:23" or "1:02:03". */
export function clockText(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

/** Start of a line for its accessible name (cut at the last word before `max` characters). */
export function lineExcerpt(lang: Lang, text: string, max = 40): string {
  const t = text.replace(/\s+/g, ' ').trim();
  if (!t) return messages[lang].seek.instrumental;
  if (t.length <= max) return t;
  const cut = t.slice(0, max);
  const space = cut.lastIndexOf(' ');
  return `${(space > max / 2 ? cut.slice(0, space) : cut).replace(/[\s,;:.!?…-]+$/, '')}…`;
}

/** Accessible name of a line's button: "Go to 1:23: start of the line". */
export function seekLabel(lang: Lang, start: number, text: string): string {
  return messages[lang].seek.label(clockText(start), lineExcerpt(lang, text));
}

/** Line chosen by a seek the bot accepted: `from`, the whole second where playback resumes,
 *  comes slightly before its start. */
export interface Hold {
  i: number;
  from: number;
}

/** Tolerance (s) below `from`: correction for local clock drift. */
const HOLD_SLACK = 0.5;

/** Position `pos` is between the resume point and the start of the chosen line: it already counts as that line. */
export function holds(lines: readonly SyncedLine[], hold: Hold | null, pos: number): boolean {
  const start = hold ? lines[hold.i]?.[0] : undefined;
  return !!hold && start !== undefined && pos >= hold.from - HOLD_SLACK && pos < start;
}

/**
 * Current line at `pos`: the line chosen by a seek is current as soon as playback resumes, even
 * if its whole second comes before its start (while paused, the position stays there).
 */
export function currentLine(lines: readonly SyncedLine[], pos: number, hold: Hold | null): number {
  const i = lineAt(lines, pos);
  return hold && i < hold.i && holds(lines, hold, pos) ? hold.i : i;
}

/** Margin (s) before the start of the targeted line during which the wait continues: playback
 *  resumes at the whole second just before the line. */
const LEAD = 1.5;

/**
 * The targeted line `aim` (seek accepted by the bot) is no longer pending: audio at the new
 * position has arrived and playback has reached the line (`cur`: current line), or the
 * position is elsewhere (another seek, from another tab for example).
 */
export function aimReached(lines: readonly SyncedLine[], aim: number, cur: number, pos: number, seeking: boolean): boolean {
  if (seeking) return false;
  const start = lines[aim]?.[0];
  if (start === undefined) return true;
  return cur >= aim || start - pos > LEAD;
}
