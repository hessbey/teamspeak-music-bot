// Turntable in pixelated 3D (PixelCanvas: low-resolution rendering, art style palette, dithering):
// wooden base, platter, record (put down when a track arrives, removed when there is none left)
// spinning during playback, tonearm that lowers and lifts. Christmas theme: snow on the base,
// hat on the tonearm base and a string of lights on the front.
// Loaded in the browser only (next/dynamic, ssr: false).
//
// On-demand rendering: a frame is only computed if something moves (spinning record, moving
// tonearm, new record) or if a prop changes. When idle, no computation at all.
import { useFrame, useThree } from '@react-three/fiber';
import { useEffect, useMemo, useRef } from 'react';
import { CanvasTexture, type Group, type Mesh } from 'three';

import { PIXEL_COLORS as C, PixelCanvas, pixelTexture, usePixelPalette } from '@/components/fx/pixel';
import styles from './Platine.module.css';

/** Tonearm angle: lifted (on its rest) and lowered onto the edge of the record. */
const ARM_REST = 0.05;
const ARM_PLAY = -0.62;
/** Speed of the record (revolutions per second) and of the tonearm (radians per second). */
const SPIN = 0.45;
const ARM_SPEED = 1.6;

/** Top of the record, 32 × 32 pixels: grooves, highlight, striped red label (so the rotation shows). */
function recordTexture(): CanvasTexture {
  const size = 32;
  const cv = document.createElement('canvas');
  cv.width = size;
  cv.height = size;
  const ctx = cv.getContext('2d')!;
  const c = size / 2;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x + 0.5 - c;
      const dy = y + 0.5 - c;
      const r = Math.sqrt(dx * dx + dy * dy) / c;
      const ang = Math.atan2(dy, dx);
      let col: string = C.nuit0;
      if ((r > 0.55 && r < 0.62) || (r > 0.75 && r < 0.81)) col = C.nuit3;
      if (r > 0.42 && r < 0.92 && ang > 0.3 && ang < 0.75) col = C.nuit4;
      if (r <= 0.36) col = Math.abs(dy) < 1.5 ? C.paille : C.rouge1;
      if (r <= 0.08) col = C.paille;
      ctx.fillStyle = col;
      ctx.fillRect(x, y, 1, 1);
    }
  }
  return pixelTexture(new CanvasTexture(cv));
}

interface Props {
  playing: boolean;
  /** Full animations: the record spins, the tonearm moves (otherwise: still image). */
  rich: boolean;
  /** Changes with each track: the record hops a little (new record put down). null: bare platter. */
  trackKey: string | null;
  /** Christmas theme: decorations. */
  noel?: boolean;
}

/** Bulbs of the string of lights (front), from left to right. */
const BULBS = [C.rouge2, C.miel, C.herbe1, C.azur, C.rouge2, C.miel, C.herbe1];

/** Snow piles on the base (x, z, width, depth), where the platter and the tonearm do not pass. */
const SNOW: [number, number, number, number][] = [
  [-1.45, -1.0, 0.42, 0.34],
  [-1.5, 0.95, 0.34, 0.42],
  [1.4, 0.95, 0.5, 0.36],
  [0.75, -1.02, 0.3, 0.3],
];

/** Christmas decorations for the turntable: snow, hat with a pompom, string of lights. */
function Noel() {
  return (
    <group>
      {/* Small snow piles at the corners of the base: three stepped layers, lit like the rest
                (light top, shaded sides) to give them volume */}
      {SNOW.map(([x, z, w, d], i) => (
        <group key={i} position={[x, 0.52, z]}>
          <mesh position={[0, 0.04, 0]}>
            <boxGeometry args={[w, 0.08, d]} />
            <meshStandardMaterial color={C.creme} emissive={C.pierre3} emissiveIntensity={0.75} flatShading />
          </mesh>
          <mesh position={[w * 0.08, 0.115, -d * 0.06]}>
            <boxGeometry args={[w * 0.64, 0.07, d * 0.62]} />
            <meshStandardMaterial color={C.creme} emissive={C.pierre3} emissiveIntensity={0.75} flatShading />
          </mesh>
          <mesh position={[-w * 0.04, 0.17, -d * 0.1]}>
            <boxGeometry args={[w * 0.3, 0.05, d * 0.3]} />
            <meshStandardMaterial color={C.creme} emissive={C.pierre3} emissiveIntensity={0.75} flatShading />
          </mesh>
        </group>
      ))}
      {/* Hat on the tonearm base: red cone, white brim and pompom */}
      <group position={[1.2, 0.86, -0.8]}>
        <mesh position={[0, 0.05, 0]}>
          <cylinderGeometry args={[0.26, 0.26, 0.1, 10]} />
          <meshBasicMaterial color={C.creme} />
        </mesh>
        <mesh position={[0.04, 0.3, 0]} rotation={[0, 0, -0.35]}>
          <coneGeometry args={[0.22, 0.46, 8]} />
          <meshBasicMaterial color={C.rouge1} />
        </mesh>
        <mesh position={[0.14, 0.52, 0]}>
          <boxGeometry args={[0.12, 0.12, 0.12]} />
          <meshBasicMaterial color={C.creme} />
        </mesh>
      </group>
      {/* String of lights: bulbs under the front edge */}
      {BULBS.map((c, i) => (
        <mesh key={i} position={[-1.05 + i * 0.3, 0.44, 1.215]}>
          <boxGeometry args={[0.1, 0.12, 0.04]} />
          <meshBasicMaterial color={c} />
        </mesh>
      ))}
    </group>
  );
}

interface SceneProps extends Props {
  /** WebGL context lost: the scene can no longer be displayed. */
  onFail?: () => void;
}

function Platine({ playing, rich, trackKey, noel }: Props) {
  const record = useRef<Mesh>(null);
  const arm = useRef<Group>(null);
  const hop = useRef(0);
  const armAngle = useRef(playing ? ARM_PLAY : ARM_REST);
  const tex = useMemo(() => recordTexture(), []);
  useEffect(() => () => tex.dispose(), [tex]);
  const invalidate = useThree((s) => s.invalidate);
  // Any change restarts on-demand rendering; useFrame keeps it going while things move.
  useEffect(() => invalidate(), [invalidate, playing, rich, trackKey, noel]);

  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (rich && trackKey) hop.current = 1;
  }, [trackKey, rich]);

  useFrame((state, dt) => {
    const step = Math.min(dt, 0.1);
    let more = false;
    if (record.current) {
      if (rich && playing) {
        record.current.rotation.y -= step * SPIN * Math.PI * 2;
        more = true;
      }
      if (hop.current > 0) {
        hop.current = Math.max(0, hop.current - step * 3.5);
        // Hop in crisp steps (4 heights), like a game animation.
        const h = Math.ceil(Math.sin(hop.current * Math.PI) * 4) / 4;
        record.current.position.y = 0.6 + h * 0.18;
        more = true;
      } else {
        record.current.position.y = 0.6;
      }
    }
    const target = playing ? ARM_PLAY : ARM_REST;
    if (!rich) armAngle.current = target;
    else if (armAngle.current !== target) {
      const d = target - armAngle.current;
      const mv = Math.sign(d) * Math.min(Math.abs(d), step * ARM_SPEED);
      armAngle.current += mv;
      more = true;
    }
    if (arm.current) arm.current.rotation.y = armAngle.current;
    if (more) state.invalidate();
  });

  return (
    <group position={[0, -0.2, 0]}>
      {/* Drop shadow */}
      <mesh position={[0.05, 0.001, 0.12]} rotation={[-Math.PI / 2, 0, 0]}>
        <planeGeometry args={[3.7, 2.7]} />
        <meshBasicMaterial color={C.encre} />
      </mesh>
      {/* Wooden base */}
      <mesh position={[0, 0.27, 0]}>
        <boxGeometry args={[3.4, 0.5, 2.4]} />
        <meshStandardMaterial color={C.bois6} flatShading roughness={0.9} />
      </mesh>
      {/* Light and buttons on the front */}
      <mesh position={[-1.4, 0.3, 1.205]}>
        <boxGeometry args={[0.16, 0.1, 0.02]} />
        <meshBasicMaterial color={playing ? C.herbe2 : C.rouge0} />
      </mesh>
      {[1.0, 1.35].map((x) => (
        <mesh key={x} position={[x, 0.3, 1.22]} rotation={[Math.PI / 2, 0, 0]}>
          <cylinderGeometry args={[0.09, 0.09, 0.06, 8]} />
          <meshStandardMaterial color={C.miel} flatShading />
        </mesh>
      ))}
      {/* Metal platter */}
      <mesh position={[-0.45, 0.57, 0]}>
        <cylinderGeometry args={[1.02, 1.02, 0.06, 28]} />
        <meshStandardMaterial color={C.pierre1} flatShading metalness={0.2} roughness={0.6} />
      </mesh>
      {/* Record (the top carries the texture) and spindle */}
      <group position={[-0.45, 0, 0]}>
        <mesh ref={record} position={[0, 0.6, 0]} visible={trackKey !== null}>
          <cylinderGeometry args={[0.96, 0.96, 0.03, 28]} />
          <meshStandardMaterial attach="material-0" color={C.encre} flatShading />
          <meshStandardMaterial attach="material-1" map={tex} roughness={0.5} />
          <meshStandardMaterial attach="material-2" color={C.encre} />
        </mesh>
        {/* Bare platter: green felt and its ring (palette colours, flat) */}
        <group visible={trackKey === null}>
          <mesh position={[0, 0.602, 0]} rotation={[-Math.PI / 2, 0, 0]}>
            <circleGeometry args={[0.9, 28]} />
            <meshBasicMaterial color={C.sapin} />
          </mesh>
          <mesh position={[0, 0.604, 0]} rotation={[-Math.PI / 2, 0, 0]}>
            <ringGeometry args={[0.5, 0.6, 28]} />
            <meshBasicMaterial color={C.herbe0} />
          </mesh>
        </group>
        <mesh position={[0, 0.66, 0]}>
          <cylinderGeometry args={[0.035, 0.035, 0.1, 6]} />
          <meshStandardMaterial color={C.pierre3} />
        </mesh>
      </group>
      {/* Tonearm: base, arm, head; pivots around its base */}
      <group position={[1.2, 0.56, -0.8]}>
        <mesh position={[0, 0.08, 0]}>
          <cylinderGeometry args={[0.2, 0.24, 0.16, 10]} />
          <meshStandardMaterial color={C.pierre0} flatShading />
        </mesh>
        <group ref={arm} rotation={[0, ARM_REST, 0]}>
          <mesh position={[0, 0.2, 0.62]}>
            <boxGeometry args={[0.08, 0.06, 1.3]} />
            <meshStandardMaterial color={C.pierre3} flatShading metalness={0.3} roughness={0.5} />
          </mesh>
          <mesh position={[0, 0.17, 1.3]}>
            <boxGeometry args={[0.18, 0.1, 0.24]} />
            <meshStandardMaterial color={C.encre} flatShading />
          </mesh>
          <mesh position={[0, 0.2, -0.16]}>
            <boxGeometry args={[0.16, 0.14, 0.14]} />
            <meshStandardMaterial color={C.pierre2} flatShading />
          </mesh>
        </group>
        {/* Arm rest */}
        <mesh position={[0.06, 0.1, 1.05]}>
          <boxGeometry args={[0.08, 0.2, 0.08]} />
          <meshStandardMaterial color={C.pierre1} flatShading />
        </mesh>
      </group>
      {noel && <Noel />}
    </group>
  );
}

export default function PlatineScene({ onFail, ...props }: SceneProps) {
  const palette = usePixelPalette();
  return (
    <div className={styles.scene}>
      <PixelCanvas
        pixelSize={4}
        palette={palette}
        dither={1}
        frameloop="demand"
        camera={{ position: [0, 3.4, 3.9], fov: 36 }}
        onCreated={({ camera }) => camera.lookAt(0, 0.25, 0.15)}
        onContextLost={onFail}
        style={{ width: '100%', height: '100%' }}
      >
        {/* Lighting tuned so that the top of the base keeps exactly the palette colour
                    (crisp flat colour); only the faces in shadow are dithered. */}
        <ambientLight intensity={0.45} />
        <directionalLight position={[-2.5, 5, 3]} intensity={0.72} />
        <Platine {...props} />
      </PixelCanvas>
    </div>
  );
}
