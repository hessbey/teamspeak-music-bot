// Tests for the language rules and formatting (lib/i18n): node --test lib/i18n/i18n.test.ts
// (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { browserLang, isLang, langOfTag, LANGS, resolveLang, type Catalog } from './core.ts';
import { fmtDate, fmtHours, fmtNumber, fmtRelative, isPlural, plural } from './format.ts';
import { messages as common } from './messages.ts';
import { assertEnglish, walk } from './testing.ts';

test('language tags and browser preferences', () => {
  assert.equal(langOfTag('fr-CH'), 'fr');
  assert.equal(langOfTag('EN_us'), 'en');
  assert.equal(langOfTag('de'), null);
  assert.equal(langOfTag(undefined), null);
  assert.equal(browserLang(['de-DE', 'fr-FR', 'en']), 'fr');
  assert.equal(browserLang(['it']), null);
  assert.ok(isLang('en') && isLang('fr') && !isLang('de') && !isLang(null));
});

test('resolution order: choice, bot, browser, English', () => {
  assert.equal(resolveLang('fr', 'en', 'en'), 'fr');
  assert.equal(resolveLang(null, 'fr', 'en'), 'fr');
  assert.equal(resolveLang(null, null, 'fr'), 'fr');
  assert.equal(resolveLang(null, null, null), 'en');
});

test('numbers, plurals and dates follow the language', () => {
  assert.equal(fmtNumber('en', 12345), '12,345');
  assert.equal(fmtNumber('fr', 12345).replace(/\s/g, ' '), '12 345');
  assert.ok(isPlural('en', 0) && !isPlural('en', 1) && isPlural('en', 2));
  assert.ok(!isPlural('fr', 0) && !isPlural('fr', 1) && isPlural('fr', 2));
  assert.equal(plural('en', 1, 'track', 'tracks'), '1 track');
  assert.equal(plural('en', 0, 'track', 'tracks'), '0 tracks');
  assert.equal(plural('fr', 0, 'titre', 'titres'), '0 titre');
  assert.equal(plural('fr', 2, 'titre', 'titres'), '2 titres');
  const noon = Date.UTC(2026, 11, 1, 12) / 1000;
  assert.equal(fmtDate('en', noon), 'December 1, 2026');
  assert.equal(fmtDate('fr', noon), '1 décembre 2026');
  assert.equal(fmtRelative('en', noon - 180, noon), '3 minutes ago');
  assert.equal(fmtRelative('fr', noon - 180, noon), 'il y a 3 minutes');
  assert.equal(fmtRelative('en', noon + 2 * 86400, noon), 'in 2 days');
});

test('long durations', () => {
  assert.equal(fmtHours('fr', 3 * 3600 + 5 * 60), '3 h 05');
  assert.equal(fmtHours('en', 3 * 3600 + 5 * 60), '3 h 5 min');
  assert.equal(fmtHours('fr', 42 * 60), '42 min');
  assert.equal(fmtHours('en', 42 * 60), '42 min');
  assert.equal(fmtHours('fr', 50 * 3600), '2 j 2 h');
  assert.equal(fmtHours('en', 50 * 3600), '2 d 2 h');
});

test('English catalogues contain no French', async () => {
  const catalogs: Catalog<unknown>[] = [common];
  for (const c of catalogs) {
    for (const s of walk(c.en)) assertEnglish(s);
    // Every language has the same keys.
    for (const l of LANGS) assert.deepEqual(Object.keys(c[l] as object).sort(), Object.keys(c.en as object).sort());
  }
  assert.throws(() => assertEnglish('La file est vide.'));
  assert.throws(() => assertEnglish('Réglages'));
});
