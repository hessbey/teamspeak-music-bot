// Tests for the Musique page header (components/music/audience.ts):
// node --test components/music/audience.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./audience') = await import('./audience' + '.ts');
const { audienceText, nameList } = mod;

test('only people who listen are named, in channel order', () => {
  assert.equal(audienceText(['Arthur', 'Merlin', 'Perceval'], ['Perceval', 'Arthur']), ' avec Arthur et Perceval');
  assert.equal(audienceText(['Arthur'], ['Arthur']), ' avec Arthur');
});

test('present without a listener, or empty channel', () => {
  assert.equal(audienceText(['Arthur', 'Merlin'], []), ', personne à l’écoute pour l’instant');
  assert.equal(audienceText([], []), ', seul pour l’instant');
  // A name that is no longer in the channel is not listed.
  assert.equal(audienceText([], ['Arthur']), ', seul pour l’instant');
});

test('list of names', () => {
  assert.equal(nameList(['A', 'B', 'C', 'D']), 'A, B, C et D');
  assert.equal(nameList(['A', 'B', 'C', 'D', 'E', 'F']), 'A, B, C et 3 autres');
});
