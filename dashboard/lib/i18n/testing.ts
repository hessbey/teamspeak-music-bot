// Test helpers for translations (used by the *.test.ts files of every feature).

import assert from 'node:assert/strict';

/** Fails when an English text looks French: accented letters, French quotes or common French
 *  words. */
export function assertEnglish(text: string): void {
  assert.ok(!/[àâäçéèêëîïôöùûüÿœæ«»]/i.test(text), `French characters in an English text: ${text}`);
  const words = ` ${text.toLowerCase().replace(/[^a-z']+/g, ' ')} `;
  for (const w of [' le ', ' la ', ' les ', ' des ', ' du ', ' une ', ' est ', ' pas ', ' pour ', ' dans ', ' avec ', ' erreur ', ' titre ', ' titres ', ' tu ', ' ton ', ' ta ']) {
    assert.ok(!words.includes(w), `French word "${w.trim()}" in an English text: ${text}`);
  }
}

/** Every string (and every function called with sample arguments) of an English catalogue. */
export function walk(v: unknown, out: string[] = []): string[] {
  if (typeof v === 'string') out.push(v);
  else if (typeof v === 'function') out.push(String(v(2, 'x', 'y')));
  else if (v && typeof v === 'object') for (const x of Object.values(v)) walk(x, out);
  return out;
}
