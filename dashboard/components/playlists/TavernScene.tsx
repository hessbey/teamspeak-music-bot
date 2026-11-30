// Small pixelated 3D scenes of the Playlists page (loaded in the browser only, see Tavern.tsx):
// - "barrel": during an import, parchment scrolls fall one by one into a tavern barrel that
//   turns slowly and squashes down at each arrival;
// - "chest": empty library, a wooden chest opens, shows that it is empty and closes again.
// Motion advances in frames of 1/12 s, like a 16-bit game animation.

import { useFrame } from '@react-three/fiber';
import { useMemo, useRef } from 'react';
import { Vector2, type Group, type Mesh } from 'three';

import { PALETTE_JOUR, PIXEL_COLORS as C, PixelCanvas, usePixelPalette } from '@/components/fx/pixel';

export type TavernKind = 'tonneau' | 'coffre';

/** Time rounded to the 1/12 s frame. */
const FPS = 12;
const stepped = (t: number) => Math.floor(t * FPS) / FPS;

interface Theme {
  wall: string;
  floor: string;
  shadow: string;
}

/** Ironwork and hoops: a grey present in both palettes (the day palette has no pierre-0). */
const IRON = C.pierre1;

// Night: cellar with a stone wall and a wooden floor (the chest's wood stands out from the grey wall).
// Day: village sky and grass.
const NUIT: Theme = { wall: C.pierre0, floor: C.bois2, shadow: C.bois1 };
const JOUR: Theme = { wall: C.ciel1, floor: C.herbe1, shadow: C.herbe0 };

/* ------------------------------------------------------------------ */
/* Barrel                                                              */
/* ------------------------------------------------------------------ */

const BARREL_H = 1.2;
/** Barrel radius at height y (bulging in the middle). */
const barrelR = (y: number) => 0.42 + 0.09 * (1 - (y / (BARREL_H / 2)) ** 2);

const SCROLLS = 3;
const CYCLE = 1.5; // seconds between two scrolls
const FALL = 0.75; // fall duration

function Scroll({ index }: { index: number }) {
  const ref = useRef<Group>(null);
  useFrame(({ clock }) => {
    const g = ref.current;
    if (!g) return;
    const t = stepped(clock.elapsedTime) + index * CYCLE;
    const phase = t % (CYCLE * SCROLLS);
    const k = phase / FALL;
    if (k > 1) {
      g.visible = false;
      return;
    }
    g.visible = true;
    g.position.set(0.08 * Math.sin(index * 2.1), 2.1 - 1.6 * k * k, 0.05 * Math.cos(index * 1.7));
    g.rotation.set(0.4 + index, phase * 4, Math.PI / 2 + phase * 3);
  });
  return (
    <group ref={ref} visible={false}>
      <mesh>
        <cylinderGeometry args={[0.08, 0.08, 0.42, 6]} />
        <meshStandardMaterial color={C.parchemin2} flatShading />
      </mesh>
      <mesh>
        <cylinderGeometry args={[0.09, 0.09, 0.08, 6]} />
        <meshStandardMaterial color={C.rouge1} flatShading />
      </mesh>
    </group>
  );
}

function Barrel({ theme }: { theme: Theme }) {
  const body = useRef<Group>(null);
  const profile = useMemo(() => {
    const pts: Vector2[] = [];
    for (let i = 0; i <= 8; i++) {
      const y = -BARREL_H / 2 + (BARREL_H * i) / 8;
      pts.push(new Vector2(barrelR(y), y));
    }
    return pts;
  }, []);

  useFrame(({ clock }) => {
    const g = body.current;
    if (!g) return;
    const t = stepped(clock.elapsedTime);
    g.rotation.y = t * 0.5;
    // A scroll has just arrived: the barrel squashes down for two frames.
    const since = (t % CYCLE) - FALL;
    const squash = since >= 0 && since < 2 / FPS;
    g.scale.set(squash ? 1.05 : 1, squash ? 0.93 : 1, squash ? 1.05 : 1);
  });

  const hoops = [-0.5, -0.24, 0.24, 0.5];
  return (
    <group>
      {/* Origin at the foot of the barrel: it squashes down onto the ground. */}
      <group ref={body} position={[0, -0.6, 0]}>
        <mesh position={[0, BARREL_H / 2, 0]}>
          <latheGeometry args={[profile, 10]} />
          <meshStandardMaterial color={C.bois6} flatShading />
        </mesh>
        {/* Dark interior, slightly below the rim: the barrel is open. */}
        <mesh position={[0, BARREL_H - 0.08, 0]} rotation={[-Math.PI / 2, 0, 0]}>
          <circleGeometry args={[barrelR(BARREL_H / 2 - 0.08) - 0.01, 10]} />
          <meshStandardMaterial color={C.bois1} flatShading />
        </mesh>
        {hoops.map((y) => (
          <mesh key={y} position={[0, BARREL_H / 2 + y, 0]} rotation={[Math.PI / 2, 0, 0]}>
            <torusGeometry args={[barrelR(y) + 0.012, 0.035, 4, 10]} />
            <meshStandardMaterial color={IRON} flatShading />
          </mesh>
        ))}
        {/* Tap */}
        <mesh position={[0, 0.3, barrelR(-0.3) + 0.05]}>
          <boxGeometry args={[0.1, 0.1, 0.14]} />
          <meshStandardMaterial color={C.miel} flatShading />
        </mesh>
      </group>
      <mesh position={[0, -0.595, 0]} rotation={[-Math.PI / 2, 0, 0]}>
        <circleGeometry args={[0.66, 12]} />
        <meshBasicMaterial color={theme.shadow} />
      </mesh>
      {Array.from({ length: SCROLLS }, (_, i) => (
        <Scroll key={i} index={i} />
      ))}
    </group>
  );
}

/* ------------------------------------------------------------------ */
/* Chest                                                               */
/* ------------------------------------------------------------------ */

const LID_CYCLE = 4; // seconds

function Chest({ theme }: { theme: Theme }) {
  const root = useRef<Group>(null);
  const lid = useRef<Group>(null);
  const shadow = useRef<Mesh>(null);

  useFrame(({ clock }) => {
    const t = stepped(clock.elapsedTime);
    const p = (t % LID_CYCLE) / LID_CYCLE;
    // Opening (0 → 0.2), chest open and empty (→ 0.6), closing (→ 0.72), small hop on closing.
    let open = 0;
    if (p < 0.2) open = p / 0.2;
    else if (p < 0.6) open = 1;
    else if (p < 0.72) open = 1 - (p - 0.6) / 0.12;
    if (lid.current) lid.current.rotation.x = -1.15 * open;
    const hop = p >= 0.72 && p < 0.8 ? 0.08 : 0;
    if (root.current) {
      root.current.position.y = hop;
      root.current.rotation.y = 0.5 * Math.sin(t * 0.7);
    }
    if (shadow.current) shadow.current.scale.setScalar(hop ? 0.9 : 1);
  });

  const W = 1.2;
  const H = 0.62;
  const D = 0.76;
  return (
    <group>
      <group ref={root}>
        <group position={[0, -0.6 + H / 2, 0]}>
          {/* Box: the top face, visible when the chest is open, is dark (the chest is empty). */}
          <mesh>
            <boxGeometry args={[W, H, D]} />
            <meshStandardMaterial attach="material-0" color={C.bois6} flatShading />
            <meshStandardMaterial attach="material-1" color={C.bois6} flatShading />
            <meshStandardMaterial attach="material-2" color={C.bois1} flatShading />
            <meshStandardMaterial attach="material-3" color={C.bois6} flatShading />
            <meshStandardMaterial attach="material-4" color={C.bois6} flatShading />
            <meshStandardMaterial attach="material-5" color={C.bois6} flatShading />
          </mesh>
          {/* Ironwork */}
          {[-W / 2 + 0.16, W / 2 - 0.16].map((x) => (
            <mesh key={x} position={[x, 0, 0]}>
              <boxGeometry args={[0.1, H + 0.02, D + 0.02]} />
              <meshStandardMaterial color={IRON} flatShading />
            </mesh>
          ))}
          {/* Lid, hinged on the back edge */}
          <group ref={lid} position={[0, H / 2, -D / 2]}>
            <mesh position={[0, 0.09, D / 2]}>
              <boxGeometry args={[W + 0.04, 0.18, D + 0.04]} />
              <meshStandardMaterial color={C.bois5} flatShading />
            </mesh>
            {[-W / 2 + 0.16, W / 2 - 0.16].map((x) => (
              <mesh key={x} position={[x, 0.09, D / 2]}>
                <boxGeometry args={[0.1, 0.2, D + 0.06]} />
                <meshStandardMaterial color={IRON} flatShading />
              </mesh>
            ))}
            {/* Lock */}
            <mesh position={[0, 0.02, D + 0.04]}>
              <boxGeometry args={[0.16, 0.18, 0.06]} />
              <meshStandardMaterial color={C.miel} flatShading />
            </mesh>
          </group>
        </group>
      </group>
      <mesh ref={shadow} position={[0, -0.595, 0]} rotation={[-Math.PI / 2, 0, 0]} scale={[1, 1, 1]}>
        <circleGeometry args={[0.85, 12]} />
        <meshBasicMaterial color={theme.shadow} />
      </mesh>
    </group>
  );
}

/* ------------------------------------------------------------------ */
/* Scene                                                               */
/* ------------------------------------------------------------------ */

interface TavernSceneProps {
  kind: TavernKind;
  animated: boolean;
  className?: string;
  /** WebGL context lost: the scene can no longer be displayed. */
  onFail?: () => void;
}

export default function TavernScene({ kind, animated, className, onFail }: TavernSceneProps) {
  const palette = usePixelPalette();
  const theme = palette === PALETTE_JOUR ? JOUR : NUIT;
  return (
    <PixelCanvas
      className={className}
      pixelSize={4}
      palette={palette}
      dither={0}
      frameloop={animated ? 'always' : 'demand'}
      camera={{ position: [0, 1.05, 2.7], fov: 38 }}
      onCreated={({ camera }) => camera.lookAt(0, 0.1, 0)}
      onContextLost={onFail}
      style={{ width: '100%', height: '100%' }}
    >
      <color attach="background" args={[theme.wall]} />
      <ambientLight intensity={0.75} />
      <directionalLight position={[2.5, 4, 3]} intensity={2.3} />
      <mesh position={[0, -0.6, -1]} rotation={[-Math.PI / 2, 0, 0]}>
        <planeGeometry args={[12, 4]} />
        <meshBasicMaterial color={theme.floor} />
      </mesh>
      {kind === 'tonneau' ? <Barrel theme={theme} /> : <Chest theme={theme} />}
    </PixelCanvas>
  );
}
