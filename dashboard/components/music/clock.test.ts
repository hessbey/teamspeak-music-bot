// Tests for the current track's clock (components/music/clock.ts):
// node --test components/music/clock.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { PlayClock } from './clock.ts';

test('paused, a nearby seek is taken as is', () => {
  const c = new PlayClock();
  c.sync(4, 61, true);
  assert.equal(c.read(), 61);
  // Only one second further: while paused, nothing to smooth.
  c.sync(4, 62, true);
  assert.equal(c.read(), 62);
  c.sync(4, 60, true);
  assert.equal(c.read(), 60);
});

test('playing, a small drift is smoothed', () => {
  const c = new PlayClock();
  c.sync(4, 30, false);
  c.sync(4, 31, false);
  const p = c.read();
  assert.ok(p > 30 && p < 31, `${p}`);
  // Large gap (seek): hard resync.
  c.sync(4, 120, false);
  assert.ok(Math.abs(c.read() - 120) < 0.1);
});

test('the duration caps the estimate even after a track change', () => {
  const c = new PlayClock();
  c.sync(4, 180, true);
  c.duration = 180;
  c.sync(5, 90, true);
  c.duration = 89;
  assert.equal(c.read(), 89);
  c.duration = null;
  assert.equal(c.read(), 90);
});
