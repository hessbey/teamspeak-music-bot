// The village, clinging to the left edge: the tavern and its sign, half-timbered houses, a well,
// the path leading towards the viewer. Chimney smoke, windows lit at night, a flickering lantern,
// and, when a track is playing, notes flying out of the tavern.

import { useFrame } from '@react-three/fiber';
import { useRef } from 'react';
import * as THREE from 'three';

import { Builder, linear, rng } from '../build';
import { bundle, useOwned, useWorld } from '../context';
import Bunting from './Bunting';
import { house, type HouseSpec } from './houses';
import { pine, roundTree } from './trees';

const TAVERN: HouseSpec = { x: 1.4, z: 1.6, w: 3.6, d: 2.4, h1: 1.5, h2: 1.35, roof: 'red', chimney: -0.3 };
const HOUSES: (HouseSpec & { late?: number })[] = [
  { x: -2.5, z: -0.5, w: 2.4, d: 2.0, h1: 1.3, h2: 1.1, roof: 'thatch', chimney: 0.3, ry: 0.12, late: 0 },
  { x: -5.1, z: 1.9, w: 2.0, d: 1.8, h1: 1.5, h2: 0, roof: 'red', chimney: -0.3, ry: -0.1 },
  { x: -0.5, z: -3.5, w: 2.2, d: 2.0, h1: 1.3, h2: 1.2, roof: 'slate', chimney: 0.25, late: 1 },
  { x: 4.3, z: -2.3, w: 1.9, d: 1.8, h1: 1.4, h2: 0, roof: 'thatch', chimney: null, ry: 0.2 },
  { x: -5.8, z: -2.9, w: 2.0, d: 1.8, h1: 1.2, h2: 1.0, roof: 'red', chimney: 0.2, ry: -0.15, late: 1 },
];

/** Puffs of smoke per chimney. */
const PUFFS = 4;
/** Lifetime of a puff (scene seconds). */
const PUFF_LIFE = 4.2;

/** Attachment point of the sign (front right corner of the tavern, under the upper floor). */
const SIGN_AT: [number, number, number] = [TAVERN.x + TAVERN.w / 2 + 0.55, 2.35, TAVERN.z + TAVERN.d / 2 + 0.35];
/** Lantern near the door. */
const LANTERN_AT: [number, number, number] = [TAVERN.x - TAVERN.w * 0.22 - 0.55, 1.05, TAVERN.z + TAVERN.d / 2 + 0.12];
/** Notes come out of the upper-floor window (local village coordinates). */
export const NOTES_AT: [number, number, number] = [TAVERN.x + 0.6, TAVERN.h1 + 0.9, TAVERN.z + TAVERN.d / 2 + 0.4];
/** String of pennants: from the edge of the tavern roof to a pole set near the well. */
const POLE_AT: [number, number, number] = [6.8, 0, 3.9];
const BUNTING_FROM: [number, number, number] = [TAVERN.x + TAVERN.w / 2 + 0.4, TAVERN.h1 + TAVERN.h2 - 0.05, TAVERN.z + TAVERN.d / 2 + 0.45];
const BUNTING_TO: [number, number, number] = [POLE_AT[0], 3.05, POLE_AT[2]];

export default function Village() {
  const { theme: t, solid, layout, sim, pace } = useWorld();
  const { x, z, s } = layout.village;

  const built = useOwned(() => {
    const walls = new Builder();
    const late = new Builder();
    const chimneys: [number, number, number][] = [];

    const tav = house(walls, walls, late, t, TAVERN);
    if (tav.smoke) chimneys.push(tav.smoke);
    HOUSES.forEach((h) => {
      const out = house(walls, walls, late, t, h, h.late ?? -1);
      if (out.smoke) chimneys.push(out.smoke);
    });

    // Well.
    walls.cylinder(0.55, 0.55, 0.6, 8, t.stone, { x: 4.7, z: 3.3 });
    walls.box(0.12, 1.3, 0.12, t.timber, { x: 4.25, z: 3.3 });
    walls.box(0.12, 1.3, 0.12, t.timber, { x: 5.15, z: 3.3 });
    walls.roof(1.4, 0.45, 1.0, t.roofThatch, { x: 4.7, y: 1.3, z: 3.3 });
    // Pole for the pennants.
    walls.box(0.14, 3.15, 0.14, t.timber, { x: POLE_AT[0], z: POLE_AT[2] });
    // Bracket of the sign.
    walls.box(0.7, 0.1, 0.1, t.timber, { x: SIGN_AT[0] - 0.3, y: SIGN_AT[1], z: SIGN_AT[2] });
    walls.box(0.1, 0.7, 0.1, t.timber, { x: SIGN_AT[0] - 0.6, y: SIGN_AT[1] - 0.6, z: SIGN_AT[2] });

    // Trees behind the houses.
    roundTree(walls, t, -7.8, -0.8, 1.15);
    pine(walls, t, 2.4, -5.6, 1.2);
    roundTree(walls, t, 6.6, -4.6, 1.05);
    pine(walls, t, -3.2, -6.4, 1.1);

    // Dirt path: from the tavern door towards the viewer, wider and wider.
    const pts = [
      [0.6, 2.9, 1.0],
      [1.2, 4.6, 1.3],
      [3.0, 7.2, 1.7],
      [6.4, 10.5, 2.2],
      [11.5, 14.5, 2.8],
      [18, 19, 3.4],
    ];
    const r = rng(3);
    for (let i = 0; i < pts.length - 1; i++) {
      const [ax, az, aw] = pts[i];
      const [bx, bz, bw] = pts[i + 1];
      const len = Math.hypot(bx - ax, bz - az);
      const ang = Math.atan2(bx - ax, bz - az);
      const g = new THREE.PlaneGeometry((aw + bw) / 2, len + 0.6);
      walls.add(g, t.path[1], { x: (ax + bx) / 2, y: 0.02, z: (az + bz) / 2, rx: -Math.PI / 2, rz: ang });
      // Pebbles along the edge.
      if (r() < 0.8) walls.box(0.3, 0.12, 0.3, t.stone, { x: ax + aw * 0.6, z: az + 0.4, ry: r() });
    }

    // Sign: a plank with a beer tankard painted on it.
    const sign = new Builder();
    sign.box(0.05, 0.3, 0.05, t.timber, { y: -0.3 });
    sign.box(0.95, 0.68, 0.1, t.timber, { y: -0.95 });
    sign.panel(0.34, 0.38, t.roofThatch[0], { x: -0.06, y: -0.85, z: 0.06 });
    sign.panel(0.12, 0.22, t.roofThatch[0], { x: 0.19, y: -0.78, z: 0.06 });
    sign.panel(0.34, 0.1, t.plaster[0], { x: -0.06, y: -0.57, z: 0.065 });

    const lantern = new Builder();
    lantern.box(0.24, 0.3, 0.24, '#ffffff');

    const lateMat = new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide, color: t.window });
    const lanternMat = new THREE.MeshBasicMaterial({ vertexColors: true, color: t.lantern });

    // Smoke: a small painted cube, instanced (a single draw pass for all puffs).
    const puff = new Builder().box(1, 1, 1, t.smoke, { y: -0.5 }).build();
    const smoke = new THREE.InstancedMesh(puff, solid, chimneys.length * PUFFS);
    smoke.frustumCulled = false;

    const res = bundle({
      walls: walls.build(),
      late: late.build(),
      sign: sign.build(),
      lantern: lantern.build(),
      lateMat,
      lanternMat,
      puff,
      smoke,
    });
    return { chimneys, res, dispose: () => res.dispose() };
  }, [t, solid]);
  const { res, chimneys } = built;

  const signRef = useRef<THREE.Group>(null);
  const lateState = useRef({ next: 0, on: true });
  const flicker = useRef(0);

  const tmp = useRef({ m: new THREE.Matrix4(), q: new THREE.Quaternion(), p: new THREE.Vector3(), v: new THREE.Vector3() });

  useFrame(() => {
    const k = tmp.current;
    // Smoke that rises, widens then dissolves (by shrinking: no transparency in pixel art).
    const shown = pace === 'full' ? PUFFS : 2;
    chimneys.forEach((c, ci) => {
      for (let i = 0; i < PUFFS; i++) {
        const idx = ci * PUFFS + i;
        if (i >= shown) {
          k.m.makeScale(0, 0, 0);
          res.smoke.setMatrixAt(idx, k.m);
          continue;
        }
        const age = (sim.t / PUFF_LIFE + i / shown + ci * 0.37) % 1;
        const grow = 0.3 + age * 0.3;
        const fade = age > 0.72 ? (1 - age) / 0.28 : age < 0.06 ? age / 0.06 : 1;
        const size = grow * fade;
        // Short, tight column of smoke: puffs drifting too far away would look like snowflakes.
        k.p.set(c[0] + age * age * 0.7 + Math.sin(age * 9 + ci) * 0.08, c[1] + age * 2.1, c[2]);
        k.v.setScalar(Math.max(size, 0.0001));
        k.m.compose(k.p, k.q, k.v);
        res.smoke.setMatrixAt(idx, k.m);
      }
    });
    res.smoke.instanceMatrix.needsUpdate = true;

    // Sign swinging when the music plays (more during the celebration).
    const sign = signRef.current;
    if (sign) {
      const party = sim.party < 4 ? 1 - sim.party / 4 : 0;
      const amp = (sim.playing ? 0.13 : 0.03) + party * 0.2;
      sign.rotation.z = Math.sin(sim.t * 2.4) * amp;
    }

    // At night, with full animations: flickering lantern, windows going off and on again.
    if (t.night && pace === 'full') {
      if (sim.t > flicker.current) {
        flicker.current = sim.t + 0.12 + Math.random() * 0.35;
        res.lanternMat.color.copy(linear(Math.random() < 0.7 ? t.lantern : t.lanternDim));
      }
      const ls = lateState.current;
      if (sim.t > ls.next) {
        ls.next = sim.t + 5 + Math.random() * 7;
        ls.on = !ls.on;
        res.lateMat.color.copy(linear(ls.on ? t.window : t.windowOff));
      }
    }
  });

  return (
    <group position={[x, 0, z]} scale={s}>
      <mesh geometry={res.walls} material={solid} />
      <mesh geometry={res.late} material={res.lateMat} />
      <mesh geometry={res.lantern} material={res.lanternMat} position={LANTERN_AT} />
      <group ref={signRef} position={SIGN_AT}>
        <mesh geometry={res.sign} material={solid} />
      </group>
      <primitive object={res.smoke} />
      <Bunting from={BUNTING_FROM} to={BUNTING_TO} />
    </group>
  );
}
