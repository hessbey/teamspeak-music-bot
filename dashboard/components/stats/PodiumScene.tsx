// 3D podium of the three most played tracks, in pixel art: a wooden tavern stand, a cup for the
// winner, tankards for the others, barrels, a candle and a string of pennants.
// Low-resolution rendering through PixelCanvas (art style palette, dithering); stepped motion
// (positions recomputed 10 times per second) to keep the look of a 16-bit game.
// Everything is procedural: textures drawn pixel by pixel, no downloaded assets.

import { useFrame, useThree } from '@react-three/fiber';
import { useLayoutEffect, useMemo, useRef } from 'react';
import * as THREE from 'three';

import { PALETTE_JOUR, PIXEL_COLORS as C, PixelCanvas, pixelTexture, usePixelPalette } from '@/components/fx/pixel';
import { useMediaQuery } from './hooks';

export interface PodiumEntry {
  title: string;
  plays: number;
}

export interface PodiumSceneProps {
  /** The top three (index 0 = first). */
  entries: PodiumEntry[];
  /** "full": animated; "reduced": still image. */
  level: 'full' | 'reduced';
  /** Render loop paused (off screen, hidden tab). */
  paused: boolean;
  /** Play the entrance (stand rising, trophies falling). */
  intro: boolean;
  hovered: number | null;
  onHover: (i: number | null) => void;
  /** WebGL context lost: the scene can no longer be displayed. */
  onFail?: () => void;
}

/** Motion rate: 10 positions per second, like an animated sprite. */
const FPS = 10;
const stepTime = (t: number) => Math.floor(t * FPS) / FPS;
/** Progress 0 → 1 in `n` steps between `start` and `start + dur`. */
const stepped = (t: number, start: number, dur: number, n: number) => Math.min(1, Math.max(0, Math.floor(((t - start) / dur) * n) / n));

// Layout: II on the left, I in the middle, III on the right.
const SLOTS = [
  { x: 0, h: 1.5, delay: 0.5 },
  { x: -1.62, h: 1.05, delay: 0.25 },
  { x: 1.62, h: 0.7, delay: 0 },
];
const STAGE_Y = 0.24;
const BLOCK_W = 1.44;
const BLOCK_D = 1.3;

/* ------------------------------------------------------------------ */
/* Hand-drawn textures                                                 */
/* ------------------------------------------------------------------ */

function canvasTexture(w: number, h: number, draw: (px: (x: number, y: number, c: string, w?: number, h?: number) => void) => void): THREE.CanvasTexture {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const g = c.getContext('2d')!;
  draw((x, y, col, ww = 1, hh = 1) => {
    g.fillStyle = col;
    g.fillRect(x, y, ww, hh);
  });
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return pixelTexture(tex);
}

/** Horizontal 8 px planks, dark joints and a few nails. */
function plankTexture(base: string, alt: string, seam: string, nail: string): THREE.CanvasTexture {
  return canvasTexture(32, 32, (px) => {
    for (let row = 0; row < 4; row++) {
      px(0, row * 8, row % 2 ? alt : base, 32, 8);
      px(0, row * 8 + 7, seam, 32, 1);
      const cut = (row * 13 + 7) % 32;
      px(cut, row * 8, seam, 1, 7);
      px((cut + 3) % 32, row * 8 + 3, nail);
      px((cut + 28) % 32, row * 8 + 3, nail);
    }
  });
}

const DIGITS: Record<number, string[]> = {
  1: ['.#.', '##.', '.#.', '.#.', '###'],
  2: ['###', '..#', '###', '#..', '###'],
  3: ['###', '..#', '.##', '..#', '###'],
};

/** Rank plate: 3 × 5 pixel digit on a 7 × 9 bordered plate. Few texels, so that none of them
 *  disappears when the plate only covers a dozen rendered pixels. */
function plaqueTexture(rank: number, face: string, edge: string, ink: string): THREE.CanvasTexture {
  return canvasTexture(7, 9, (px) => {
    px(0, 0, edge, 7, 9);
    px(1, 1, face, 5, 7);
    DIGITS[rank].forEach((line, y) =>
      [...line].forEach((ch, x) => {
        if (ch === '#') px(2 + x, 2 + y, ink);
      }),
    );
  });
}

/** Sign: a music note on a plank. */
function signTexture(wood: string, edge: string, ink: string): THREE.CanvasTexture {
  const NOTE = ['....####', '....#..#', '....#..#', '....#..#', '..###.##', '.####.##', '.####...', '..##....'];
  return canvasTexture(24, 16, (px) => {
    px(0, 0, edge, 24, 16);
    px(1, 1, wood, 22, 14);
    px(1, 7, edge, 22, 1);
    NOTE.forEach((line, y) =>
      [...line].forEach((ch, x) => {
        if (ch === '#') px(8 + x, 4 + y, ink);
      }),
    );
  });
}

/* ------------------------------------------------------------------ */
/* Tavern scenery                                                      */
/* ------------------------------------------------------------------ */

function Barrel({ x, z, light }: { x: number; z: number; light: boolean }) {
  return (
    <group position={[x, 0, z]}>
      <mesh position={[0, 0.6, 0]}>
        <cylinderGeometry args={[0.5, 0.5, 1.2, 10]} />
        <meshLambertMaterial color={light ? C.bois6 : C.bois4} flatShading />
      </mesh>
      {[0.2, 1.0].map((y) => (
        <mesh key={y} position={[0, y, 0]}>
          <cylinderGeometry args={[0.53, 0.53, 0.1, 10]} />
          <meshLambertMaterial color={C.pierre1} flatShading />
        </mesh>
      ))}
      <mesh position={[0, 0.6, 0]}>
        <cylinderGeometry args={[0.55, 0.55, 0.22, 10]} />
        <meshLambertMaterial color={light ? C.bois5 : C.bois3} flatShading />
      </mesh>
    </group>
  );
}

function Candle({ x, y, z, animate }: { x: number; y: number; z: number; animate: boolean }) {
  const flame = useRef<THREE.Mesh>(null);
  useFrame(({ clock }) => {
    if (!animate || !flame.current) return;
    // Three flame shapes following one another, in steps.
    const k = Math.floor(clock.elapsedTime * 6) % 3;
    flame.current.scale.set(k === 1 ? 0.8 : 1, k === 2 ? 1.25 : 1, 1);
  });
  return (
    <group position={[x, y, z]}>
      <mesh position={[0, 0.16, 0]}>
        <cylinderGeometry args={[0.08, 0.08, 0.32, 6]} />
        <meshLambertMaterial color={C.parchemin2} flatShading />
      </mesh>
      <mesh ref={flame} position={[0, 0.42, 0]}>
        <coneGeometry args={[0.07, 0.2, 4]} />
        <meshBasicMaterial color={C.miel} />
      </mesh>
    </group>
  );
}

/** String of pennants swaying gently. */
function Garland({ animate }: { animate: boolean }) {
  const ref = useRef<THREE.Group>(null);
  const flags = useMemo(() => {
    const cols = [C.rouge1, C.miel, C.herbe0, C.parchemin2];
    // No pennant in front of the sign: the string hangs on either side.
    return Array.from({ length: 13 }, (_, i) => {
      const x = -4.2 + i * 0.7;
      const y = 4.05 - 0.45 * (1 - (x / 4.4) ** 2);
      return { x, y, color: cols[i % cols.length] };
    }).filter((f) => Math.abs(f.x) > 0.9);
  }, []);
  useFrame(({ clock }) => {
    if (!animate || !ref.current) return;
    const t = stepTime(clock.elapsedTime);
    ref.current.rotation.x = Math.round(Math.sin(t * 1.6) * 3) * 0.03;
  });
  return (
    <group ref={ref} position={[0, 0, -0.6]}>
      {flags.map((f) => (
        <mesh key={f.x} position={[f.x, f.y - 0.18, 0]} rotation={[0, Math.PI / 4, Math.PI]}>
          <coneGeometry args={[0.2, 0.38, 3]} />
          <meshLambertMaterial color={f.color} flatShading />
        </mesh>
      ))}
    </group>
  );
}

function Tavern({ light, animate }: { light: boolean; animate: boolean }) {
  const tex = useMemo(() => {
    // Day: wall of brown planks, so that the golden cup and the tankards stand out.
    const wall = light
      ? plankTexture(C.bois5, C.bois5, C.bois2, C.bois6)
      : plankTexture(C.bois2, C.bois2, C.bois1, C.bois3);
    wall.wrapS = wall.wrapT = THREE.RepeatWrapping;
    wall.repeat.set(5, 3);
    wall.rotation = Math.PI / 2;
    const floor = light ? plankTexture(C.bois5, C.bois5, C.bois2, C.bois2) : plankTexture(C.bois3, C.bois3, C.bois1, C.bois1);
    floor.wrapS = floor.wrapT = THREE.RepeatWrapping;
    floor.repeat.set(6, 4.5);
    const stage = light ? plankTexture(C.bois6, C.bois6, C.bois5, C.parchemin2) : plankTexture(C.bois4, C.bois4, C.bois2, C.pierre2);
    stage.wrapS = stage.wrapT = THREE.RepeatWrapping;
    stage.repeat.set(4, 1);
    const sign = signTexture(light ? C.paille : C.bois6, C.brou, C.brou);
    return { wall, floor, stage, sign };
  }, [light]);
  useLayoutEffect(() => () => Object.values(tex).forEach((t) => t.dispose()), [tex]);

  return (
    <group>
      {/* Plank wall and beam */}
      <mesh position={[0, 2.6, -2.4]}>
        <planeGeometry args={[16, 6.4]} />
        <meshLambertMaterial map={tex.wall} />
      </mesh>
      <mesh position={[0, 4.5, -2.2]}>
        <boxGeometry args={[16, 0.36, 0.36]} />
        <meshLambertMaterial color={light ? C.bois2 : C.bois1} flatShading />
      </mesh>
      {/* Floor */}
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0, 4.6]}>
        <planeGeometry args={[20, 14]} />
        <meshLambertMaterial map={tex.floor} />
      </mesh>
      {/* Stand */}
      <mesh position={[0, STAGE_Y / 2, 0]}>
        <boxGeometry args={[5.6, STAGE_Y, 2]} />
        <meshLambertMaterial map={tex.stage} />
      </mesh>
      {/* Hanging sign */}
      <group position={[0, 3.5, -2.1]}>
        {[-0.5, 0.5].map((x) => (
          <mesh key={x} position={[x, 0.62, 0]}>
            <boxGeometry args={[0.04, 0.5, 0.04]} />
            <meshLambertMaterial color={C.pierre1} />
          </mesh>
        ))}
        <mesh>
          <boxGeometry args={[1.5, 1, 0.08]} />
          <meshLambertMaterial map={tex.sign} />
        </mesh>
      </group>
      <Garland animate={animate} />
      <Barrel x={-3.9} z={-1.1} light={light} />
      <Barrel x={3.9} z={-1.1} light={light} />
      <Barrel x={4.6} z={0.3} light={light} />
      <Candle x={-3.9} y={1.2} z={-1.1} animate={animate} />
    </group>
  );
}

/* ------------------------------------------------------------------ */
/* Trophies                                                            */
/* ------------------------------------------------------------------ */

function Cup() {
  const profile = useMemo(
    () =>
      [
        [0.001, 0],
        [0.32, 0],
        [0.32, 0.08],
        [0.12, 0.14],
        [0.08, 0.36],
        [0.14, 0.44],
        [0.36, 0.52],
        [0.42, 0.78],
        [0.44, 0.98],
        [0.38, 0.98],
        [0.3, 0.6],
        [0.001, 0.56],
      ].map(([x, y]) => new THREE.Vector2(x, y)),
    [],
  );
  return (
    <group>
      <mesh>
        <latheGeometry args={[profile, 8]} />
        <meshPhongMaterial color={C.miel} specular={C.paille} shininess={40} flatShading side={THREE.DoubleSide} />
      </mesh>
      {[-1, 1].map((s) => (
        <mesh key={s} position={[s * 0.42, 0.72, 0]} rotation={[0, 0, s > 0 ? -Math.PI / 2 : Math.PI / 2]}>
          <torusGeometry args={[0.16, 0.045, 4, 6, Math.PI]} />
          <meshPhongMaterial color={C.ocre} flatShading />
        </mesh>
      ))}
    </group>
  );
}

function Tankard({ body, band, foam }: { body: string; band: string; foam: string }) {
  return (
    <group>
      <mesh position={[0, 0.34, 0]}>
        <cylinderGeometry args={[0.28, 0.3, 0.68, 8]} />
        <meshPhongMaterial color={body} shininess={20} flatShading />
      </mesh>
      {[0.12, 0.56].map((y) => (
        <mesh key={y} position={[0, y, 0]}>
          <cylinderGeometry args={[0.31, 0.31, 0.07, 8]} />
          <meshLambertMaterial color={band} flatShading />
        </mesh>
      ))}
      <mesh position={[0, 0.74, 0]}>
        <cylinderGeometry args={[0.3, 0.27, 0.14, 8]} />
        <meshLambertMaterial color={foam} flatShading />
      </mesh>
      <mesh position={[0.12, 0.86, 0.08]}>
        <icosahedronGeometry args={[0.13, 0]} />
        <meshLambertMaterial color={foam} flatShading />
      </mesh>
      <mesh position={[0.34, 0.38, 0]} rotation={[0, 0, -Math.PI / 2]}>
        <torusGeometry args={[0.18, 0.05, 4, 6, Math.PI]} />
        <meshLambertMaterial color={band} flatShading />
      </mesh>
    </group>
  );
}

/* ------------------------------------------------------------------ */
/* Podium steps                                                        */
/* ------------------------------------------------------------------ */

interface StepProps {
  rank: number;
  filled: boolean;
  light: boolean;
  animate: boolean;
  intro: boolean;
  hovered: boolean;
  onHover: (i: number | null) => void;
}

function Step({ rank, filled, light, animate, intro, hovered, onHover }: StepProps) {
  const slot = SLOTS[rank];
  const block = useRef<THREE.Group>(null);
  const prize = useRef<THREE.Group>(null);
  const start = useRef<number | null>(null);
  const tex = useMemo(() => {
    const side = light ? plankTexture(C.ocre, C.ocre, C.bois5, C.bois5) : plankTexture(C.bois6, C.bois6, C.bois3, C.bois4);
    side.wrapS = side.wrapT = THREE.RepeatWrapping;
    side.repeat.set(1.5, slot.h / 0.6);
    const faces = [
      [C.miel, C.ocre, C.brou],
      [C.pierre3, C.pierre1, C.brou],
      [C.bois5, C.brou, C.paille],
    ][rank];
    const plaque = plaqueTexture(rank + 1, faces[0], faces[1], faces[2]);
    return { side, plaque };
  }, [light, rank, slot.h]);
  useLayoutEffect(() => () => Object.values(tex).forEach((t) => t.dispose()), [tex]);

  const { invalidate } = useThree();
  // Still image (reduced animations): redraw only when the hover changes.
  useLayoutEffect(() => {
    if (!animate) invalidate();
  }, [hovered, animate, invalidate]);

  useFrame(({ clock }) => {
    const t = clock.elapsedTime;
    if (start.current === null) start.current = t;
    const since = t - start.current;
    // Entrance: the step rises out of the stand in 5 steps, then the trophy falls in 4.
    const rise = intro && animate ? stepped(since, slot.delay, 0.5, 5) : 1;
    const drop = intro && animate ? stepped(since, slot.delay + 0.55, 0.32, 4) : 1;
    if (block.current) block.current.scale.y = Math.max(0.001, rise);
    if (!prize.current) return;
    const st = stepTime(t);
    let y = slot.h + STAGE_Y + (1 - drop) * 2.4;
    let rot = rank === 0 ? 0 : rank === 1 ? 0.5 : -0.5;
    if (animate) {
      // Slow rotation in sixteenths of a turn, small hop when the step is hovered.
      rot += Math.floor(st * (hovered ? 6 : 2)) * (Math.PI / 8) * (rank === 1 ? -1 : 1);
      if (hovered) y += Math.floor(st * 4) % 2 ? 0.16 : 0;
      else if (rank === 0) y += Math.floor(st * 2) % 2 ? 0.06 : 0;
    } else if (hovered) {
      y += 0.12;
    }
    prize.current.position.y = y;
    prize.current.rotation.y = rot;
    prize.current.visible = filled && (drop > 0 || !intro);
  });

  const over = (e: { stopPropagation: () => void }) => {
    e.stopPropagation();
    if (filled) onHover(rank);
  };

  return (
    <group position={[slot.x, 0, 0]}>
      <group ref={block} position={[0, STAGE_Y, 0]}>
        <mesh position={[0, slot.h / 2, 0]} onPointerOver={over} onPointerOut={() => onHover(null)}>
          <boxGeometry args={[BLOCK_W, slot.h, BLOCK_D]} />
          <meshLambertMaterial map={tex.side} />
        </mesh>
        {/* Dark rim at the top of the step */}
        <mesh position={[0, slot.h - 0.04, 0]}>
          <boxGeometry args={[BLOCK_W + 0.08, 0.1, BLOCK_D + 0.08]} />
          <meshLambertMaterial color={light ? C.bois5 : C.bois2} flatShading />
        </mesh>
        <mesh position={[0, Math.min(slot.h / 2, slot.h - 0.42), BLOCK_D / 2 + 0.03]}>
          <boxGeometry args={[0.44, 0.56, 0.06]} />
          <meshLambertMaterial map={tex.plaque} />
        </mesh>
      </group>
      {/* Shadow under the trophy */}
      {filled && (
        <mesh position={[0, slot.h + STAGE_Y + 0.012, 0]} rotation={[-Math.PI / 2, 0, 0]}>
          <circleGeometry args={[0.42, 8]} />
          <meshBasicMaterial color={C.bois1} transparent opacity={0.5} />
        </mesh>
      )}
      <group ref={prize} position={[0, slot.h + STAGE_Y, 0]}>
        {rank === 0 ? (
          <Cup />
        ) : rank === 1 ? (
          <Tankard body={C.pierre2} band={C.pierre1} foam={C.parchemin3} />
        ) : (
          <Tankard body={C.bois6} band={C.bois2} foam={C.parchemin2} />
        )}
      </group>
    </group>
  );
}

/** Framing: the camera moves back on a narrow or tall frame to keep the whole stand in width
 *  (the barrels at the edge may be cropped); the aim rises a little so as not to show only the floor. */
function Rig() {
  const { camera, size, invalidate } = useThree();
  useLayoutEffect(() => {
    const aspect = size.width / Math.max(1, size.height);
    // On a phone, framing is tighter: the stand matters more than the barrels.
    const fit = size.width < 520 ? 1.3 : 1.55;
    const dist = 7.6 * Math.min(2, Math.max(1, fit / aspect));
    camera.position.set(0, 2.2 + (dist - 7.6) * 0.2, dist);
    camera.lookAt(0, 1.45, 0);
    camera.updateProjectionMatrix();
    invalidate();
  }, [camera, size.width, size.height, invalidate]);
  return null;
}

export default function PodiumScene({ entries, level, paused, intro, hovered, onHover, onFail }: PodiumSceneProps) {
  const palette = usePixelPalette();
  const light = palette === PALETTE_JOUR;
  const animate = level === 'full';
  // Narrow frame (phone): 3 px pixels, so that the digits on the plates stay readable.
  const narrow = useMediaQuery('(max-width: 640px)');
  return (
    <PixelCanvas
      pixelSize={narrow ? 3 : 4}
      palette={palette}
      dither={0}
      camera={{ position: [0, 2.2, 7.6], fov: 36 }}
      // While paused (off screen, hidden tab), only the current frame remains: nothing is recomputed.
      frameloop={paused || !animate ? 'demand' : 'always'}
      style={{ width: '100%', height: '100%' }}
      onPointerMissed={() => onHover(null)}
      onContextLost={onFail}
    >
      <color attach="background" args={[light ? C.bois5 : C.bois1]} />
      <ambientLight intensity={light ? 1.3 : 1.0} color={light ? '#fff4e0' : '#ffe6c4'} />
      <directionalLight position={[3, 6, 6]} intensity={light ? 2.2 : 2.1} color={light ? '#ffffff' : '#ffe2b0'} />
      <Rig />
      <Tavern light={light} animate={animate} />
      {SLOTS.map((_, i) => (
        <Step
          key={i}
          rank={i}
          filled={i < entries.length}
          light={light}
          animate={animate}
          intro={intro}
          hovered={hovered === i}
          onHover={onHover}
        />
      ))}
    </PixelCanvas>
  );
}
