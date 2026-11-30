// Background of the landscape, motionless: meadow, fields and hedges, mountains, hills, groves. A
// single merged geometry, wide enough for the most panoramic screen. The central hills stay low.

import { useMemo } from 'react';
import * as THREE from 'three';

import { Builder, hillGeometry, rng } from '../build';
import { useOwned, useWorld } from '../context';
import { pine, roundTree } from './trees';

export default function Landscape() {
  const { theme: t, solid, layout } = useWorld();

  const geo = useOwned(() => {
    const b = new Builder();
    const r = rng(7);

    // Meadow: a large flat patch of grass.
    b.add(new THREE.PlaneGeometry(420, 140), t.grass[1], { rx: -Math.PI / 2, z: -40 });

    // Distant mountains: faceted peaks, a few with snowy tops.
    for (let x = -230; x <= 230; x += 20 + r() * 14) {
      const h = 11 + r() * 8 - (Math.abs(x) < 40 ? 4 : 0);
      const rad = 13 + r() * 6;
      const z = -125 - r() * 15;
      const seg = 5 + Math.floor(r() * 2);
      const ry = r();
      b.cone(rad, h, seg, t.ridge, { x, z, ry });
      if (h > 15.5) b.cone(rad * 0.32, h * 0.32, seg, t.snow, { x, y: h * 0.68 + 0.05, z, ry });
    }
    // Distant hills, round.
    for (let x = -210; x <= 210; x += 12 + r() * 8) {
      const h = 5 + r() * 4.5 - (Math.abs(x) < 24 ? 2.5 : 0);
      b.add(hillGeometry(9 + r() * 5, h, 7, x + 3, 8), t.hillsFar, { x, z: -66 - r() * 8, ry: r() });
    }
    // Middle hills, greener, low in the centre.
    for (let x = -170; x <= 170; x += 8 + r() * 6) {
      const center = Math.abs(x) < 16;
      const h = center ? 1.4 + r() * 0.8 : 2.4 + r() * 2.6;
      b.add(hillGeometry(6.5 + r() * 4, h, 5, x + 11, 9), t.hills, { x, z: -38 - r() * 6, ry: r() * 2 });
    }
    // Fir trees on the middle hills (not in the centre).
    for (let x = -160; x <= 160; x += 2.5 + r() * 5) {
      if (Math.abs(x) < 12) continue;
      pine(b, t, x, -33 - r() * 3, 0.9 + r() * 0.6);
    }

    // Checkerboard fields (wheat, mown meadows) bordered by hedges, on the sides, in front of the hills.
    for (const side of [-1, 1]) {
      for (let i = 0; i < 9; i++) {
        const w = 6 + r() * 4;
        const d = 3 + r() * 2;
        const x = side * (9 + (i % 3) * 8.5 + r() * 2);
        const z = -4 - Math.floor(i / 3) * 6.5 - r();
        const wheat = (i + (side > 0 ? 1 : 0)) % 2 === 0;
        b.add(new THREE.PlaneGeometry(w, d), wheat ? t.field[1] : t.grass[0], { x, y: 0.03, z, rx: -Math.PI / 2 });
        b.box(w + 0.4, 0.4, 0.35, t.leaves, { x, z: z - d / 2 - 0.2 });
      }
    }
    // Scattered trees in the meadow (not in the centre).
    for (let x = -130; x <= 130; x += 5 + r() * 9) {
      if (Math.abs(x) < 18) continue;
      const z = -6 - r() * 22;
      if (r() < 0.55) roundTree(b, t, x, z, 0.8 + r() * 0.4);
      else pine(b, t, x, z, 0.8 + r() * 0.4);
    }
    return b.build();
  }, [t]);

  // Foreground grove, clinging to the right edge.
  const grove = useOwned(() => {
    const b = new Builder();
    pine(b, t, 0, 0, 1.35);
    roundTree(b, t, 1.8, -1.4, 1.1);
    pine(b, t, -1.4, -2.4, 1);
    return b.build();
  }, [t]);

  const gr = layout.grove;
  const flat = useMemo(() => ({ frustumCulled: false }), []);

  return (
    <group>
      <mesh geometry={geo} material={solid} {...flat} />
      <mesh geometry={grove} material={solid} position={[gr.x, 0, gr.z]} scale={gr.s} />
    </group>
  );
}
