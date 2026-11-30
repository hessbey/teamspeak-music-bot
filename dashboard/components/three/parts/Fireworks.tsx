// Small pixel fireworks with each new track: a rocket rises, bursts into sparks that fall back and
// blink before going out. The bursts go off in a patch of free sky, chosen at celebration time
// from what is displayed in front of the scene (free.ts): never behind a text, whatever the page;
// smaller, or skipped, if there is no room. The search for room is spread over several frames
// (a limited number of probes per frame): a burst goes off as soon as its patch is found, and its
// launch delays leave plenty of time.
// With reduced animations: a single burst, smaller and slower.

import { useFrame, useThree } from '@react-three/fiber';
import { useRef } from 'react';
import * as THREE from 'three';

import { linear } from '../build';
import { useOwned, useWorld } from '../context';
import { cachedProbe, clearBox, overlaps, type Box } from '../free';
import { FOV, ORB_R, D_ORB } from '../layout';

const BURSTS = 3;
const SPARKS = 26;
/** Points per burst: the rocket, then the sparks. */
const PER = SPARKS + 1;
const ROCKET = 0.7;
const BLAST = 1.7;
const DELAYS = [0, 0.5, 1.05];

/** Distance of the bursts in front of the camera. */
const DIST = 64;
const TAN = Math.tan((FOV / 2) * (Math.PI / 180));
/** Maximum speed of a spark (units per second, before scaling). */
const SPEED_MAX = 2.7;
/** Page probes (elementFromPoint) per frame at most to place the bursts; beyond that, the search
 *  stops, even in the middle of an attempt, and resumes on the next frame. */
const PROBES_PER_FRAME = 48;

/**
 * Possible burst locations (screen coordinates -1…1), from most to least desirable: top of the
 * sky, preferably on the sides (page margins, on either side of the sign).
 */
const SPOTS: { x: number; y: number }[] = (() => {
  const out: { x: number; y: number }[] = [];
  for (let y = 0.72; y >= 0.1; y -= 0.1) for (let x = -0.92; x <= 0.921; x += 0.115) out.push({ x, y });
  return out.sort((a, b) => Math.abs(b.x) + b.y * 0.6 - (Math.abs(a.x) + a.y * 0.6));
})();

interface Burst {
  center: THREE.Vector3;
  start: number;
  active: boolean;
  count: number;
  angles: number[];
  speeds: number[];
}

/** Ongoing search for room: burst to place, size and location to try next. */
interface Search {
  burst: number;
  scale: number;
  spot: number;
  /** Bursts to place and sizes to try, from largest to smallest. */
  bursts: number;
  scales: number[];
  /** Rectangles already taken (sun or moon, placed bursts). */
  taken: Box[];
  /** Scene time at the start of the celebration. */
  t0: number;
  full: boolean;
  k: number;
  /** Canvas on screen (CSS px) and CSS pixels per unit, at the distance of the bursts. */
  left: number;
  top: number;
  W: number;
  H: number;
  ppu: number;
}

export default function Fireworks() {
  const { theme: t, sim, pace, layout } = useWorld();
  const gl = useThree((s) => s.gl);
  const camera = useThree((s) => s.camera);
  const size = useThree((s) => s.size);

  const res = useOwned(() => {
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(BURSTS * PER * 3), 3));
    const colors = new Float32Array(BURSTS * PER * 3);
    for (let b = 0; b < BURSTS; b++) {
      for (let i = 0; i < PER; i++) {
        // One main colour per burst, one spark in four in the next colour.
        const hex = i === 0 ? t.sparks[3] : t.sparks[(b + (i % 4 === 0 ? 1 : 0)) % t.sparks.length];
        const c = linear(hex);
        colors.set([c.r, c.g, c.b], (b * PER + i) * 3);
      }
    }
    geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    const mat = new THREE.PointsMaterial({ size: 1, sizeAttenuation: false, vertexColors: true });
    const points = new THREE.Points(geo, mat);
    points.frustumCulled = false;
    return { geo, mat, points, dispose: () => (geo.dispose(), mat.dispose()) };
  }, [t]);

  const bursts = useRef<Burst[]>(
    Array.from({ length: BURSTS }, () => ({ center: new THREE.Vector3(), start: 0, active: false, count: SPARKS, angles: [], speeds: [] })),
  );
  const seen = useRef(sim.partyId);
  const search = useRef<Search | null>(null);

  /** New track: search for a patch of free sky for each burst (nothing in front of the sun or moon either). */
  const startSearch = (full: boolean, k: number): Search => {
    const rect = gl.domElement.getBoundingClientRect();
    const W = size.width;
    const H = size.height;
    const s: Search = {
      burst: 0,
      scale: 0,
      spot: 0,
      bursts: full ? BURSTS : 1,
      scales: full ? [1, 0.7, 0.5] : [0.7, 0.5],
      taken: [],
      t0: sim.t,
      full,
      k,
      left: rect.left,
      top: rect.top,
      W,
      H,
      ppu: H / 2 / (DIST * TAN),
    };
    if (layout.orb) {
      const cx = s.left + ((layout.orb.x + 1) / 2) * W;
      const cy = s.top + ((1 - layout.orb.y) / 2) * H;
      const r = (ORB_R * layout.orb.scale * H) / 2 / (D_ORB * TAN) + 8;
      s.taken.push({ x0: cx - r, y0: cy - r, x1: cx + r, y1: cy + r });
    }
    return s;
  };

  /** Burst i launched from screen point p, at scale sc. */
  const launch = (s: Search, i: number, p: { x: number; y: number }, sc: number) => {
    const b = bursts.current[i];
    b.active = true;
    b.start = Math.max(sim.t, s.t0 + DELAYS[i]);
    b.count = s.full ? SPARKS : 14;
    b.angles = Array.from({ length: SPARKS }, (_, j) => (j / b.count) * Math.PI * 2 + Math.random() * 0.2);
    b.speeds = Array.from({ length: SPARKS }, () => (1.6 + Math.random() * 1.1) * s.k * sc);
    // Centre of the burst: a screen point, projected at a fixed distance in front of the camera.
    b.center.set(p.x, p.y, 0.5).unproject(camera).sub(camera.position).normalize();
    b.center.multiplyScalar(DIST).add(camera.position);
  };

  /** Continues the search within the frame's probe budget. True when all bursts have been handled. */
  const stepSearch = (s: Search): boolean => {
    const probe = cachedProbe({ limit: PROBES_PER_FRAME });
    while (s.burst < s.bursts) {
      const sc = s.scales[s.scale];
      const p = SPOTS[s.spot];
      const r = SPEED_MAX * s.k * sc * s.ppu + 4;
      const fall = 0.5 * s.k * BLAST * BLAST * s.ppu;
      const cx = s.left + ((p.x + 1) / 2) * s.W;
      const cy = s.top + ((1 - p.y) / 2) * s.H;
      // Burst and fall of the sparks; the rocket rises from below (5 units).
      const box = { x0: cx - r, y0: cy - r, x1: cx + r, y1: cy + Math.max(r, fall) };
      const rocket = { x0: cx - 4, y0: cy, x1: cx + 4, y1: cy + 5 * s.ppu };
      if (!s.taken.some((t) => overlaps(t, box))) {
        const sky = clearBox(box, true, probe);
        const free = sky && clearBox(rocket, false, probe);
        // Frame budget used up during an attempt: the same attempt resumes on the next frame, starting
        // from the answers already in memory.
        if (sky === null || free === null) return false;
        if (free) {
          s.taken.push(box);
          launch(s, s.burst, p, sc);
          s.burst++;
          s.scale = 0;
          s.spot = 0;
          continue;
        }
      }
      // Next location; all tried: smaller size; none left: this burst does not happen.
      if (++s.spot < SPOTS.length) continue;
      s.spot = 0;
      if (++s.scale < s.scales.length) continue;
      s.scale = 0;
      s.burst++;
    }
    return s.burst >= s.bursts;
  };

  useFrame(() => {
    res.mat.size = 1 / Math.max(0.05, gl.getPixelRatio());
    // Smaller bursts and a shorter fall on a narrow screen (less free sky).
    const k = Math.min(1, Math.max(0.55, layout.aspect));

    // New track: the previous celebration's bursts stop, the search for room begins.
    if (sim.partyId !== seen.current) {
      seen.current = sim.partyId;
      bursts.current.forEach((b) => (b.active = false));
      search.current = startSearch(pace === 'full', k);
    }
    if (search.current && stepSearch(search.current)) search.current = null;

    const pos = res.geo.attributes.position as THREE.BufferAttribute;
    bursts.current.forEach((b, bi) => {
      const c = b.center;
      const tau = sim.t - b.start;
      const live = b.active && tau >= 0 && tau < ROCKET + BLAST;
      if (!live && b.active && tau >= ROCKET + BLAST) b.active = false;
      for (let i = 0; i < PER; i++) {
        const o = bi * PER + i;
        let shown = false;
        if (live && i === 0 && tau < ROCKET) {
          // The rocket rises (small one-pixel zigzag).
          const u = tau / ROCKET;
          pos.setXYZ(o, c.x + (Math.floor(u * 8) % 2) * 0.12, c.y - 5 + 5 * u, c.z);
          shown = true;
        } else if (live && i > 0 && i <= b.count && tau >= ROCKET) {
          const u = tau - ROCKET;
          // The sparks blink, then go out one by one at the end.
          const late = u > BLAST * 0.6;
          const blink = !late || Math.floor(u * 12 + i) % 2 === 0;
          const out = u > BLAST * (0.8 + (i % 5) * 0.04);
          if (blink && !out) {
            const r = b.speeds[i - 1] * (1 - Math.exp(-3 * u));
            const a = b.angles[i - 1];
            pos.setXYZ(o, c.x + Math.cos(a) * r, c.y + Math.sin(a) * r - 0.5 * k * u * u, c.z);
            shown = true;
          }
        }
        if (!shown) pos.setXYZ(o, 0, -1000, 0);
      }
    });
    pos.needsUpdate = true;
  });

  return <primitive object={res.points} />;
}
