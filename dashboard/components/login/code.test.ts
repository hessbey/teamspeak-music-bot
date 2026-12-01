// Tests for the sign-in page functions (components/login/code.ts):
// node --test components/login/code.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGS } from '../../lib/i18n/core.ts';
import { assertEnglish, walk } from '../../lib/i18n/testing.ts';
import { messages } from './messages.ts';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./code') = await import('./code' + '.ts');
const { botText, codeDigits, fmtClock, fmtWait, frenchSpaces, isCompleteCode, matchRange, moveActive, sanitizeCode, secondsLeft, typedIsSuggestion, withWait } = mod;

/** Part shown in bold, to read expectations at a glance. */
const bold = (name: string, typed: string) => {
  const r = matchRange(name, typed);
  return r ? name.slice(r[0], r[1]) : null;
};

test('code input: digits and spaces, 7 characters at most', () => {
  assert.equal(sanitizeCode('482 913'), '482 913');
  assert.equal(sanitizeCode('482-913'), '482 913');
  assert.equal(sanitizeCode('a4b8c2'), '482');
  assert.equal(sanitizeCode('48291345'), '4829134');
  assert.equal(codeDigits('482 913'), '482913');
  assert.ok(isCompleteCode('482 913'));
  assert.ok(isCompleteCode('000123'));
  assert.ok(!isCompleteCode('48291'));
  assert.ok(!isCompleteCode('4829134'));
});

test('countdowns', () => {
  assert.equal(secondsLeft(10_000, 0), 10);
  assert.equal(secondsLeft(10_000, 9_001), 1);
  assert.equal(secondsLeft(10_000, 10_000), 0);
  assert.equal(secondsLeft(10_000, 12_000), 0);
  assert.equal(fmtClock(300), '5:00');
  assert.equal(fmtClock(299), '4:59');
  assert.equal(fmtClock(9), '0:09');
  assert.equal(fmtClock(-3), '0:00');
});

test('wait delays in seconds then in minutes', () => {
  assert.equal(fmtWait(0.2), '1 s');
  assert.equal(fmtWait(23), '23 s');
  assert.equal(fmtWait(59), '59 s');
  assert.equal(fmtWait(60), '1 min');
  assert.equal(fmtWait(61), '2 min');
  assert.equal(fmtWait(900), '15 min');
});

test('the delay is added to the message only when the bot does not give it', () => {
  assert.equal(withWait('fr', "Un code vient d'être envoyé : attends avant d'en redemander un.", 16), "Un code vient d'être envoyé : attends avant d'en redemander un. Réessaie dans 16 s.");
  assert.equal(withWait('fr', "Trop d'essais.", 845), "Trop d'essais. Réessaie dans 15 min.");
  assert.equal(withWait('fr', 'Trop de demandes de code.', 42), 'Trop de demandes de code. Réessaie dans 42 s.');
  assert.equal(withWait('fr', 'Doucement', 120), 'Doucement. Réessaie dans 2 min.');
  assert.equal(withWait('fr', "Trop d'essais. Réessaie dans 15 minute(s).", 900), "Trop d'essais. Réessaie dans 15 minute(s).");
  assert.equal(withWait('fr', 'Trop de demandes en ce moment, réessaie dans 8 s.', 8), 'Trop de demandes en ce moment, réessaie dans 8 s.');
  assert.equal(
    withWait('fr', "Un code vient d'être envoyé : attends 28 s avant d'en redemander un.", 28),
    "Un code vient d'être envoyé : attends 28 s avant d'en redemander un.",
  );
  assert.equal(withWait('fr', 'Trop de demandes en ce moment, réessaie dans quelques minutes.', 60), 'Trop de demandes en ce moment, réessaie dans quelques minutes.');
  assert.equal(withWait('fr', 'Patiente 2 min.', 120), 'Patiente 2 min.');
  assert.equal(withWait('fr', 'Bloqué pour 1 h.', 3600), 'Bloqué pour 1 h.');
  // A number that is not a duration does not count.
  assert.equal(withWait('fr', 'Plus que 3 essais sur 5.', 30), 'Plus que 3 essais sur 5. Réessaie dans 30 s.');
  assert.equal(withWait('fr', 'Code incorrect.', undefined), 'Code incorrect.');
  assert.equal(withWait('fr', 'Code incorrect.', 0), 'Code incorrect.');
});

test('no-break spaces before high punctuation and inside guillemets', () => {
  assert.equal(frenchSpaces('Tu as quitté le serveur TeamSpeak : reconnecte-toi.'), 'Tu as quitté le serveur TeamSpeak\u00a0: reconnecte-toi.');
  assert.equal(frenchSpaces('Code envoyé à « Arthur » !'), 'Code envoyé à «\u00a0Arthur\u00a0»\u00a0!');
  assert.equal(frenchSpaces('Sans ponctuation'), 'Sans ponctuation');
  assert.equal(frenchSpaces(''), '');
});

test('typed part: start of the nickname or start of a word', () => {
  assert.equal(bold('Arthur', 'ar'), 'Ar');
  assert.equal(bold('Arthur', 'ARTH'), 'Arth');
  assert.equal(bold('Roi_Arthur', 'art'), 'Art');
  assert.equal(bold('le.Roi-Arthur|FR', 'fr'), 'FR');
  assert.equal(bold('Perceval de Galles', 'gal'), 'Gal');
  assert.equal(bold('Perceval de Galles', 'de g'), 'de G');
  // Not in the middle of a word, nor under 2 characters.
  assert.equal(bold('Arthur', 'th'), null);
  assert.equal(bold('Arthur', 'a'), null);
  assert.equal(bold('Arthur', 'merlin'), null);
});

test('typed part: accents, ligatures and case ignored', () => {
  assert.equal(bold('Guenièvre', 'guenie'), 'Gueniè');
  assert.equal(bold('Élodie', 'elo'), 'Élo');
  assert.equal(bold('Œdipe', 'oe'), 'Œ');
  assert.equal(bold('Œdipe', 'oed'), 'Œd');
  assert.equal(bold('Œdipe', 'o'), null);
  // Accent written separately (decomposed form): it stays attached to its letter.
  const decomposed = 'Ele\u0301onore';
  assert.equal(bold(decomposed, 'elé'), 'Ele\u0301');
  assert.equal(bold('  Merlin  ', '  mer'), 'Mer');
});

test('typed nickname identical to a suggestion', () => {
  assert.ok(typedIsSuggestion(['Lancelot', 'Perceval'], 'Lancelot'));
  assert.ok(typedIsSuggestion(['Lancelot'], '  Lancelot '));
  // Prefix only, or different case: the list is still useful.
  assert.ok(!typedIsSuggestion(['Lancelot'], 'Lance'));
  assert.ok(!typedIsSuggestion(['Lancelot'], 'lancelot'));
  assert.ok(!typedIsSuggestion([], 'Lancelot'));
  assert.ok(!typedIsSuggestion([''], '  '));
});

test('moving through the list, wrapping around', () => {
  assert.equal(moveActive(-1, 3, 1), 0);
  assert.equal(moveActive(-1, 3, -1), 2);
  assert.equal(moveActive(0, 3, 1), 1);
  assert.equal(moveActive(2, 3, 1), 0);
  assert.equal(moveActive(0, 3, -1), 2);
  assert.equal(moveActive(5, 3, 1), 0);
  assert.equal(moveActive(0, 0, 1), -1);
});

test('English wait delays', () => {
  assert.equal(withWait('en', 'Too many attempts.', 845), 'Too many attempts. Try again in 15 min.');
  assert.equal(withWait('en', 'Slow down', 42), 'Slow down. Try again in 42 s.');
  // A delay already given (in either language) is not repeated.
  assert.equal(withWait('en', 'Too many requests, try again in 8 s.', 8), 'Too many requests, try again in 8 s.');
  assert.equal(withWait('en', 'Wait 15 minutes.', 900), 'Wait 15 minutes.');
  assert.equal(withWait('en', 'Blocked for 2 hours.', 7200), 'Blocked for 2 hours.');
  assert.equal(withWait('en', 'Try again in a few minutes.', 60), 'Try again in a few minutes.');
  assert.equal(withWait('en', 'Code sent: wait 28 seconds before asking again.', 28), 'Code sent: wait 28 seconds before asking again.');
});

test('bot messages: French typography in French only', () => {
  assert.equal(botText('fr', 'Code envoyé à « Arthur » !'), 'Code envoyé à «\u00a0Arthur\u00a0»\u00a0!');
  assert.equal(botText('en', 'Code sent: check TeamSpeak !'), 'Code sent: check TeamSpeak !');
});

test('sign-in texts: English, and the same keys in every language', () => {
  for (const s of walk(messages.en)) assertEnglish(s);
  for (const l of LANGS) assert.deepEqual(Object.keys(messages[l]), Object.keys(messages.en));
});
