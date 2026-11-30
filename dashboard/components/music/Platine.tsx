// Turntable of the "En cours" card: pixelated 3D scene (full or reduced animations), or 2D pixel
// drawing (animations off, WebGL unavailable or lost). Without a track, the platter is bare.
// During playback, with full animations, a few pixel notes escape from the record.
import dynamic from 'next/dynamic';
import { Component, useState, type ReactNode } from 'react';

import { useWebgl } from '@/components/three/webgl';
import { useBot } from '@/lib/bot';
import { Icon } from './icons';
import { useMotionPrefs } from './motion';
import styles from './Platine.module.css';
import PlatineDessin from './PlatineDessin';

/** Keeps the 2D drawing if the 3D scene cannot be displayed. */
class Repli extends Component<{ fallback: ReactNode; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}

/** While the 3D scene is loading: an hourglass in place of the turntable (the 2D drawing, seen
 *  from above, would make a visible angle jump when the perspective scene replaces it). */
function Chargement() {
  return (
    <div className={styles.chargement}>
      <Icon name="sablier" size="l" className={styles.sablier} />
    </div>
  );
}

interface Props {
  playing: boolean;
  /** Identifier of the current track (null: no track, bare platter). */
  trackKey: string | null;
}

const PlatineScene = dynamic(() => import('./PlatineScene'), { ssr: false, loading: Chargement });

export default function Platine({ playing, trackKey }: Props) {
  const { rich, still } = useMotionPrefs();
  const { noel } = useBot();
  // WebGL is tested before mounting the scene: without it, straight to the 2D drawing, no doomed attempt.
  const webgl = useWebgl(!still);
  // WebGL context taken away by the browser along the way: the 2D drawing takes over.
  const [lost, setLost] = useState(false);
  const disc = trackKey !== null;
  const flat = <PlatineDessin playing={playing} disc={disc} noel={noel} />;
  return (
    <div className={styles.stage} aria-hidden="true">
      <div className={styles.view}>
        {still || webgl === false || lost ? (
          flat
        ) : webgl === null ? (
          <Chargement />
        ) : (
          <Repli fallback={flat}>
            <PlatineScene playing={playing} rich={rich} trackKey={trackKey} noel={noel} onFail={() => setLost(true)} />
          </Repli>
        )}
      </div>
      {rich && playing && (
        <div className={styles.notes}>
          <Icon name="note" className={styles.n1} />
          <Icon name="note" size="s" className={styles.n2} />
          <Icon name="note" className={styles.n3} />
        </div>
      )}
    </div>
  );
}
