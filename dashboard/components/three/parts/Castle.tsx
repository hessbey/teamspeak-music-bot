// The castle on its hill, clinging to the right edge: crenellated ramparts, towers with pointed
// roofs, keep, banner, arrow slits lit at night, and flags waving in the wind.

import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';

import { Builder, hillGeometry } from '../build';
import { useOwned, useWorld } from '../context';
import { pine, roundTree } from './trees';

/** Base of the walls (top of the terrace standing on the hill). */
const B = 2.3;
/** Towers: two corner towers and the great tower; a flag flies at the top of each roof. */
const TOWERS: { x: number; z: number; r: number; h: number; roof: 'red' | 'slate' }[] = [
  { x: -3.5, z: 1.9, r: 0.95, h: 3.4, roof: 'slate' },
  { x: 3.5, z: 1.9, r: 0.95, h: 3.4, roof: 'slate' },
  { x: -1.4, z: -0.7, r: 0.85, h: 6.4, roof: 'red' },
];
/** Size of the flags. */
const FLAG_W = 1.15;
const FLAG_H = 0.62;
/** Top of the keep, where the castle minstrel sends his notes flying (local coordinates). */
export const KEEP_TOP: [number, number, number] = [1.3, B + 5.3, 0.4];

export default function Castle() {
  const { theme: t, solid, layout, sim } = useWorld();
  const { x, z, s } = layout.castle;

  const res = useOwned(() => {
    const b = new Builder();
    // Hill and terrace.
    b.add(hillGeometry(10.5, 2.7, 7.5, 3, 10), t.hills);
    b.box(8.6, 0.7, 5.2, t.stone, { y: B - 0.6 });
    // Ramparts.
    b.box(7.0, 2.2, 0.8, t.stone, { y: B, z: 1.8 });
    b.box(0.8, 2.2, 3.6, t.stone, { x: -3.3, y: B });
    b.box(0.8, 2.2, 3.6, t.stone, { x: 3.3, y: B });
    b.box(7.0, 2.6, 0.8, t.stone, { y: B, z: -1.8 });
    for (let i = 0; i < 9; i++) b.box(0.42, 0.42, 0.82, t.stone, { x: -3.2 + i * 0.8, y: B + 2.2, z: 1.8 });
    // Arched gate (dark flat colour) and portcullis.
    b.panel(1.2, 1.5, t.timber[2], { y: B, z: 2.21 });
    b.panel(0.8, 0.2, t.timber[2], { y: B + 1.5, z: 2.21 });
    for (let i = 0; i < 3; i++) b.panel(0.1, 1.45, t.timber[0], { x: -0.35 + i * 0.35, y: B, z: 2.22 });
    // Keep and its banner.
    b.box(3.0, 4.8, 2.6, t.stone, { x: 0.7, y: B, z: -0.4 });
    for (let i = 0; i < 4; i++) b.box(0.42, 0.42, 2.62, t.stone, { x: -0.5 + i * 0.8, y: B + 4.8, z: -0.4 });
    b.panel(0.8, 1.5, t.roofRed[1], { x: 0.9, y: B + 2.6, z: 0.92 });
    b.panel(0.8, 0.18, t.roofThatch[0], { x: 0.9, y: B + 3.5, z: 0.93 });
    // Towers and roofs.
    for (const tw of TOWERS) {
      b.cylinder(tw.r, tw.r * 1.05, tw.h, 8, t.stone, { x: tw.x, y: B, z: tw.z });
      b.cone(tw.r * 1.3, 2.0, 8, tw.roof === 'red' ? t.roofRed : t.roofSlate, { x: tw.x, y: B + tw.h, z: tw.z });
      b.box(0.08, 1.1, 0.08, t.timber, { x: tw.x, y: B + tw.h + 1.9, z: tw.z });
    }
    // Arrow slits (lit at night).
    const slits: [number, number, number][] = [
      [0.2, B + 3.4, 0.91], [1.5, B + 3.4, 0.91], [-3.5, B + 2.2, 2.87], [3.5, B + 2.2, 2.87], [-1.4, B + 4.8, 0.17],
    ];
    for (const [sx, sy, sz] of slits) b.panel(0.24, 0.5, t.window, { x: sx, y: sy, z: sz });
    // A few trees at the foot of the castle.
    pine(b, t, -6.2, 2.6, 1.1);
    roundTree(b, t, 6.4, 2.2, 1.0);
    pine(b, t, 7.6, 0.4, 1.2);
    const geo = b.build();

    // Flags: rectangles cut into strips, rippled on every frame.
    const flags = TOWERS.map((_, i) => {
      const g = new THREE.PlaneGeometry(FLAG_W, FLAG_H, 6, 1);
      g.translate(FLAG_W / 2, -FLAG_H / 2, 0);
      const base = Float32Array.from(g.attributes.position.array as Float32Array);
      const mat = new THREE.MeshBasicMaterial({ color: t.flags[i % 2], side: THREE.DoubleSide });
      return { g, base, mat };
    });
    return {
      geo,
      flags,
      dispose() {
        geo.dispose();
        for (const f of flags) {
          f.g.dispose();
          f.mat.dispose();
        }
      },
    };
  }, [t]);

  useFrame(() => {
    res.flags.forEach((f, i) => {
      const pos = f.g.attributes.position as THREE.BufferAttribute;
      for (let v = 0; v < pos.count; v++) {
        const bx = f.base[v * 3];
        const by = f.base[v * 3 + 1];
        // Ripple growing towards the free end (the pole side stays fixed).
        const w = Math.sin(bx * 5 - sim.t * 5.5 + i) * 0.11 * (bx / FLAG_W);
        pos.setXYZ(v, bx, by + w, Math.cos(bx * 4 - sim.t * 4 + i) * 0.08 * (bx / FLAG_W));
      }
      pos.needsUpdate = true;
    });
  });

  return (
    <group position={[x, 0, z]} scale={s}>
      <mesh geometry={res.geo} material={solid} />
      {TOWERS.map((tw, i) => (
        <mesh key={i} geometry={res.flags[i].g} material={res.flags[i].mat} position={[tw.x + 0.04, B + tw.h + 3.0, tw.z]} />
      ))}
    </group>
  );
}
