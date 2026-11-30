// Source colours, taken from the pixel palette of the art style. The order is FIXED and the
// colour follows the source, never its rank: a period change never repaints a source.
// Night: bright red, azure, light grass, honey, stone (walnut ink on top, ≥ 4.8:1).
// Day: banner red, blue, dark grass, ochre, stone (cream ink, or walnut on the ochre, ≥ 5.4:1).

import { SOURCE_LABELS } from '@/lib/format';

export interface SourceDef {
  key: string;
  label: string;
  /** CSS variable of the colour (defined in Stats.module.css, day and night). */
  color: string;
  /** Ink of the text written ON the colour. */
  ink: string;
}

export const SOURCES: SourceDef[] = [
  { key: 'youtube', label: SOURCE_LABELS.youtube, color: 'var(--src-1)', ink: 'var(--src-1-ink)' },
  { key: 'apple', label: SOURCE_LABELS.apple, color: 'var(--src-2)', ink: 'var(--src-2-ink)' },
  { key: 'spotify', label: SOURCE_LABELS.spotify, color: 'var(--src-3)', ink: 'var(--src-3-ink)' },
  { key: 'soundcloud', label: SOURCE_LABELS.soundcloud, color: 'var(--src-4)', ink: 'var(--src-4-ink)' },
  { key: 'autre', label: SOURCE_LABELS.autre, color: 'var(--src-5)', ink: 'var(--src-5-ink)' },
];

/** Known source (unknown names are grouped under "Autre"). */
export function sourceDef(name: string | null | undefined): SourceDef {
  return SOURCES.find((s) => s.key === name) ?? SOURCES[SOURCES.length - 1];
}

export interface SourceShare extends SourceDef {
  plays: number;
  secs: number;
}

/** Breakdown in the fixed order, absent sources removed. */
export function sourceShares(list: { name: string; plays: number; secs: number }[]): SourceShare[] {
  const acc = new Map<string, SourceShare>();
  for (const s of list) {
    const def = sourceDef(s.name);
    const cur = acc.get(def.key) ?? { ...def, plays: 0, secs: 0 };
    cur.plays += s.plays;
    cur.secs += s.secs;
    acc.set(def.key, cur);
  }
  return SOURCES.map((d) => acc.get(d.key)).filter((s): s is SourceShare => !!s && s.plays > 0);
}
