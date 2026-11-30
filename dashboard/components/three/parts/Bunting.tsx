// String of pennants between the tavern and a pole. It quivers during playback and flaps with each
// new track (small village celebration).

import { useFrame } from '@react-three/fiber';
import { useMemo, useRef } from 'react';
import * as THREE from 'three';

import { useOwned, useWorld } from '../context';

const FLAGS = 9;
/** Duration of the celebration after a new track (seconds). */
const PARTY = 4;

type V3 = [number, number, number];

export default function Bunting({ from, to }: { from: V3; to: V3 }) {
  const { theme: t, sim } = useWorld();

  // Attachment points along a sagging rope (parabola).
  const points = useMemo(() => {
    const out: THREE.Vector3[] = [];
    const n = 24;
    for (let i = 0; i <= n; i++) {
      const u = i / n;
      out.push(
        new THREE.Vector3(
          from[0] + (to[0] - from[0]) * u,
          from[1] + (to[1] - from[1]) * u - Math.sin(Math.PI * u) * 0.55,
          from[2] + (to[2] - from[2]) * u,
        ),
      );
    }
    return out;
  }, [from, to]);

  const res = useOwned(() => {
    const rope = new THREE.BufferGeometry().setFromPoints(points);
    const ropeMat = new THREE.LineBasicMaterial({ color: t.rope });
    const line = new THREE.Line(rope, ropeMat);
    const tri = new THREE.BufferGeometry();
    tri.setAttribute('position', new THREE.Float32BufferAttribute([-0.2, 0, 0, 0.2, 0, 0, 0, -0.42, 0], 3));
    const mats = t.flags.map((c) => new THREE.MeshBasicMaterial({ color: c, side: THREE.DoubleSide }));
    return {
      rope,
      line,
      tri,
      mats,
      dispose() {
        rope.dispose();
        ropeMat.dispose();
        tri.dispose();
        mats.forEach((m) => m.dispose());
      },
    };
  }, [t, points]);

  const flags = useRef<(THREE.Mesh | null)[]>([]);

  useFrame(() => {
    const party = sim.party < PARTY ? 1 - sim.party / PARTY : 0;
    const amp = (sim.playing ? 0.12 : 0.04) + party * 0.55;
    const speed = 3 + party * 6;
    flags.current.forEach((m, i) => {
      if (m) m.rotation.z = Math.sin(sim.t * speed + i * 1.3) * amp;
    });
  });

  return (
    <group>
      <primitive object={res.line} />
      {Array.from({ length: FLAGS }, (_, i) => {
        const p = points[Math.round(((i + 1) / (FLAGS + 1)) * (points.length - 1))];
        return (
          <mesh
            key={i}
            ref={(m) => {
              flags.current[i] = m;
            }}
            geometry={res.tri}
            material={res.mats[i % res.mats.length]}
            position={[p.x, p.y, p.z]}
          />
        );
      })}
    </group>
  );
}
