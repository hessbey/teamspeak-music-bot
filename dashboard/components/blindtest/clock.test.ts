// Tests for the game clock (components/blindtest/clock.ts):
// node --test components/blindtest/clock.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  OFFSET_WINDOW,
  OffsetTracker,
  countdownAnnouncement,
  displaySeconds,
  fmtCountdown,
  localPhase,
  offsetSample,
  phaseRemaining,
  remainingMs,
  remainingShare,
} from './clock.ts';

const SETTINGS = { round_secs: 30 };

test('offset measured at the middle of the round trip', () => {
  // Sent at 1,000, received at 1,200: the bot answered at 1,100 local time.
  assert.equal(offsetSample(6_100, 1_000, 1_200), 5_000);
  assert.equal(offsetSample(900, 1_000, 1_200), -200);
  assert.equal(offsetSample(Number.NaN, 1_000, 1_200), null);
  assert.equal(offsetSample(1_000, 1_200, 1_000), null);
});

test('moving average over the last 5 polls', () => {
  const t = new OffsetTracker();
  assert.equal(t.value, 0);
  t.add(100);
  t.add(null);
  assert.equal(t.value, 100);
  for (const v of [200, 300, 400, 500]) t.add(v);
  assert.equal(t.value, 300);
  // The sixth one pushes out the first.
  t.add(1_100);
  assert.equal(OFFSET_WINDOW, 5);
  assert.equal(t.value, (200 + 300 + 400 + 500 + 1_100) / 5);
});

test('remaining time corrected for the offset, never negative', () => {
  const view = { phase_ends_at: 10_000 };
  assert.equal(remainingMs(view, 0, 4_000), 6_000);
  // Local clock 2 s behind the bot: 2 s less remain.
  assert.equal(remainingMs(view, 2_000, 4_000), 4_000);
  assert.equal(remainingMs(view, 0, 12_000), 0);
  assert.equal(remainingMs({ phase_ends_at: null }, 0, 4_000), null);
});

test('displayed seconds rounded up', () => {
  assert.equal(displaySeconds(0), 0);
  assert.equal(displaySeconds(1), 1);
  assert.equal(displaySeconds(999), 1);
  assert.equal(displaySeconds(1_000), 1);
  assert.equal(displaySeconds(1_001), 2);
  assert.equal(displaySeconds(-50), 0);
});

test('"Prêts ?" becomes "À vous !" when due, without waiting for the bot', () => {
  const view = { phase: 'countdown' as const, phase_started_at: 7_000, phase_ends_at: 10_000, settings: SETTINGS };
  const before = localPhase(view, 0, 9_999);
  assert.equal(before.phase, 'countdown');
  assert.equal(before.early, false);
  const after = localPhase(view, 0, 10_000);
  assert.deepEqual(after, { phase: 'round', startedAt: 10_000, endsAt: 40_000, early: true });
  // With the offset: the bot's clock has already passed the deadline.
  assert.equal(localPhase(view, 500, 9_600).phase, 'round');
  assert.equal(phaseRemaining(after, 0, 25_000), 15_000);
  // Other phases stay as the bot reports them.
  const reveal = { phase: 'reveal' as const, phase_started_at: 1, phase_ends_at: 2, settings: SETTINGS };
  assert.equal(localPhase(reveal, 0, 50_000).phase, 'reveal');
  // Without settings (incomplete view), no local transition.
  assert.equal(localPhase({ ...view, settings: null }, 0, 20_000).phase, 'countdown');
});

test('bar that empties by whole seconds', () => {
  const p = { phase: 'round' as const, startedAt: 0, endsAt: 30_000, early: false };
  assert.equal(remainingShare(p, 30_000), 1);
  assert.equal(remainingShare(p, 14_500), 15 / 30);
  assert.equal(remainingShare(p, 14_001), 15 / 30);
  assert.equal(remainingShare(p, 0), 0);
  assert.equal(remainingShare(p, null), null);
  assert.equal(remainingShare({ ...p, startedAt: null }, 1_000), null);
});

test('countdown announcements: 10 s, 5 s and the end only', () => {
  const end = 'Temps écoulé.';
  assert.equal(countdownAnnouncement('fr', null, 12, end), null);
  assert.equal(countdownAnnouncement('fr', 12, 11, end), null);
  assert.equal(countdownAnnouncement('fr', 11, 10, end), 'Plus que 10 secondes.');
  assert.equal(countdownAnnouncement('fr', 10, 9, end), null);
  assert.equal(countdownAnnouncement('fr', 6, 5, end), 'Plus que 5 secondes.');
  // Jump of several seconds (background tab): a crossed threshold is announced once.
  assert.equal(countdownAnnouncement('fr', 12, 8, end), 'Plus que 8 secondes.');
  assert.equal(countdownAnnouncement('fr', 1, 0, end), end);
  assert.equal(countdownAnnouncement('fr', 0, 0, end), null);
  // Time goes back up (new phase): nothing.
  assert.equal(countdownAnnouncement('fr', 3, 30, end), null);
});

test('long countdown', () => {
  assert.equal(fmtCountdown(42), '42');
  assert.equal(fmtCountdown(60), '1:00');
  assert.equal(fmtCountdown(102), '1:42');
  assert.equal(fmtCountdown(-3), '0');
});

test('countdown announcements in English', () => {
  const end = "Time's up.";
  assert.equal(countdownAnnouncement('en', 11, 10, end), '10 seconds left.');
  assert.equal(countdownAnnouncement('en', 2, 1, end), null);
  assert.equal(countdownAnnouncement('en', 6, 1, end), '1 second left.');
  assert.equal(countdownAnnouncement('en', 1, 0, end), end);
});
