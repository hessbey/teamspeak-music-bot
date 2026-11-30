// Windmill on its mound, between the village and the centre. The sails turn slowly, a little faster
// when the music plays.

import { useFrame } from '@react-three/fiber';
import { useRef } from 'react';
import type * as THREE from 'three';

import { Builder, hillGeometry } from '../build';
import { useOwned, useWorld } from '../context';

const HUB: [number, number, number] = [0, 4.35, 1.0];

export default function Windmill() {
  const { theme: t, solid, layout, sim } = useWorld();
  const { x, z, s } = layout.mill;

  const res = useOwned(() => {
    const body = new Builder();
    body.add(hillGeometry(6, 1.9, 4.6, 5, 9), t.hills);
    body.cylinder(0.68, 1.0, 3.2, 8, t.plaster, { y: 1.5 });
    body.box(1.5, 0.16, 1.5, t.timber, { y: 2.9, ry: Math.PI / 8 });
    body.cone(1.05, 1.25, 8, t.roofThatch, { y: 4.7 - 0.06 });
    body.panel(0.5, 0.8, t.door, { y: 1.5, z: 0.97 });
    body.panel(0.32, 0.36, t.window, { y: 3.3, z: 0.74 });
    body.box(0.2, 0.2, 0.5, t.timber, { y: HUB[1] - 0.1, z: 0.8 });

    // Four sails: a spar and a canvas sail.
    const sails = new Builder();
    for (let k = 0; k < 4; k++) {
      const a = (k * Math.PI) / 2;
      const c = Math.cos(a);
      const sn = Math.sin(a);
      // Parts defined along +y, then rotated around the axle.
      sails.box(0.13, 2.5, 0.08, t.timber, { rz: a, x: 0, y: 0 });
      const off = (lx: number, ly: number) => ({ x: lx * c - ly * sn, y: lx * sn + ly * c });
      sails.panel(0.55, 1.75, t.plaster[0], { ...off(0.36, 0.65), rz: a, z: 0.05 });
    }
    return { body: body.build(), sails: sails.build(), dispose() { this.body.dispose(); this.sails.dispose(); } };
  }, [t]);

  const sails = useRef<THREE.Mesh>(null);
  const angle = useRef(0);
  useFrame(() => {
    angle.current -= sim.dt * (sim.playing ? 0.95 : 0.5);
    if (sails.current) sails.current.rotation.z = angle.current;
  });

  return (
    <group position={[x, 0, z]} scale={s}>
      <mesh geometry={res.body} material={solid} />
      <mesh ref={sails} geometry={res.sails} material={solid} position={HUB} />
    </group>
  );
}
