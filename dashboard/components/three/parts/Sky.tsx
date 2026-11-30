// Sky: sun (day) or moon (night), plain discs with no halo, twinkling stars, blocky clouds
// drifting slowly, and from time to time a flock of birds (by day, Birds.tsx). Everything follows
// the camera (objects "at infinity", no parallax). The sky background stays the page's (CSS bands).

import { useFrame, useThree } from '@react-three/fiber';
import { useEffect, useRef } from 'react';
import * as THREE from 'three';

import { Builder, linear, rng } from '../build';
import { useOwned, useWorld } from '../context';
import { cachedProbe, memoGeneration } from '../free';
import { D_ORB, FOV } from '../layout';
import Birds from './Birds';

const TAN = Math.tan((FOV / 2) * (Math.PI / 180));
/** Distances (in front of the camera) of the different sky layers. */
const D_STARS = 130;
const D_CLOUDS = 100;
/**
 * The sky is drawn first, without depth testing or depth writing: the landscape always passes in
 * front, even a hill further away than the distance chosen for a cloud.
 */
const BEHIND = { depthTest: false, depthWrite: false } as const;

/** Clouds: shape (0 to 2), height on screen (-1…1), speed, starting offset, scale. */
const CLOUDS = [
  { shape: 0, y: 0.56, v: 0.55, x0: 0.1, s: 1.0 },
  { shape: 1, y: 0.3, v: 0.4, x0: 0.62, s: 0.85 },
  { shape: 2, y: 0.74, v: 0.7, x0: 0.38, s: 0.75 },
  { shape: 1, y: 0.12, v: 0.32, x0: 0.86, s: 0.7 },
  { shape: 0, y: 0.42, v: 0.5, x0: 0.33, s: 0.6 },
];

function cloudShape(b: Builder, shape: number, ramp: readonly [string, string, string]): void {
  // Tiered cloud: a wide base, two or three bumps, and a band of shadow underneath.
  const parts: [number, number, number, number][] =
    shape === 0
      ? [[-7, 0, 14, 1.6], [-4.5, 1.6, 6, 1.4], [0.5, 1.6, 4.5, 2.2], [-3, 3.0, 3, 1]]
      : shape === 1
        ? [[-6, 0, 12, 1.4], [-3, 1.4, 5, 1.6], [2, 1.4, 2.5, 0.9]]
        : [[-4.5, 0, 9, 1.4], [-2, 1.4, 4.5, 1.4]];
  for (const [x, y, w, h] of parts) b.panel(w, h, ramp[0], { x: x + w / 2, y });
  const [bx, , bw] = parts[0];
  b.panel(bw - 2, 0.7, ramp[2], { x: bx + bw / 2, y: -0.7 });
}

export default function Sky() {
  const { theme: t, sim, pace, layout } = useWorld();
  const camera = useThree((s) => s.camera);
  const gl = useThree((s) => s.gl);
  const size = useThree((s) => s.size);
  const group = useRef<THREE.Group>(null);
  const twinkle = useRef<(THREE.Object3D | null)[]>([]);
  const clouds = useRef<(THREE.Mesh | null)[]>([]);

  const res = useOwned(() => {
    // Sun or moon: 20-sided disc (stepped circle once pixelated).
    const orb = new Builder();
    if (t.night) {
      orb.add(new THREE.CircleGeometry(2.6, 20), t.orb);
      orb.add(new THREE.CircleGeometry(0.55, 10), t.orbSpot, { x: -0.8, y: 0.6, z: 0.01 });
      orb.add(new THREE.CircleGeometry(0.4, 8), t.orbSpot, { x: 0.9, y: -0.5, z: 0.01 });
      orb.add(new THREE.CircleGeometry(0.32, 8), t.orbSpot, { x: -0.2, y: -1.2, z: 0.01 });
    } else {
      orb.add(new THREE.CircleGeometry(2.6, 20), t.orb);
      orb.add(new THREE.CircleGeometry(1.9, 16), t.orb, { z: 0.01 });
      // Short rays, in blocks.
      for (let k = 0; k < 8; k++) {
        const a = (k * Math.PI) / 4;
        orb.panel(0.5, 1.0, t.orbSpot, { x: -Math.sin(a) * 2.9, y: Math.cos(a) * 2.9, rz: a, z: -0.01 });
      }
    }
    const orbGeo = orb.build();

    // Stars: four groups (one fixed, three twinkling in turn), normalised coordinates.
    const r = rng(11);
    const starSets: THREE.BufferGeometry[] = [];
    const starMats: THREE.PointsMaterial[] = [];
    if (t.night) {
      for (let set = 0; set < 4; set++) {
        const pts: number[] = [];
        const tones: number[] = [];
        const n = set === 0 ? 70 : 14;
        for (let i = 0; i < n; i++) {
          const x = r() * 2 - 1;
          const y = r() * 1.15 - 0.15;
          pts.push(x, y, 0);
          tones.push(Math.floor(r() * t.stars.length));
        }
        const g = new THREE.BufferGeometry();
        g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
        // Colours set according to the page column (see below); the chosen tone is kept separately.
        g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(n * 3), 3));
        g.userData.tones = tones;
        // Original positions: a star too close to a page text is moved away (see below).
        g.userData.base = Float32Array.from(pts);
        starSets.push(g);
        starMats.push(new THREE.PointsMaterial({ size: 1, sizeAttenuation: false, vertexColors: true, ...BEHIND }));
      }
    }

    // Clouds.
    const cloudGeos = [0, 1, 2].map((k) => {
      const b = new Builder();
      cloudShape(b, k, t.cloud);
      return b.build();
    });

    const solidSky = new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide, ...BEHIND });
    return {
      orbGeo,
      starSets,
      starMats,
      cloudGeos,
      solidSky,
      dispose() {
        orbGeo.dispose();
        starSets.forEach((g) => g.dispose());
        starMats.forEach((m) => m.dispose());
        cloudGeos.forEach((g) => g.dispose());
        solidSky.dispose();
      },
    };
  }, [t]);

  // Stars: bright in the margins and on the sign-in screen, discreet behind the page column.
  useEffect(() => {
    for (const g of res.starSets) {
      const pos = g.attributes.position as THREE.BufferAttribute;
      const col = g.attributes.color as THREE.BufferAttribute;
      const tones = g.userData.tones as number[];
      for (let i = 0; i < pos.count; i++) {
        const dim = Math.abs(pos.getX(i)) < layout.dimEdge;
        const list = dim ? t.starsDim : t.stars;
        const c = linear(list[tones[i] % list.length]);
        col.setXYZ(i, c.r, c.g, c.b);
      }
      col.needsUpdate = true;
    }
  }, [res, layout.dimEdge, t]);

  /**
     * A star stuck to a line of page text (title, subtitle) would look like a punctuation mark: it
     * is removed from the sky as long as that text is there. Checked whenever the probe changes
     * generation (an answer changed, the page scrolled or was resized).
     */
  const starMask = useRef({ gen: -1, at: -Infinity });
  useEffect(() => {
    starMask.current.gen = -1;
  }, [res, layout]);
  const hideStarsNearText = () => {
    // Mask kept as long as the probe does not change generation: its answers stay watched.
    const probe = cachedProbe({ watchUntil: Infinity });
    const rect = gl.domElement.getBoundingClientRect();
    for (const g of res.starSets) {
      const pos = g.attributes.position as THREE.BufferAttribute;
      const base = g.userData.base as Float32Array;
      for (let i = 0; i < pos.count; i++) {
        const x = base[i * 3];
        const y = base[i * 3 + 1];
        const near = probe(rect.left + ((x + 1) / 2) * size.width, rect.top + ((1 - y) / 2) * size.height) === 'texte';
        // Moved away: sent above the top of the screen.
        pos.setXY(i, x, near ? 4 : y);
      }
      pos.needsUpdate = true;
    }
  };

  useFrame(() => {
    const g = group.current;
    if (!g) return;
    // The sky follows the camera: sun, moon and clouds stay "at infinity".
    g.position.copy(camera.position);
    g.quaternion.copy(camera.quaternion);
    const a = layout.aspect;
    const s = layout.village.s;

    // Size of a point: one rendered pixel, whatever the canvas pixel density.
    const ps = 1 / Math.max(0.05, gl.getPixelRatio());
    res.starMats.forEach((m) => (m.size = ps));

    // Stars near texts: at most one check per second, if the probe's answers have changed.
    const now = performance.now();
    if (res.starSets.length && now - starMask.current.at > 1000) {
      starMask.current.at = now;
      if (memoGeneration() !== starMask.current.gen) {
        starMask.current.gen = memoGeneration();
        hideStarsNearText();
      }
    }

    // Twinkling stars: each group goes out for a while, in turn (with full animations).
    twinkle.current.forEach((p, i) => {
      if (!p) return;
      p.visible = pace !== 'full' || Math.floor(sim.t * 0.9 + i * 1.37) % 3 !== 0;
    });

    // Clouds drifting from left to right and coming back from the left.
    const hw = D_CLOUDS * TAN * a;
    const span = 2 * hw + 36;
    clouds.current.forEach((m, i) => {
      if (!m) return;
      const c = CLOUDS[i];
      const x = (((c.x0 * span + sim.t * c.v) % span) + span) % span;
      m.position.set(x - span / 2, c.y * D_CLOUDS * TAN, -D_CLOUDS);
      m.scale.setScalar(c.s * Math.max(0.6, s));
    });
  });

  const hh = (d: number) => d * TAN;
  const aspect = layout.aspect;

  return (
    <group ref={group}>
      {layout.orb && (
        <mesh
          geometry={res.orbGeo}
          material={res.solidSky}
          position={[layout.orb.x * hh(D_ORB) * aspect, layout.orb.y * hh(D_ORB), -D_ORB]}
          renderOrder={-2}
          scale={layout.orb.scale}
        />
      )}
      {res.starSets.map((g, i) => (
        <points
          key={i}
          ref={(p) => {
            if (i > 0) twinkle.current[i - 1] = p;
          }}
          geometry={g}
          material={res.starMats[i]}
          position={[0, 0, -D_STARS]}
          renderOrder={-3}
          scale={[hh(D_STARS) * aspect, hh(D_STARS), 1]}
        />
      ))}
      {CLOUDS.map((c, i) => (
        <mesh
          key={i}
          ref={(m) => {
            clouds.current[i] = m;
          }}
          geometry={res.cloudGeos[c.shape]}
          material={res.solidSky}
          renderOrder={-1}
        />
      ))}
      <Birds />
    </group>
  );
}
