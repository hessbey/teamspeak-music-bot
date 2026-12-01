// Pixel shield for each source: a 16 × 18 pixel shield drawn cell by cell (ink outline, source
// enamel, highlight at the top, shadow on the right) bearing a cream pictogram.
// Shown at a whole-number scale (×1, ×2, ×3 or ×4): all pixels stay equal.

import { SOURCE_LABELS } from '@/lib/format';
import type { Lang } from '@/lib/i18n';
import { messages } from './messages';
import s from './sources.module.css';

/** Empty shield. k: outline, h: highlight, f: enamel, d: shadow, '.': transparent. */
const SHIELD = `
kkkkkkkkkkkkkkkk
khhhhhhhhhhhhhhk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
khffffffffffffdk
kfffffffffffffdk
.kffffffffffffk.
.kfffffffffffdk.
..kffffffffffk..
...kfffffffdk...
....kkffffkk....
......kkkk......`;

/** Pictograms (10 × 10, placed at x = 3, y = 3). '#': cream, '.': enamel. */
const CHARGES: Record<string, string> = {
  youtube: `
..........
.########.
##########
###.######
###..#####
###...####
###..#####
###.######
##########
.########.`,
  spotify: `
...####...
.########.
##########
#.......##
##########
##.....###
##########
###...####
.########.
...####...`,
  apple: `
...#######
...#######
...#.....#
...#.....#
...#.....#
...#.....#
.###...###
####..####
####..####
.##....##.`,
  soundcloud: `
..........
.....###..
....#####.
..#.######
#.#.######
#.#.######
#.#.######
..........
..........
..........`,
  file: `
..........
##.#######
##.#######
..........
##.#######
##.#######
..........
##.#######
##.#######
..........`,
  autre: `
.....####.
.....#####
.....#..##
.....#....
.....#....
.....#....
..####....
.#####....
.#####....
..###.....`,
};

const W = 16;
const H = 18;

function grid(art: string): string[] {
  return art.replace(/^\n/, '').split('\n');
}

/** SVG path of a letter's cells (one horizontal band per run of cells). */
function runs(rows: string[], ch: string): string {
  let d = '';
  rows.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      if (row[x] !== ch) {
        x++;
        continue;
      }
      const start = x;
      while (x < row.length && row[x] === ch) x++;
      d += `M${start} ${y}h${x - start}v1h-${x - start}z`;
    }
  });
  return d;
}

interface Paths {
  k: string;
  h: string;
  f: string;
  d: string;
  w: string;
}

const cache = new Map<string, Paths>();

function paths(source: string): Paths {
  const key = source in CHARGES ? source : 'autre';
  const hit = cache.get(key);
  if (hit) return hit;
  const rows = grid(SHIELD).map((r) => r.split(''));
  grid(CHARGES[key]).forEach((line, y) => {
    for (let x = 0; x < line.length; x++) if (line[x] === '#') rows[y + 3][x + 3] = 'w';
  });
  const flat = rows.map((r) => r.join(''));
  const p: Paths = { k: runs(flat, 'k'), h: runs(flat, 'h'), f: runs(flat, 'f'), d: runs(flat, 'd'), w: runs(flat, 'w') };
  cache.set(key, p);
  return p;
}

export function sourceClass(source: string): string {
  return (s as Record<string, string>)[source] ?? s.autre;
}

/** Brand names: the same in every language. */
const BRANDS: Record<string, string> = {
  youtube: 'YouTube',
  spotify: 'Spotify',
  apple: 'Apple Music',
  soundcloud: 'SoundCloud',
};

/** Name of a source in `lang`: the brand, "Queue" for a saved queue, "Other" otherwise. */
export function sourceName(lang: Lang, source: string): string {
  return BRANDS[source] ?? messages[lang].sources[source === 'file' ? 'file' : 'autre'];
}

/** French name of a source. Kept for callers outside this folder that do not pass a language yet
 *  (components/blindtest/Launch.tsx); new code uses `sourceName`. */
export function sourceLabel(source: string): string {
  return SOURCE_LABELS[source] ?? SOURCE_LABELS.autre;
}

/** Shield of the source. Decorative by default; `title` makes it explicit.
 *  scale: whole-number scaling (1: 16 × 18 px, 2: 32 × 36 px…). */
export default function SourceCrest({
  source,
  title,
  className,
  scale = 2,
}: {
  source: string;
  title?: string;
  className?: string;
  scale?: 1 | 2 | 3 | 4;
}) {
  const p = paths(source);
  return (
    <span className={`${s.wrap} ${sourceClass(source)} ${className ?? ''}`}>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        width={W * scale}
        height={H * scale}
        shapeRendering="crispEdges"
        className={s.crest}
        role={title ? 'img' : undefined}
        aria-label={title}
        aria-hidden={title ? undefined : true}
        focusable="false"
      >
        <path d={p.f} className={s.field} />
        <path d={p.h} className={s.hi} />
        <path d={p.d} className={s.deep} />
        <path d={p.w} className={s.charge} />
        <path d={p.k} className={s.rim} />
      </svg>
    </span>
  );
}
