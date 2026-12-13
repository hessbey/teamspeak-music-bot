// Guard tests for the texts of the dashboard frame (Shell, identity card, page not found):
// node --test components/catalogs.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS, type Catalog } from '../lib/i18n/core.ts';
import { assertEnglish, walk } from '../lib/i18n/testing.ts';
import { messages as identity } from './Identity.messages.ts';
import { messages as notFound } from './NotFound.messages.ts';
import { messages as shell } from './Shell.messages.ts';

const catalogs: Record<string, Catalog<object>> = { identity, notFound, shell };

test('the footer link announces GitHub and the new tab in both languages', () => {
  assert.match(shell.en.projectLink, /GitHub.*new tab/);
  assert.match(shell.fr.projectLink, /GitHub.*nouvel onglet/);
});

function keys(v: unknown, prefix = ''): string[] {
  if (!v || typeof v !== 'object') return [];
  return Object.entries(v).flatMap(([k, x]) => [`${prefix}${k}`, ...keys(x, `${prefix}${k}.`)]);
}

for (const [name, cat] of Object.entries(catalogs)) {
  test(`${name}: English texts, the same keys in every language`, () => {
    for (const s of walk(cat.en)) assertEnglish(s);
    for (const l of LANGS) assert.deepEqual(keys(cat[l]), keys(cat.en), `keys of ${l}`);
  });
}
