// Preview for the Animations section: a tavern tankard in pixelated 3D, standing on the table.
// Full: it spins, hops and foams. Reduced: it spins slowly, nothing more, at the reduced frame
// rate of the other scenes (REDUCED_FPS) rather than the screen's.
// Loaded in the browser only (next/dynamic, ssr: false).
import { useFrame } from '@react-three/fiber';
import { useRef } from 'react';
import type { Group, Mesh } from 'three';

import { PIXEL_COLORS as C, PixelCanvas, REDUCED_FPS, useFixedRate, usePixelPalette } from '@/components/fx/pixel';

const BUBBLES = [
  { x: -0.22, z: 0.12, phase: 0 },
  { x: 0.18, z: -0.1, phase: 0.36 },
  { x: 0.02, z: 0.26, phase: 0.7 },
];

function Chope({ lively }: { lively: boolean }) {
  const group = useRef<Group>(null);
  const bubbles = useRef<(Mesh | null)[]>([]);
  useFixedRate(lively ? null : REDUCED_FPS);

  useFrame((state, dt) => {
    const t = state.clock.elapsedTime;
    const g = group.current;
    if (g) {
      g.rotation.y += Math.min(dt, 0.1) * (lively ? 0.9 : 0.25);
      // Small regular hop, in steps of 0.04 (about one rendered pixel).
      g.position.y = lively ? Math.round(Math.max(0, Math.sin(t * 3.2)) * 3) * 0.04 : 0;
    }
    bubbles.current.forEach((m, i) => {
      if (!m) return;
      const p = (t * 0.55 + BUBBLES[i].phase) % 1;
      m.visible = lively;
      m.position.y = 1.55 + p * 0.8;
      m.scale.setScalar(p > 0.85 ? 0.6 : 1);
    });
  });

  return (
    <group ref={group}>
      {/* Wooden body with iron hoops. */}
      <mesh position={[0, 0.65, 0]}>
        <cylinderGeometry args={[0.62, 0.66, 1.3, 10]} />
        <meshStandardMaterial color={C.bois6} flatShading />
      </mesh>
      {[0.18, 1.1].map((y) => (
        <mesh key={y} position={[0, y, 0]}>
          <cylinderGeometry args={[0.69, 0.7, 0.12, 10]} />
          <meshStandardMaterial color={C.pierre2} flatShading />
        </mesh>
      ))}
      {/* Handle. */}
      <mesh position={[0.66, 0.68, 0]} rotation={[0, 0, -Math.PI / 2]}>
        <torusGeometry args={[0.36, 0.1, 6, 10, Math.PI]} />
        <meshStandardMaterial color={C.pierre2} flatShading />
      </mesh>
      {/* Foam. */}
      <mesh position={[0, 1.38, 0]}>
        <cylinderGeometry args={[0.66, 0.64, 0.2, 10]} />
        <meshStandardMaterial color={C.parchemin2} flatShading />
      </mesh>
      {[
        [-0.25, 1.5, 0.1],
        [0.2, 1.52, -0.15],
        [0.05, 1.55, 0.3],
      ].map(([x, y, z]) => (
        <mesh key={`${x}`} position={[x, y, z]}>
          <icosahedronGeometry args={[0.24, 0]} />
          <meshStandardMaterial color={C.parchemin2} flatShading />
        </mesh>
      ))}
      {BUBBLES.map((b, i) => (
        <mesh
          key={i}
          ref={(m) => {
            bubbles.current[i] = m;
          }}
          position={[b.x, 1.6, b.z]}
          visible={lively}
        >
          <boxGeometry args={[0.12, 0.12, 0.12]} />
          <meshStandardMaterial color={C.creme} flatShading />
        </mesh>
      ))}
    </group>
  );
}

export default function MotionPreview({ lively, onFail }: { lively: boolean; onFail?: () => void }) {
  const palette = usePixelPalette();
  return (
    <PixelCanvas
      style={{ position: 'absolute', inset: 0 }}
      pixelSize={4}
      palette={palette}
      dither={0}
      frameloop={lively ? 'always' : 'demand'}
      camera={{ position: [0, 2.1, 5.4], fov: 34 }}
      onCreated={({ camera }) => camera.lookAt(0, 0.9, 0)}
      onContextLost={onFail}
    >
      <ambientLight intensity={0.9} />
      <directionalLight position={[2.5, 4, 3]} intensity={2.2} />
      {/* Shadow on the table. */}
      <mesh position={[0, 0.005, 0]} rotation={[-Math.PI / 2, 0, 0]}>
        <circleGeometry args={[0.85, 12]} />
        <meshBasicMaterial color={C.bois2} />
      </mesh>
      <Chope lively={lively} />
    </PixelCanvas>
  );
}
