// Half-timbered houses: light daub, wooden beams, jettied upper floor, gable roof, stone chimney.
// The windows are kept separately (lit at night, some go out).

import type { Builder } from '../build';
import type { Ramp, Theme } from '../palette';

export interface HouseSpec {
  x: number;
  z: number;
  /** Width (façade) and depth. */
  w: number;
  d: number;
  /** Height of the ground floor and the upper floor (0: no upper floor). */
  h1: number;
  h2: number;
  roof: 'red' | 'thatch' | 'slate';
  /** Chimney: offset along the façade (-0.5…0.5), or null. */
  chimney: number | null;
  /** Slight rotation to break the alignment. */
  ry?: number;
}

export interface HouseOut {
  /** Top of the chimney (local village coordinates), for the smoke. */
  smoke: [number, number, number] | null;
  /** Ridge height. */
  top: number;
}

const BEAM = 0.16;

function roofRamp(t: Theme, kind: HouseSpec['roof']): Ramp {
  return kind === 'red' ? t.roofRed : kind === 'thatch' ? t.roofThatch : t.roofSlate;
}

/**
 * Builds a house into `walls` (volumes) and its windows into `lit` (lit at night) or `late`
 * (windows of early sleepers).
 */
export function house(walls: Builder, lit: Builder, late: Builder, t: Theme, h: HouseSpec, lateIndex = -1): HouseOut {
  const { x, z, w, d, h1, h2 } = h;
  const ry = h.ry ?? 0;
  const cos = Math.cos(ry);
  const sin = Math.sin(ry);
  // Local point of the house (lx along the façade, lz towards the front) into the village frame.
  const at = (lx: number, lz: number) => ({ x: x + lx * cos + lz * sin, z: z - lx * sin + lz * cos });
  const place = (lx: number, y: number, lz: number) => ({ ...at(lx, lz), y, ry });

  // Ground floor and jettied upper floor.
  walls.box(w, h1, d, t.plaster, place(0, 0, 0));
  const top1 = h1;
  let top = h1;
  if (h2 > 0) {
    walls.box(w + 0.3, h2, d + 0.3, t.plaster, place(0, h1, 0));
    // Overhanging floor beam.
    walls.box(w + 0.42, BEAM, d + 0.42, t.timber, place(0, h1 - BEAM / 2, 0));
    top = h1 + h2;
  }
  // Timber framing on the façade: corner posts, top beam, diagonal brace on the upper floor.
  const front = d / 2 + 0.03;
  for (const side of [-1, 1]) {
    walls.box(BEAM, h1, 0.06, t.timber, place(side * (w / 2 - BEAM / 2), 0, front));
    if (h2 > 0) walls.box(BEAM, h2, 0.06, t.timber, place(side * ((w + 0.3) / 2 - BEAM / 2), h1, front + 0.15));
  }
  walls.box(w, BEAM, 0.06, t.timber, place(0, top1 - BEAM, front));
  if (h2 > 0) {
    const fz = front + 0.15;
    walls.box(w + 0.3, BEAM, 0.06, t.timber, place(0, top - BEAM, fz));
    walls.box(BEAM, h2, 0.06, t.timber, place(0, h1, fz));
    const diag = Math.hypot(w / 2, h2) * 0.9;
    const ang = Math.atan2(h2, w / 2);
    walls.box(BEAM, diag, 0.06, t.timber, { ...place(-w / 4 - 0.05, h1 + 0.05, fz), rz: -(Math.PI / 2 - ang) });
    walls.box(BEAM, diag, 0.06, t.timber, { ...place(w / 4 + 0.05, h1 + 0.05, fz), rz: Math.PI / 2 - ang });
  }

  // Door and ground-floor windows.
  walls.panel(0.62, Math.min(1.05, h1 - 0.3), t.door, place(-w * 0.22, 0, front + 0.01));
  // "Late" windows are painted white: their material gives the colour (lit or not).
  const win = (target: Builder, lx: number, y: number, lz: number, ww = 0.5, wh = 0.5) =>
    target.panel(ww, wh, target === late ? '#ffffff' : t.window, place(lx, y, lz));
  win(lit, w * 0.2, h1 * 0.38, front + 0.02);
  if (h2 > 0) {
    win(lateIndex === 0 ? late : lit, -w * 0.28, h1 + h2 * 0.3, front + 0.17, 0.46, 0.5);
    win(lateIndex === 1 ? late : lit, w * 0.28, h1 + h2 * 0.3, front + 0.17, 0.46, 0.5);
  }

  // Overhanging roof.
  const rw = (h2 > 0 ? w + 0.3 : w) + 0.5;
  const rd = (h2 > 0 ? d + 0.3 : d) + 0.6;
  const rh = Math.min(1.7, rd * 0.55);
  walls.roof(rw, rh, rd, roofRamp(t, h.roof), place(0, top, 0));

  // Stone chimney through the back slope.
  let smoke: HouseOut['smoke'] = null;
  if (h.chimney !== null) {
    const cx = h.chimney * (rw - 0.8);
    const cy = top + rh * 0.55;
    walls.box(0.42, rh * 0.45 + 0.55, 0.42, t.stone, place(cx, cy - 0.2, -rd * 0.18));
    const p = at(cx, -rd * 0.18);
    smoke = [p.x, cy + rh * 0.45 + 0.4, p.z];
  }
  return { smoke, top: top + rh };
}
