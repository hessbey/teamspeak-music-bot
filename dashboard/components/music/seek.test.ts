// Tests for karaoke "go to a line" (components/music/seek.ts):
// node --test components/music/seek.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./seek') = await import('./seek' + '.ts');
const { aimReached, clockText, currentLine, lineAt, lineExcerpt, seekLabel, seekTarget } = mod;

const LINES: [number, string][] = [
  [12.4, 'Premier vers'],
  [18.9, ''],
  [83.45, 'Et le refrain revient encore une fois sur la place du village'],
  [95, 'Dernier vers'],
];

test('current line', () => {
  assert.equal(lineAt(LINES, 0), -1);
  assert.equal(lineAt(LINES, 12.4), 0);
  assert.equal(lineAt(LINES, 83), 1);
  assert.equal(lineAt(LINES, 500), 3);
  assert.equal(lineAt([], 10), -1);
});

test('sent position: the whole second before the line, clamped', () => {
  assert.equal(seekTarget(83.45, 200), 83);
  assert.equal(seekTarget(12, 200), 12);
  assert.equal(seekTarget(-2, 200), 0);
  assert.equal(seekTarget(Number.NaN, 200), 0);
  assert.equal(seekTarget(250, 200), 199);
  assert.equal(seekTarget(250, null), 250);
});

test('accessible name of the line', () => {
  assert.equal(clockText(83.45), '1:23');
  assert.equal(clockText(3723), '1:02:03');
  assert.equal(seekLabel('fr', 83.45, 'Premier vers'), 'Aller à 1:23 : Premier vers');
  assert.equal(seekLabel('fr', 18.9, '  '), 'Aller à 0:18 : pause instrumentale');
  assert.equal(lineExcerpt('fr', LINES[2][1]), 'Et le refrain revient encore une fois…');
  assert.equal(lineExcerpt('fr', 'a'.repeat(60)), `${'a'.repeat(40)}…`);
  assert.equal(lineExcerpt('fr', '  Un   vers\tcourt '), 'Un vers court');
});

test('accessible name of the line in English', () => {
  assert.equal(seekLabel('en', 83.45, 'First verse'), 'Go to 1:23: First verse');
  assert.equal(seekLabel('en', 18.9, '  '), 'Go to 0:18: instrumental break');
});

test('end of the wait for the target line', () => {
  // The bot is still waiting for audio: still pending.
  assert.equal(aimReached(LINES, 2, 3, 96, true), false);
  // Resume at 83 s, just before the targeted line (which starts at 83.45 s).
  assert.equal(aimReached(LINES, 2, 1, 83, false), false);
  assert.equal(aimReached(LINES, 2, 2, 83.5, false), true);
  // Position elsewhere: stop waiting.
  assert.equal(aimReached(LINES, 2, 0, 15, false), true);
  assert.equal(aimReached(LINES, 2, 3, 100, false), true);
  // Lyrics replaced.
  assert.equal(aimReached(LINES, 9, -1, 0, false), true);
});

test('chosen line: current as soon as playback resumes, just before its start', () => {
  // Resume at 83 s for line 2, which starts at 83.45 s (while paused, the position stays at 83).
  const hold = { i: 2, from: 83 };
  assert.equal(currentLine(LINES, 83, null), 1);
  assert.equal(currentLine(LINES, 83, hold), 2);
  assert.equal(currentLine(LINES, 82.7, hold), 2, 'clock drift tolerated');
  assert.equal(currentLine(LINES, 90, hold), 2);
  assert.equal(currentLine(LINES, 96, hold), 3);
  // Old position (clock not resynced yet) or another seek: line at the position.
  assert.equal(currentLine(LINES, 15, hold), 0);
  assert.equal(currentLine(LINES, 50, hold), 1);
  assert.equal(currentLine(LINES, 83, { i: 9, from: 83 }), 1, 'lyrics replaced');
});
