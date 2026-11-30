// WebGL world of the scenery: pixelated canvas (PixelCanvas, day or night palette), director that
// advances time and the camera, and assembly of the landscape. Loaded on demand by Scene.tsx.

import { useFrame, useThree } from '@react-three/fiber';
import { useEffect, useMemo, useRef, useState } from 'react';
import * as THREE from 'three';

import { PALETTE_JOUR, PALETTE_NUIT, PixelCanvas, REDUCED_FPS, useFixedRate } from '@/components/fx/pixel';
import { MAX_DT, WorldContext, useOwned, type Pace, type Sim, type WorldCtx } from './context';
import { refreshProbes } from './free';
import { CAM, FOV, TARGET, computeLayout } from './layout';
import { DAY, NIGHT, hiver } from './palette';
import Castle, { KEEP_TOP } from './parts/Castle';
import Fireworks from './parts/Fireworks';
import Landscape from './parts/Landscape';
import Meadow from './parts/Meadow';
import Notes, { type NoteOrigin } from './parts/Notes';
import Sky from './parts/Sky';
import Village, { NOTES_AT } from './parts/Village';
import Windmill from './parts/Windmill';

export interface WorldProps {
  variant: 'login' | 'app';
  pace: Pace;
  light: boolean;
  /** Christmas theme: snowy landscape. */
  noel: boolean;
  playing: boolean;
  trackKey: string | null;
  onReady: () => void;
  onFail: () => void;
}

/** A new track right after the page opens is not a celebration (incoming state). */
const QUIET_START = 1.5;

/** Size of a rendered pixel: 4 CSS px (like the frames of the art style), 3 on a narrow screen. */
function usePixelSize(): number {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia?.('(max-width: 699px)');
    if (!mq) return;
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return narrow ? 3 : 4;
}

function Stage({ variant, pace, light, noel, playing, trackKey, onReady }: WorldProps) {
  const size = useThree((s) => s.size);
  const camera = useThree((s) => s.camera);

  const theme = useMemo(() => (noel ? hiver(light ? DAY : NIGHT) : light ? DAY : NIGHT), [light, noel]);
  const layout = useMemo(
    () => computeLayout(size.width, size.height, variant),
    [size.width, size.height, variant],
  );
  const solid = useOwned(() => new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide }), []);
  const sim = useRef<Sim>({ t: 0, dt: 0, speed: 1, playing, party: Infinity, partyId: 0 }).current;
  const live = useRef({ playing, pace });
  live.current = { playing, pace };

  // New track: small celebration (pennants, fireworks). Not on first render.
  const lastKey = useRef(trackKey);
  const born = useRef(0);
  useEffect(() => {
    born.current = performance.now();
  }, []);
  useEffect(() => {
    if (trackKey && trackKey !== lastKey.current && performance.now() - born.current > QUIET_START * 1000) {
      sim.party = 0;
      sim.partyId += 1;
    }
    lastKey.current = trackKey;
  }, [trackKey, sim]);

  // Reduced animations: on-demand rendering, at a fixed rate.
  useFixedRate(pace === 'full' ? null : REDUCED_FPS);

  // Director: scene time, music state, slight camera sway (parallax).
  const frames = useRef(0);
  const lookY = layout.lookY;
  useFrame((_, delta) => {
    const { playing: p, pace: pc } = live.current;
    const dt = Math.min(Math.max(delta, 0), MAX_DT);
    sim.speed = pc === 'full' ? 1 : 0.45;
    sim.dt = dt * sim.speed;
    sim.t += sim.dt;
    sim.party += dt;
    sim.playing = p;
    const sway = pc === 'full' ? Math.sin(sim.t * 0.05) : 0;
    camera.position.set(CAM.x + sway * 1.1, CAM.y + (pc === 'full' ? Math.sin(sim.t * 0.037) * 0.15 : 0), CAM.z);
    camera.lookAt(TARGET.x + sway * 0.5, lookY, TARGET.z);
    if (frames.current < 3 && ++frames.current === 3) onReady();
    // Probe memory (what is in front of the scene): a few answers re-checked per frame.
    refreshProbes();
  }, -2);

  // Take-off points of the notes: the tavern, and the keep (size compensated for distance).
  const origins = useMemo<NoteOrigin[]>(() => {
    const at = (a: { x: number; z: number; s: number }, p: readonly number[]): NoteOrigin => {
      const z = a.z + p[2] * a.s;
      return { x: a.x + p[0] * a.s, y: p[1] * a.s, z, k: Math.max(0.75, (CAM.z - z) / CAM.z) };
    };
    return [at(layout.village, NOTES_AT), at(layout.castle, KEEP_TOP)];
  }, [layout]);

  const ctx = useMemo<WorldCtx>(() => ({ theme, pace, layout, sim, solid }), [theme, pace, layout, sim, solid]);

  return (
    <WorldContext.Provider value={ctx}>
      <Sky />
      <Landscape />
      <Windmill />
      <Castle />
      <Village />
      <Meadow />
      <Notes origins={origins} />
      <Fireworks />
    </WorldContext.Provider>
  );
}

export default function World(props: WorldProps) {
  const pixelSize = usePixelSize();
  return (
    <PixelCanvas
      // Theme change: new canvas (the old one is fully released by @react-three/fiber).
      key={props.light ? 'jour' : 'nuit'}
      pixelSize={pixelSize}
      palette={props.light ? PALETTE_JOUR : PALETTE_NUIT}
      dither={0}
      camera={{ fov: FOV, near: 1, far: 400, position: [CAM.x, CAM.y, CAM.z] }}
      frameloop={props.pace === 'full' ? 'always' : 'demand'}
      gl={{ alpha: true, powerPreference: 'default' }}
      // WebGL context lost (driver reset, too many contexts…): back to the static scenery.
      onContextLost={props.onFail}
      style={{ position: 'absolute', inset: 0 }}
    >
      <Stage {...props} />
    </PixelCanvas>
  );
}
