// Foreground: a pen of grazing sheep, wild flowers and a few pebbles.
// The sheep lower and raise their heads from time to time (full animations), and hop during the
// celebration that follows a new track.

import { useFrame } from '@react-three/fiber';
import { useRef } from 'react';
import type * as THREE from 'three';

import { Builder, rng } from '../build';
import { useOwned, useWorld } from '../context';

/** Sheep: position in the pen (local units), orientation, rhythm offset. */
const SHEEP: [number, number, number, number][] = [
  [-1.6, 0.4, 0.3, 0],
  [0.9, -0.6, -0.4, 1.7],
  [2.4, 1.1, 0.2, 3.1],
  [-0.2, 1.9, -0.2, 4.6],
];

export default function Meadow() {
  const { theme: t, solid, layout, sim, pace } = useWorld();
  const { x, z, s } = layout.meadow;

  const res = useOwned(() => {
    const ground = new Builder();
    const r = rng(19);
    // Wooden fence around the pen (in front and on the open sides).
    for (let i = 0; i < 8; i++) {
      ground.box(0.16, 0.9, 0.16, t.timber, { x: -3.6 + i, z: -1.6 });
    }
    ground.box(7.2, 0.12, 0.08, t.timber, { x: -0.1, y: 0.62, z: -1.6 });
    ground.box(7.2, 0.12, 0.08, t.timber, { x: -0.1, y: 0.3, z: -1.6 });
    for (let i = 0; i < 4; i++) ground.box(0.16, 0.9, 0.16, t.timber, { x: 3.4, z: -1.2 + i * 1.1 });
    ground.box(0.08, 0.12, 3.4, t.timber, { x: 3.4, y: 0.62, z: 0.4 });
    // Flowers (dots of colour) and pebbles, in clumps.
    const flowers = t.flowers;
    for (let k = 0; k < 70; k++) {
      const fx = (r() - 0.5) * 40;
      const fz = -3 + r() * 9;
      if (Math.abs(fx) < 4 && fz > -2 && fz < 3) continue;
      ground.box(0.16, 0.16, 0.16, flowers[k % flowers.length], { x: fx, z: fz });
      ground.box(0.08, 0.14, 0.08, t.leaves[0], { x: fx + 0.15, z: fz + 0.05 });
    }
    for (let k = 0; k < 8; k++) ground.box(0.4, 0.2, 0.3, t.stone, { x: (r() - 0.5) * 30, z: r() * 6, ry: r() * 3 });

    // A sheep: woolly body, dark head and legs. The head is separate (it grazes).
    const body = new Builder();
    body.box(1.1, 0.62, 0.72, t.wool, { y: 0.32 });
    body.box(0.7, 0.18, 0.5, t.wool, { y: 0.92 });
    for (const [lx, lz] of [[-0.36, -0.22], [0.36, -0.22], [-0.36, 0.22], [0.36, 0.22]]) {
      body.box(0.14, 0.34, 0.14, t.woolDark, { x: lx, z: lz });
    }
    const head = new Builder();
    head.box(0.36, 0.38, 0.36, t.woolDark, { x: 0.16, y: -0.2 });
    head.box(0.14, 0.08, 0.1, t.woolDark, { x: 0.02, y: 0.12, z: 0.2 });
    head.box(0.14, 0.08, 0.1, t.woolDark, { x: 0.02, y: 0.12, z: -0.2 });
    return {
      ground: ground.build(),
      body: body.build(),
      head: head.build(),
      dispose() {
        this.ground.dispose();
        this.body.dispose();
        this.head.dispose();
      },
    };
  }, [t]);

  const heads = useRef<(THREE.Object3D | null)[]>([]);
  const bodies = useRef<(THREE.Object3D | null)[]>([]);

  useFrame(() => {
    const party = sim.party < 3 ? 1 : 0;
    SHEEP.forEach(([, , , phase], i) => {
      const h = heads.current[i];
      const b = bodies.current[i];
      // Grazes (head down) three quarters of the time, in hard steps.
      const grazing = pace === 'full' ? Math.floor(sim.t * 0.25 + phase) % 4 !== 0 : true;
      if (h) h.rotation.z = grazing ? -0.7 : 0;
      // Small hop during the celebration.
      if (b) b.position.y = party && pace === 'full' ? Math.max(0, Math.sin(sim.t * 9 + phase)) * 0.3 : 0;
    });
  });

  return (
    <group position={[x, 0, z]} scale={s}>
      <mesh geometry={res.ground} material={solid} />
      {SHEEP.map(([sx, sz, ry], i) => (
        <group key={i} position={[sx, 0, sz]} rotation={[0, ry, 0]}>
          <group
            ref={(g) => {
              bodies.current[i] = g;
            }}
          >
            <mesh geometry={res.body} material={solid} />
            <group
              position={[0.55, 0.75, 0]}
              ref={(g) => {
                heads.current[i] = g;
              }}
            >
              <mesh geometry={res.head} material={solid} />
            </group>
          </group>
        </group>
      ))}
    </group>
  );
}
