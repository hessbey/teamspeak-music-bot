// Background scene of the dashboard: a medieval pixel-art landscape, in real 3D rendered at low
// resolution (PixelCanvas) — hills, castle, windmill, half-timbered village and its tavern,
// clouds, the sun by day (light theme), the moon and stars at night (dark theme). It lives with
// the music: notes fly out of the tavern during playback, and each new track starts a
// celebration (waving pennants, small fireworks).
//
// - Always behind the content (fixed position) and without interaction (pointer-events: none).
// - Animation level: only the dashboard setting (motion, "full" by default).
//   "full": everything moves; "reduced": the 3D stays, fewer and slower moving elements;
//   "off": static scenery drawn in CSS (SVG images), without WebGL.
// - The same static scenery is used while the 3D loads and if WebGL is missing or crashes.
// - The top and centre stay calm: the pages (opaque cards) sit on top.

import dynamic from 'next/dynamic';
import { Component, memo, useCallback, useEffect, useState, type CSSProperties, type ReactNode } from 'react';

import type { MotionLevel } from '@/lib/bot';
import styles from './Scene.module.css';
import { webglAvailable } from './webgl';

export interface SceneProps {
  /** "login": sign-in screen; "app": page background. */
  variant: 'login' | 'app';
  motion: MotionLevel;
  /** A track is playing (not paused). */
  playing: boolean;
  paused: boolean;
  /** Changes with each new track (to trigger an animation). */
  trackKey: string | null;
  /** Christmas theme: snowy scenery (3D and static scenery). */
  noel?: boolean;
}

// Three.js is only downloaded if the 3D is shown.
const World = dynamic(() => import('./World'), { ssr: false, loading: () => null });

type StillNoel = typeof import('./stillNoel').STILL_NOEL;

/** Images of the snowy static scenery: module downloaded only when the Christmas theme is on. */
function useStillNoel(noel: boolean): StillNoel | null {
  const [imgs, setImgs] = useState<StillNoel | null>(null);
  useEffect(() => {
    if (!noel || imgs) return;
    let live = true;
    import('./stillNoel').then((m) => live && setImgs(m.STILL_NOEL)).catch(() => {});
    return () => {
      live = false;
    };
  }, [noel, imgs]);
  return imgs;
}

/** System light (day) or dark (night) theme, followed live. */
function useLightTheme(): boolean {
  const [light, setLight] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: light)');
    if (!mq) return;
    const on = () => setLight(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return light;
}

/** If the WebGL canvas crashes, the static scenery is kept instead of breaking the page. */
class Guard extends Component<{ onError: () => void; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    this.props.onError();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

const SceneInner = memo(function SceneInner({ variant, motion, playing, paused, trackKey, noel = false }: SceneProps) {
  const light = useLightTheme();
  const stillNoel = useStillNoel(noel);
  const [gl, setGl] = useState<'unknown' | 'yes' | 'no'>('unknown');
  const [ready, setReady] = useState(false);

  useEffect(() => {
    setGl(webglAvailable() ? 'yes' : 'no');
  }, []);

  const webgl = gl === 'yes' && motion !== 'off';
  // New canvas (theme changed, 3D turned off then on again): the static scenery takes over meanwhile.
  useEffect(() => setReady(false), [light, webgl]);

  const fail = useCallback(() => {
    setGl('no');
    setReady(false);
  }, []);
  const onReady = useCallback(() => setReady(true), []);
  const state = playing ? 'playing' : paused ? 'paused' : 'idle';

  return (
    <div
      className={styles.root}
      aria-hidden="true"
      data-scene=""
      data-variant={variant}
      data-state={state}
      data-motion={motion}
      data-mode={webgl ? '3d' : 'fixe'}
      data-ready={webgl && ready ? 'true' : 'false'}
    >
      {/* Christmas theme: same layers, snowy images (--img-* variables). */}
      <div className={styles.still} style={noel && stillNoel ? (stillNoel[light ? 'jour' : 'nuit'] as CSSProperties) : undefined}>
        <div className={styles.stars} />
        <div className={styles.orb} />
        <div className={styles.clouds} />
        <div className={styles.hills} />
        <div className={styles.mill} />
        <div className={styles.castle} />
        <div className={styles.village} />
      </div>
      {webgl && (
        <div className={`${styles.canvas} ${ready ? styles.ready : ''}`}>
          <Guard onError={fail}>
            <World
              variant={variant}
              pace={motion === 'full' ? 'full' : 'reduced'}
              light={light}
              noel={noel}
              playing={playing}
              trackKey={trackKey}
              onReady={onReady}
              onFail={fail}
            />
          </Guard>
        </div>
      )}
    </div>
  );
});

export default function Scene(props: SceneProps) {
  return <SceneInner {...props} />;
}
