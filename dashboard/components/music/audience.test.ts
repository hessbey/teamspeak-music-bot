// Tests for the Music page header (components/music/audience.ts):
// node --test components/music/audience.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./audience') = await import('./audience' + '.ts');
const { audienceText, nameList } = mod;

test('only people who listen are named, in channel order', () => {
  assert.equal(audienceText('fr', ['Arthur', 'Merlin', 'Perceval'], ['Perceval', 'Arthur']), ' avec Arthur et Perceval');
  assert.equal(audienceText('fr', ['Arthur'], ['Arthur']), ' avec Arthur');
});

test('present without a listener, or empty channel', () => {
  assert.equal(audienceText('fr', ['Arthur', 'Merlin'], []), ', personne à l’écoute pour l’instant');
  assert.equal(audienceText('fr', [], []), ', seul pour l’instant');
  // A name that is no longer in the channel is not listed.
  assert.equal(audienceText('fr', [], ['Arthur']), ', seul pour l’instant');
});

test('list of names', () => {
  assert.equal(nameList('fr', ['A', 'B', 'C', 'D']), 'A, B, C et D');
  assert.equal(nameList('fr', ['A', 'B', 'C', 'D', 'E', 'F']), 'A, B, C et 3 autres');
});

test('English header', () => {
  assert.equal(audienceText('en', ['Arthur', 'Merlin', 'Perceval'], ['Perceval', 'Arthur']), ' with Arthur and Perceval');
  assert.equal(audienceText('en', ['Arthur', 'Merlin'], []), ', nobody listening yet');
  assert.equal(audienceText('en', [], []), ', alone for now');
  assert.equal(nameList('en', ['A', 'B', 'C', 'D']), 'A, B, C, and D');
  assert.equal(nameList('en', ['A', 'B', 'C', 'D', 'E', 'F']), 'A, B, C, and 3 others');
});
