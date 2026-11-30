// 2D pixel-art turntable (40 × 30 drawing pixels, scaled up without smoothing): wooden base,
// platter (bare felt without a track), record, red label, tonearm resting on the record during
// playback, green light. Used when animations are off and when the browser cannot display the
// 3D scene (WebGL unavailable). Christmas theme: snow, Santa hat, holly and string of lights.
import styles from './Platine.module.css';

const W = 40;
const H = 30;

/** Drawing colours (module classes, fixed palette of the art style). */
type Key = keyof typeof FILL;
const FILL = {
  o: styles.cEncre,
  sh: styles.cOmbre,
  w1: styles.cBois6,
  w2: styles.cBois5,
  w3: styles.cBois3,
  w4: styles.cBois2,
  m1: styles.cPierre1,
  m0: styles.cPierre0,
  m2: styles.cPierre2,
  m3: styles.cPierre3,
  d: styles.cNuit0,
  g: styles.cNuit3,
  hl: styles.cNuit4,
  r: styles.cRouge1,
  rh: styles.cRouge2,
  y: styles.cPaille,
  k: styles.cMiel,
  on: styles.cHerbe2,
  f: styles.cSapin,
  fh: styles.cHerbe0,
  off: styles.cRouge0,
  sn: styles.cCreme,
  ss: styles.cCiel,
  bl: styles.cAzur,
} as const;

function inEllipse(x: number, y: number, cx: number, cy: number, rx: number, ry: number) {
  const dx = (x + 0.5 - cx) / rx;
  const dy = (y + 0.5 - cy) / ry;
  return dx * dx + dy * dy;
}

/** One-pixel line (Bresenham). */
function line(grid: (Key | null)[][], x0: number, y0: number, x1: number, y1: number, k: Key) {
  const dx = Math.abs(x1 - x0);
  const dy = -Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1;
  const sy = y0 < y1 ? 1 : -1;
  let err = dx + dy;
  for (;;) {
    grid[y0][x0] = k;
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * err;
    if (e2 >= dy) {
      err += dy;
      x0 += sx;
    }
    if (e2 <= dx) {
      err += dx;
      y0 += sy;
    }
  }
}

function draw(playing: boolean, disc: boolean, noel = false): (Key | null)[][] {
  const g: (Key | null)[][] = Array.from({ length: H }, () => Array<Key | null>(W).fill(null));
  // Shadow under the base.
  for (let x = 3; x <= 38; x++) g[27][x] = 'sh';
  for (let x = 4; x <= 37; x++) g[28][x] = 'sh';
  // Base: outline with cut corners, light wood top, darker front.
  for (let y = 3; y <= 26; y++) {
    for (let x = 1; x <= 38; x++) {
      const corner = (x === 1 || x === 38) && (y === 3 || y === 26);
      if (corner) continue;
      const edge = x === 1 || x === 38 || y === 3 || y === 26;
      g[y][x] = edge ? 'o' : y === 4 ? 'w1' : y <= 20 ? 'w2' : y === 21 ? 'o' : y === 25 ? 'w4' : 'w3';
    }
  }
  // Christmas theme: uneven layer of snow on top of the base (before the platter, which is drawn
  // over it), in drifts sticking out over the back edge with their own outline; bluish shadow at
  // the foot of the drifts and a few drips.
  if (noel) {
    const top = (x: number) =>
      x >= 4 && x <= 8 ? 1 : (x >= 3 && x <= 10) || (x >= 14 && x <= 18) || (x >= 23 && x <= 26) || x >= 35 ? 2 : 3;
    for (let x = 2; x <= 37; x++) {
      const t = top(x);
      g[t - 1][x] = 'o';
      for (let y = t; y <= 4; y++) g[y][x] = 'sn';
    }
    for (const x of [8, 9, 10, 17, 18, 25, 26]) g[4][x] = 'ss';
    for (const x of [6, 7, 12, 20, 29, 33, 34]) g[5][x] = 'ss';
  }
  // Metal platter (shifted down slightly: its thickness shows under the record).
  const cx = 15;
  const cy = 12;
  for (let y = 4; y <= 21; y++) {
    for (let x = 2; x <= 37; x++) {
      if (inEllipse(x, y, cx, cy + 1, 12, 8.2) <= 1) g[y][x] = 'm0';
      if (inEllipse(x, y, cx, cy + 0.5, 12, 8) <= 1) g[y][x] = 'm1';
    }
  }
  // Bare platter (no track): green felt and its ring. Otherwise: record, grooves, highlight and
  // label.
  for (let y = 4; y <= 20; y++) {
    for (let x = 2; x <= 30; x++) {
      const e = inEllipse(x, y, cx, cy, 11, 7.4);
      if (e > 1) continue;
      const r = Math.sqrt(e);
      if (!disc) {
        if (r <= 0.9) g[y][x] = r > 0.56 && r < 0.66 ? 'fh' : 'f';
        continue;
      }
      let k: Key = r > 0.93 ? 'o' : 'd';
      if (r <= 0.93 && ((r > 0.56 && r < 0.64) || (r > 0.76 && r < 0.84))) k = 'g';
      // Fixed highlight at the top left.
      const ang = Math.atan2(y + 0.5 - cy, x + 0.5 - cx);
      if (r > 0.42 && r < 0.9 && ang > -2.6 && ang < -2.0) k = 'hl';
      if (r <= 0.36) k = y + 0.5 < cy ? 'rh' : 'r';
      g[y][x] = k;
    }
  }
  // Spindle.
  g[cy - 1][cx - 1] = disc ? 'y' : 'm3';
  // Tonearm: round base, arm, head.
  const px = 32;
  const py = 6;
  const end = playing ? [23, 11] : [33, 17];
  line(g, px, py, end[0], end[1], 'm3');
  line(g, px + 1, py, end[0] + 1, end[1], 'm2');
  g[end[1]][end[0]] = 'o';
  g[end[1]][end[0] + 1] = 'o';
  g[end[1] + 1][end[0]] = 'm0';
  g[end[1] + 1][end[0] + 1] = 'm0';
  for (let y = py - 3; y <= py + 3; y++) {
    for (let x = px - 3; x <= px + 3; x++) {
      const e = inEllipse(x, y, px + 0.5, py + 0.5, 3, 2.6);
      if (e <= 1) g[y][x] = e > 0.55 ? 'o' : e > 0.2 ? 'm1' : 'm3';
    }
  }
  // Front: light and two buttons.
  g[23][4] = playing ? 'on' : 'off';
  g[23][5] = playing ? 'on' : 'off';
  for (const kx of [30, 34]) {
    g[22][kx] = 'k';
    g[22][kx + 1] = 'k';
    g[23][kx] = 'k';
    g[23][kx + 1] = 'o';
  }
  if (noel) decorate(g);
  return g;
}

/** Christmas decorations: hat on the tonearm base, sprig of holly in the corner, string of lights on the front. */
function decorate(g: (Key | null)[][]) {
  // Red hat with a white brim, drooping tip and pompom.
  const hat: [number, number, Key][] = [];
  for (let x = 29; x <= 35; x++) hat.push([x, 3, 'sn']);
  for (let x = 30; x <= 34; x++) hat.push([x, 2, x === 30 ? 'rh' : 'r']);
  for (let x = 31; x <= 34; x++) hat.push([x, 1, x === 31 ? 'rh' : 'r']);
  hat.push([34, 0, 'r'], [35, 0, 'r'], [36, 1, 'sn'], [37, 1, 'sn'], [36, 2, 'ss']);
  for (const [x, y, k] of hat) g[y][x] = k;
  // Holly: two leaves and three berries, at the top left of the base.
  const houx: [number, number, Key][] = [
    [2, 5, 'fh'], [3, 5, 'f'], [3, 6, 'f'], [2, 6, 'f'], [6, 5, 'f'], [7, 5, 'fh'], [6, 6, 'f'],
    [4, 6, 'r'], [5, 6, 'rh'], [4, 7, 'r'], [5, 7, 'r'],
  ];
  for (const [x, y, k] of houx) g[y][x] = k;
  // String of lights: bulbs under the edge of the front, between the light and the buttons.
  const bulbs: Key[] = ['r', 'k', 'on', 'bl'];
  for (let i = 0, x = 8; x <= 26; i++, x += 3) g[22][x] = bulbs[i % bulbs.length];
}

/** SVG paths (one per colour), row by row. */
function paths(grid: (Key | null)[][]): [Key, string][] {
  const out = new Map<Key, string>();
  grid.forEach((row, y) => {
    let x = 0;
    while (x < W) {
      const k = row[x];
      if (!k) {
        x += 1;
        continue;
      }
      const s = x;
      while (x < W && row[x] === k) x += 1;
      out.set(k, (out.get(k) ?? '') + `M${s} ${y}h${x - s}v1h-${x - s}z`);
    }
  });
  return [...out.entries()];
}

const DRAWN = {
  lecture: paths(draw(true, true)),
  arret: paths(draw(false, true)),
  vide: paths(draw(false, false)),
};
/** Same drawings, decorated for the Christmas theme. */
const NOEL = {
  lecture: paths(draw(true, true, true)),
  arret: paths(draw(false, true, true)),
  vide: paths(draw(false, false, true)),
};

export default function PlatineDessin({ playing, disc, noel = false }: { playing: boolean; disc: boolean; noel?: boolean }) {
  const drawn = (noel ? NOEL : DRAWN)[!disc ? 'vide' : playing ? 'lecture' : 'arret'];
  return (
    <svg
      className={styles.dessin}
      viewBox={`0 0 ${W} ${H}`}
      shapeRendering="crispEdges"
      aria-hidden="true"
      focusable="false"
    >
      {drawn.map(([k, d]) => (
        <path key={k} className={FILL[k]} d={d} />
      ))}
    </svg>
  );
}
