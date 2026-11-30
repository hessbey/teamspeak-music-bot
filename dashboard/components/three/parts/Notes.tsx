// Pixel music notes flying away during playback: from the tavern window and from the top of the
// keep (the castle minstrel). They drift towards the nearest screen edge, and a note only takes
// off if its path passes behind no page text (free.ts) and not in front of the sun or moon.
// They stop appearing when paused; those already in the air finish their flight.

import { useFrame, useThree } from '@react-three/fiber';
import { useRef } from 'react';
import * as THREE from 'three';

import { patternTexture } from '../build';
import { bundle, useOwned, useWorld } from '../context';
import { cachedProbe, clearBox, memoGeneration, overlaps, type Box, type Probe } from '../free';
import { D_ORB, FOV, ORB_R } from '../layout';

/** Eighth note and sixteenth note, drawn on a grid (the outline is added automatically). */
const CROCHE = [
  '...#...',
  '...##..',
  '...#.#.',
  '...#..#',
  '...#...',
  '.###...',
  '####...',
  '####...',
  '.##....',
];
const DOUBLE = [
  '...#######',
  '...#######',
  '...#.....#',
  '...#.....#',
  '...#.....#',
  '.###...###',
  '####..####',
  '####..####',
  '.##....##.',
];

/** Adds a one-pixel outline ("k") around the drawing ("x"). */
function outlined(rows: readonly string[]): string[] {
  const h = rows.length + 2;
  const w = Math.max(...rows.map((r) => r.length)) + 2;
  const filled = (x: number, y: number) => rows[y - 1]?.[x - 1] === '#';
  const out: string[] = [];
  for (let y = 0; y < h; y++) {
    let line = '';
    for (let x = 0; x < w; x++) {
      if (filled(x, y)) line += 'x';
      else {
        let near = false;
        for (let dy = -1; dy <= 1 && !near; dy++) for (let dx = -1; dx <= 1 && !near; dx++) near = filled(x + dx, y + dy);
        line += near ? 'k' : '.';
      }
    }
    out.push(line);
  }
  return out;
}

const GLYPHS = [outlined(CROCHE), outlined(DOUBLE)];
const TAN = Math.tan((FOV / 2) * (Math.PI / 180));
const POOL = 8;
/** Possible drifts of a note (horizontal offset at the end of the flight, in units before scaling). */
const DRIFTS = [0.35, 0.55, 0.75];
/** Sideways sway of a note during its flight (units before scaling). */
const SWAY = 0.35;
/**
 * Lifetime of a path verdict (ms). During playback, the same paths come back often and their
 * verdict is reused; when stopped, none is requested any more and the probe stops watching their points.
 */
const VERDICT_MS = 10_000;

/** Take-off point (world coordinates) and amplitude of the motion at that spot (distance). */
export interface NoteOrigin {
  x: number;
  y: number;
  z: number;
  k: number;
}

interface Flying {
  alive: boolean;
  from: number;
  age: number;
  life: number;
  seed: number;
  drift: number;
  /** Drift direction: towards the nearest screen edge (-1 left, 1 right). */
  dir: number;
}

export default function Notes({ origins }: { origins: NoteOrigin[] }) {
  const { theme: t, sim, pace, layout } = useWorld();
  const camera = useThree((s) => s.camera);
  const gl = useThree((s) => s.gl);
  const size = useThree((s) => s.size);

  const res = useOwned(() => {
    const plane = new THREE.PlaneGeometry(1, 1);
    const colors = { x: t.note, k: t.noteEdge };
    const tex0 = patternTexture(GLYPHS[0], colors);
    const tex1 = patternTexture(GLYPHS[1], colors);
    const mat0 = new THREE.MeshBasicMaterial({ map: tex0, alphaTest: 0.5, side: THREE.DoubleSide });
    const mat1 = new THREE.MeshBasicMaterial({ map: tex1, alphaTest: 0.5, side: THREE.DoubleSide });
    const mesh0 = new THREE.InstancedMesh(plane, mat0, POOL);
    const mesh1 = new THREE.InstancedMesh(plane, mat1, POOL);
    const zero = new THREE.Matrix4().makeScale(0, 0, 0);
    for (const m of [mesh0, mesh1]) {
      m.frustumCulled = false;
      for (let i = 0; i < POOL; i++) m.setMatrixAt(i, zero);
    }
    return bundle({ plane, tex0, tex1, mat0, mat1, mesh0, mesh1 });
  }, [t]);

  const pools = useRef<Flying[][]>(
    [0, 1].map(() => Array.from({ length: POOL }, () => ({ alive: false, from: 0, age: 0, life: 1, seed: 0, drift: 0, dir: 1 }))),
  );
  const timer = useRef(0);
  const turn = useRef(0);
  const tmp = useRef({ m: new THREE.Matrix4(), p: new THREE.Vector3(), v: new THREE.Vector3(), f: new THREE.Vector3(), d: new THREE.Vector3() });

  /** Position of note n at fraction a of its flight (world coordinates), with or without the sway. */
  const place = (n: Flying, a: number, out: THREE.Vector3, sway = true) => {
    const o = origins[n.from] ?? origins[0];
    const age = a * n.life;
    return out.set(
      o.x + (a * n.drift * 3 + (sway ? Math.sin(age * 2.2 + n.seed) * SWAY : 0)) * o.k * n.dir,
      o.y + a * 5.4 * o.k,
      o.z + 0.2,
    );
  };

  /**
     * Recent verdicts per take-off point, drift and drawing: valid for VERDICT_MS at most, as long as
     * the probe does not change generation (their answers stay watched until then).
     */
  const verdicts = useRef(new Map<string, { gen: number; until: number; ok: boolean }>());

  /**
     * Does this note's path stay away from the page texts and from the sun or moon? (rectangles of
     * the note at five moments of its flight, widened by the sway, in CSS pixels)
     */
  const pathIsClear = (n: Flying, kind: number): boolean => {
    const now = performance.now();
    const key = `${n.from}:${n.drift}:${n.dir}:${kind}`;
    const known = verdicts.current.get(key);
    if (known && known.gen === memoGeneration() && now < known.until) return known.ok;
    const until = now + VERDICT_MS;
    const ok = checkPath(n, kind, cachedProbe({ watchUntil: until }));
    verdicts.current.set(key, { gen: memoGeneration(), until, ok });
    return ok;
  };

  const checkPath = (n: Flying, kind: number, probe: Probe): boolean => {
    const k = tmp.current;
    const rect = gl.domElement.getBoundingClientRect();
    const W = size.width;
    const H = size.height;
    const g = GLYPHS[kind];
    const ps = 1 / Math.max(0.05, gl.getPixelRatio());
    const hw = (g[0].length * ps) / 2 + 2;
    const hh = (g.length * ps) / 2 + 2;
    const lo = layout.orb;
    let orb: Box | null = null;
    if (lo) {
      const r = (ORB_R * lo.scale * H) / 2 / (D_ORB * TAN) + 6;
      const cx = rect.left + ((lo.x + 1) / 2) * W;
      const cy = rect.top + ((1 - lo.y) / 2) * H;
      orb = { x0: cx - r, y0: cy - r, x1: cx + r, y1: cy + r };
    }
    const o = origins[n.from] ?? origins[0];
    // Sway in pixels at the depth of the take-off point.
    const depth = Math.max(1, k.d.set(o.x, o.y, o.z).sub(camera.position).length());
    const sway = (SWAY * o.k * H) / 2 / (depth * TAN);
    for (let s = 0; s <= 4; s++) {
      place(n, s / 4, k.p, false).project(camera);
      const x = rect.left + ((k.p.x + 1) / 2) * W;
      const y = rect.top + ((1 - k.p.y) / 2) * H;
      const box = { x0: x - hw - sway, y0: y - hh, x1: x + hw + sway, y1: y + hh };
      if (orb && overlaps(orb, box)) return false;
      if (!clearBox(box, false, probe)) return false;
    }
    return true;
  };

  useFrame(() => {
    const full = pace === 'full';

    // New notes only during playback.
    if (sim.playing) {
      timer.current -= sim.dt;
      if (timer.current <= 0) {
        timer.current = full ? 0.55 + Math.random() * 0.35 : 1.6 + Math.random() * 0.6;
        const n = turn.current++;
        const kind = n % 3 === 2 ? 1 : 0;
        const slot = pools.current[kind].find((f) => !f.alive);
        if (slot && origins.length) {
          slot.age = 0;
          slot.life = full ? 3.4 + Math.random() * 0.8 : 3;
          slot.seed = Math.random() * 6.28;
          slot.drift = DRIFTS[Math.floor(Math.random() * DRIFTS.length)];
          // Each take-off point is tried, starting with the one whose turn it is.
          for (let j = 0; j < origins.length && !slot.alive; j++) {
            slot.from = (n + j) % origins.length;
            const o = origins[slot.from];
            slot.dir = tmp.current.d.set(o.x, o.y, o.z).project(camera).x < 0 ? -1 : 1;
            if (pathIsClear(slot, kind)) slot.alive = true;
          }
        }
      }
    } else {
      timer.current = 0;
    }

    const k = tmp.current;
    // Height of the rendered image (in rendered pixels) and viewing direction: each pixel of the
    // drawing covers exactly one rendered pixel, so the note stays crisp at any distance.
    const rh = Math.max(1, size.height * gl.getPixelRatio());
    camera.getWorldDirection(k.f);
    pools.current.forEach((pool, kind) => {
      const mesh = kind === 0 ? res.mesh0 : res.mesh1;
      const g = GLYPHS[kind];
      pool.forEach((n, i) => {
        if (n.alive) {
          n.age += sim.dt;
          if (n.age >= n.life) n.alive = false;
        }
        if (!n.alive || !origins.length) {
          k.m.makeScale(0, 0, 0);
          mesh.setMatrixAt(i, k.m);
          return;
        }
        const a = n.age / n.life;
        // Blinking disappearance (no fading in pixel art).
        if (a > 0.85 && Math.floor(n.age * 10) % 2 === 0) {
          k.m.makeScale(0, 0, 0);
          mesh.setMatrixAt(i, k.m);
          return;
        }
        place(n, a, k.p);
        const depth = Math.max(1, k.d.copy(k.p).sub(camera.position).dot(k.f));
        const texel = (2 * depth * TAN) / rh;
        k.v.set(g[0].length * texel, g.length * texel, 1);
        // Facing the camera.
        k.m.compose(k.p, camera.quaternion, k.v);
        mesh.setMatrixAt(i, k.m);
      });
      mesh.instanceMatrix.needsUpdate = true;
    });
  });

  return (
    <>
      <primitive object={res.mesh0} />
      <primitive object={res.mesh1} />
    </>
  );
}
