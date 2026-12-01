// Source colours, taken from the pixel palette of the art style. The order is FIXED and the
// colour follows the source, never its rank: a period change never repaints a source.
// Night: bright red, azure, light grass, honey, stone (walnut ink on top, ≥ 4.8:1).
// Day: banner red, blue, dark grass, ochre, stone (cream ink, or walnut on the ochre, ≥ 5.4:1).
// Pure module (Node tests load it directly): runtime imports keep their `.ts` extension.

import type { Lang } from '../../lib/i18n/core.ts';
import { messages } from './messages.ts';

type SourceKey = keyof (typeof messages)['en']['sources']['labels'];

export interface SourceDef {
  key: SourceKey;
  label: string;
  /** CSS variable of the colour (defined in Stats.module.css, day and night). */
  color: string;
  /** Ink of the text written ON the colour. */
  ink: string;
}

const COLORS: Omit<SourceDef, 'label'>[] = [
  { key: 'youtube', color: 'var(--src-1)', ink: 'var(--src-1-ink)' },
  { key: 'apple', color: 'var(--src-2)', ink: 'var(--src-2-ink)' },
  { key: 'spotify', color: 'var(--src-3)', ink: 'var(--src-3-ink)' },
  { key: 'soundcloud', color: 'var(--src-4)', ink: 'var(--src-4-ink)' },
  { key: 'autre', color: 'var(--src-5)', ink: 'var(--src-5-ink)' },
];

/** Every source in the fixed order, labelled in the language. */
export function sources(lang: Lang): SourceDef[] {
  const labels = messages[lang].sources.labels;
  return COLORS.map((c) => ({ ...c, label: labels[c.key] }));
}

/** Known source (unknown names are grouped under "Autre" / "Other"). */
export function sourceDef(lang: Lang, name: string | null | undefined): SourceDef {
  const all = sources(lang);
  return all.find((s) => s.key === name) ?? all[all.length - 1];
}

export interface SourceShare extends SourceDef {
  plays: number;
  secs: number;
}

/** Breakdown in the fixed order, absent sources removed. */
export function sourceShares(lang: Lang, list: { name: string; plays: number; secs: number }[]): SourceShare[] {
  const acc = new Map<string, SourceShare>();
  for (const s of list) {
    const def = sourceDef(lang, s.name);
    const cur = acc.get(def.key) ?? { ...def, plays: 0, secs: 0 };
    cur.plays += s.plays;
    cur.secs += s.secs;
    acc.set(def.key, cur);
  }
  return sources(lang)
    .map((d) => acc.get(d.key))
    .filter((s): s is SourceShare => !!s && s.plays > 0);
}
