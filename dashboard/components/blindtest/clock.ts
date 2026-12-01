// Game clock: offset between the browser's clock and the bot's, time left in a phase, local
// switch from "Prêts ?" to "À vous !". Pure functions (tested by clock.test.ts): the current
// instant is always passed as an argument.

import type { Lang } from '../../lib/i18n/core.ts';
import type { BlindPhase, BlindView } from '../../lib/types';
import { messages } from './messages.ts';

/** Number of polls taken into account in the moving average of the offset. */
export const OFFSET_WINDOW = 5;

/** What the clock needs from the view received from the bot. */
export type ClockView = Pick<BlindView, 'phase' | 'phase_started_at' | 'phase_ends_at'> & {
  settings: { round_secs: number } | null;
};

/**
 * Offset measured by a poll: bot time minus local time at the middle of the round trip
 * (`offset = server_now − (t_send + t_receive) / 2`). Null if the measurement is unusable.
 */
export function offsetSample(serverNow: number, sentAt: number, receivedAt: number): number | null {
  if (![serverNow, sentAt, receivedAt].every(Number.isFinite) || receivedAt < sentAt) return null;
  return serverNow - (sentAt + receivedAt) / 2;
}

/** Moving average of the latest measured offsets (0 until a measurement has arrived). */
export class OffsetTracker {
  private samples: number[] = [];

  add(sample: number | null): number {
    if (sample !== null && Number.isFinite(sample)) {
      this.samples.push(sample);
      if (this.samples.length > OFFSET_WINDOW) this.samples.splice(0, this.samples.length - OFFSET_WINDOW);
    }
    return this.value;
  }

  get value(): number {
    if (!this.samples.length) return 0;
    return this.samples.reduce((a, b) => a + b, 0) / this.samples.length;
  }
}

/** Estimated bot time (Unix ms) from local time `now`. */
export function serverTime(offset: number, now: number): number {
  return now + offset;
}

/** Time left before `phase_ends_at`, in ms, never negative; null without a deadline (loading). */
export function remainingMs(view: Pick<BlindView, 'phase_ends_at'>, offset: number, now: number): number | null {
  if (view.phase_ends_at === null || !Number.isFinite(view.phase_ends_at)) return null;
  return Math.max(0, view.phase_ends_at - serverTime(offset, now));
}

/** Whole seconds displayed (rounded up: "1" until the last millisecond). */
export function displaySeconds(ms: number): number {
  return Math.max(0, Math.ceil(ms / 1000));
}

/** Phase as displayed now, with its bounds (Unix ms, bot clock). */
export interface LocalPhase {
  phase: BlindPhase;
  /** Start of the displayed phase, null if unknown. */
  startedAt: number | null;
  /** Expected end, null without a deadline. */
  endsAt: number | null;
  /** The countdown is over but the bot has not announced the round yet. */
  early: boolean;
}

/**
 * Displayed phase: the bot's, except at the end of "Prêts ?" where the round starts right here,
 * at `phase_ends_at` (corrected clock), without waiting for the next poll.
 */
export function localPhase(view: ClockView, offset: number, now: number): LocalPhase {
  const t = serverTime(offset, now);
  if (view.phase === 'countdown' && view.phase_ends_at !== null && view.settings && t >= view.phase_ends_at) {
    return {
      phase: 'round',
      startedAt: view.phase_ends_at,
      endsAt: view.phase_ends_at + view.settings.round_secs * 1000,
      early: true,
    };
  }
  return { phase: view.phase, startedAt: view.phase_started_at, endsAt: view.phase_ends_at, early: false };
}

/** Time left in the displayed phase, in ms (null without a deadline). */
export function phaseRemaining(p: LocalPhase, offset: number, now: number): number | null {
  if (p.endsAt === null) return null;
  return Math.max(0, p.endsAt - serverTime(offset, now));
}

/** Share of the phase that remains (1 at the start, 0 at the end), counted in whole seconds so
 *  that the bar drains in steps; null if the duration is unknown. */
export function remainingShare(p: LocalPhase, remaining: number | null): number | null {
  if (remaining === null || p.startedAt === null || p.endsAt === null) return null;
  const total = displaySeconds(p.endsAt - p.startedAt);
  if (total <= 0) return 0;
  return Math.min(1, displaySeconds(remaining) / total);
}

/** Moments announced to screen readers (seconds left). */
const ANNOUNCED = [10, 5];

/**
 * Countdown announcement for screen readers: only when crossing 10 s, 5 s and the end (going
 * from `prev` to `secs`). Null the rest of the time.
 */
export function countdownAnnouncement(lang: Lang, prev: number | null, secs: number, endText: string): string | null {
  if (prev === null || secs >= prev) return null;
  if (secs === 0) return endText;
  const crossed = ANNOUNCED.find((a) => prev > a && secs <= a);
  if (crossed === undefined) return null;
  return messages[lang].secondsLeft(secs);
}

/** Readable duration of a long countdown (lobby): "1:42", or "42" under one minute. */
export function fmtCountdown(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  if (s < 60) return String(s);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}
