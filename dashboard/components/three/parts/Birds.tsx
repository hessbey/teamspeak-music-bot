// Flock of birds crossing the sky from time to time (by day, with full animations): small "v"
// shapes drawn with one-pixel lines, flapping their wings. To be placed in the sky group (which
// follows the camera).
//
// Before each crossing, the flock picks its height from what is displayed in front of the scene
// (free.ts): no page text in its strip, both ends in free sky, and nowhere an opaque block
// (header, poster, card) that would only half cover it. Without a free height, it waits for the
// next crossing. During the flight, the height is checked again (the page scrolls, the page
// changes); if it no longer fits, the flock fades out.
//
// Probing is spread over several frames (a few columns of the strip each time): it never slows
// down a whole frame.

import { useFrame, useThree } from '@react-three/fiber';
import { useRef } from 'react';
import * as THREE from 'three';

import { bundle, useOwned, useWorld } from '../context';
import { cachedProbe, memoGeneration, type Probe } from '../free';
import { FOV } from '../layout';

const TAN = Math.tan((FOV / 2) * (Math.PI / 180));
/** Distance of the flock in front of the camera. */
const D_BIRDS = 70;
/** The sky is drawn without depth testing (see Sky.tsx). */
const BEHIND = { depthTest: false, depthWrite: false } as const;

/**
 * Schedule (scene seconds): a crossing of CROSS s every CYCLE s, the first one FIRST s after the
 * page opens. Each crossing starts with LEAD s of scouting (choice of height), with the flock off screen.
 */
const CYCLE = 40;
const CROSS = 22;
const FIRST = 6;
const LEAD = 4;
/** Birds of the flock: offset (units) from the leader. */
const FLOCK: readonly [number, number][] = [[0, 0], [-1.8, -0.9], [-3.4, 0.4], [-5.2, -0.5]];
/** Wing beat (height of the wing tips) and undulation of each bird (units). */
const WING_UP = 0.35;
const WING_DOWN = 0.25;
const BOB = 0.3;
/** Vertical extent of the flock around its height. */
const FLOCK_TOP = 0.4 + WING_UP + BOB;
const FLOCK_BOTTOM = 0.9 + WING_DOWN + BOB;
/** Candidate heights (screen coordinates -1…1). */
const ALTITUDES = Array.from({ length: 21 }, (_, i) => 0.9 - i * 0.04);
/** Margin (CSS px) probed above and below the strip (frames drawn with a drop shadow). */
const EDGE_PAD = 8;
/** Step of the probing grid (CSS px): tight enough not to miss any line of text. */
const PROBE_X = 16;
const PROBE_Y = 8;
/** Columns probed per frame. */
const COLS_PER_FRAME = 12;
/** During the flight, the height is checked again at most every RECHECK seconds. */
const RECHECK = 0.5;

/** Ongoing probe of a strip: its height, its grid and the next column to probe. */
interface Scan {
  y: number;
  top: number;
  bottom: number;
  xs: number[];
  ys: number[];
  next: number;
}

interface Flight {
  /** Number of the crossing (-1 before the first). */
  cycle: number;
  /** Chosen height, null: no flock. */
  y: number | null;
  /** Heights still to try for this crossing. */
  queue: number[];
  scan: Scan | null;
  /** Probe memory at the last check, and the time of that check. */
  gen: number;
  checked: number;
  /** Expected end of the crossing (performance.now(), ms): the probe watches the answers until then. */
  until: number;
}

export default function Birds() {
  const { theme: t, sim, pace, layout } = useWorld();
  const gl = useThree((s) => s.gl);
  const size = useThree((s) => s.size);
  const lines = useRef<THREE.LineSegments>(null);

  const res = useOwned(() => {
    // Two segments per bird (left wing, right wing).
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(FLOCK.length * 4 * 3), 3));
    const mat = new THREE.LineBasicMaterial({ color: t.bird, ...BEHIND });
    return bundle({ geo, mat });
  }, [t]);

  const flight = useRef<Flight>({ cycle: -2, y: null, queue: [], scan: null, gen: -1, checked: 0, until: 0 });

  /** Prepares the probe of the strip the flock sweeps at height y, across the whole canvas width. */
  const startScan = (y: number): Scan => {
    const rect = gl.domElement.getBoundingClientRect();
    const ppu = size.height / 2 / (D_BIRDS * TAN);
    const cy = rect.top + ((1 - y) / 2) * size.height;
    const top = cy - FLOCK_TOP * ppu - EDGE_PAD;
    const bottom = cy + FLOCK_BOTTOM * ppu + EDGE_PAD;
    const x0 = rect.left + 4;
    const x1 = rect.left + size.width - 4;
    // Both ends first, then a fixed screen grid (the same points from one attempt to the next).
    const xs = [x0, x1];
    for (let x = Math.ceil(x0 / PROBE_X) * PROBE_X; x < x1; x += PROBE_X) xs.push(x);
    const ys = [top, bottom];
    for (let v = Math.ceil(top / PROBE_Y) * PROBE_Y; v < bottom; v += PROBE_Y) ys.push(v);
    return { y, top, bottom, xs, ys, next: 0 };
  };

  /**
     * Probes a few more columns. An end of the strip that is not in free sky, a text, or a partly
     * hidden column: refused. All columns passed: accepted.
     */
  const stepScan = (s: Scan, probe: Probe): 'ok' | 'non' | 'encore' => {
    const end = Math.min(s.xs.length, s.next + COLS_PER_FRAME);
    for (; s.next < end; s.next++) {
      const x = s.xs[s.next];
      if (s.next < 2 && (probe(x, s.top) !== 'ciel' || probe(x, s.bottom) !== 'ciel')) return 'non';
      const hidden = probe(x, s.top) === 'cache';
      for (const v of s.ys) {
        const c = probe(x, v);
        if (c === 'texte' || (c === 'cache') !== hidden) return 'non';
      }
    }
    return s.next >= s.xs.length ? 'ok' : 'encore';
  };

  useFrame(() => {
    const birds = lines.current;
    if (!birds) return;
    const f = flight.current;
    const tt = sim.t - FIRST;
    const cycle = tt < 0 ? -1 : Math.floor(tt / CYCLE);
    const phase = tt < 0 ? 0 : tt % CYCLE;
    const u = tt < 0 ? -1 : (phase - LEAD) / CROSS;
    // The chosen height holds until the end of the crossing: the probe watches its answers until then
    // (the flock only flies with full animations, where scene time follows real time).
    const now = performance.now();
    const probe = () => {
      f.until = now + (LEAD + CROSS - phase) * 1000;
      return cachedProbe({ watchUntil: f.until });
    };

    if (t.night || pace !== 'full' || cycle < 0) {
      f.y = null;
      f.queue = [];
      f.scan = null;
    } else if (cycle !== f.cycle) {
      // New crossing: candidate heights, from the closest to the desired height to the furthest.
      f.cycle = cycle;
      f.y = null;
      f.scan = null;
      f.queue = [...ALTITUDES].sort((p, q) => Math.abs(p - layout.birdsY) - Math.abs(q - layout.birdsY));
    } else if (u < 0) {
      // Scouting: one height after another, a few columns per frame.
      if (f.y === null && (f.scan || f.queue.length)) {
        if (!f.scan) f.scan = startScan(f.queue.shift() as number);
        const r = stepScan(f.scan, probe());
        if (r === 'ok') {
          f.y = f.scan.y;
          f.queue = [];
          f.gen = memoGeneration();
          f.checked = sim.t;
        }
        if (r !== 'encore') f.scan = null;
      }
    } else if (u < 1 && f.y !== null) {
      // In flight: the page may have scrolled or changed; is the chosen height still free? Also
      // re-checked if the crossing lasts longer than planned (slow frames): the probe would no longer
      // be watching its answers.
      if (!f.scan && (f.gen !== memoGeneration() || now > f.until) && sim.t - f.checked > RECHECK) {
        f.scan = startScan(f.y);
        f.gen = memoGeneration();
      }
      if (f.scan) {
        const r = stepScan(f.scan, probe());
        if (r === 'non') f.y = null;
        if (r !== 'encore') {
          f.scan = null;
          f.checked = sim.t;
        }
      }
    } else if (u >= 1) {
      f.y = null;
      f.scan = null;
    }

    birds.visible = f.y !== null && u >= 0 && u < 1;
    if (!birds.visible) return;
    const bw = D_BIRDS * TAN * layout.aspect;
    const pos = res.geo.attributes.position as THREE.BufferAttribute;
    const flap = Math.floor(sim.t * 5) % 2 === 0;
    const wy = flap ? WING_UP : -WING_DOWN;
    FLOCK.forEach(([ox, oy], k) => {
      const bx = -bw - 6 + u * (2 * bw + 12) + ox;
      const by = (f.y as number) * D_BIRDS * TAN + oy + Math.sin(sim.t * 1.3 + k) * BOB;
      const o = k * 4;
      pos.setXYZ(o, bx - 0.5, by + wy, 0);
      pos.setXYZ(o + 1, bx, by, 0);
      pos.setXYZ(o + 2, bx, by, 0);
      pos.setXYZ(o + 3, bx + 0.5, by + wy, 0);
    });
    pos.needsUpdate = true;
  });

  return (
    <lineSegments
      ref={lines}
      geometry={res.geo}
      material={res.mat}
      position={[0, 0, -D_BIRDS]}
      frustumCulled={false}
      visible={false}
      renderOrder={-1}
    />
  );
}
