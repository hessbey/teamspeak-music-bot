// Inset window holding a small pixelated 3D scene (tavern barrel or chest).
// The scene is only loaded in the browser. If WebGL is unavailable (or if the browser takes its
// context away along the way), a static pixel drawing takes its place: the page stays complete.

import dynamic from 'next/dynamic';
import { Component, useState, type ReactNode } from 'react';

import { useWebgl } from '@/components/three/webgl';
import styles from './Tavern.module.css';
import type { TavernKind } from './TavernScene';

const TavernScene = dynamic(() => import('./TavernScene'), { ssr: false, loading: () => null });

class Fallback extends Component<{ children: ReactNode; fallback: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    /* 3D rendering impossible (WebGL unavailable): the static drawing is enough. */
  }
  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}

export default function Tavern({ kind, animated, className }: { kind: TavernKind; animated: boolean; className?: string }) {
  // Decided after mount: the server render and the first browser render stay identical.
  const webgl = useWebgl();
  const [lost, setLost] = useState(false);
  const can3d = lost ? false : webgl;
  const still = <span className={`${styles.still} ${kind === 'coffre' ? styles.stillCoffre : styles.stillTonneau}`} />;
  return (
    <div className={`${styles.window} ${className ?? ''}`} aria-hidden="true">
      {can3d === null ? null : can3d ? (
        <Fallback fallback={still}>
          <TavernScene kind={kind} animated={animated} className={styles.scene} onFail={() => setLost(true)} />
        </Fallback>
      ) : (
        still
      )}
    </div>
  );
}
