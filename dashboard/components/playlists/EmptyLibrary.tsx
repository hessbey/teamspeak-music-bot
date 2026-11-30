// Empty library: a tavern chest (pixelated 3D) opens and shows that there is nothing inside yet.

import { IconPlus } from './Icons';
import styles from './EmptyLibrary.module.css';
import SourceCrest, { sourceLabel } from './SourceCrest';
import Tavern from './Tavern';

/** `denied`: why importing is refused (button disabled), or null. */
export default function EmptyLibrary({ animated, onStart, denied = null }: { animated: boolean; onStart: () => void; denied?: string | null }) {
  return (
    <div className={`card ${styles.wrap}`}>
      <Tavern kind="coffre" animated={animated} className={styles.scene} />
      <h3 className={styles.title}>Le coffre à chansons est encore vide</h3>
      <p className={styles.text}>
        Colle le lien d&apos;une playlist ou d&apos;un album&nbsp;: le barde en recopie tous les titres, prêts à être joués d&apos;un
        geste.
      </p>
      <ul className={styles.sources} aria-label="Sources acceptées">
        {['youtube', 'spotify', 'apple', 'soundcloud'].map((s) => (
          <li key={s}>
            <SourceCrest source={s} title={sourceLabel(s)} />
          </li>
        ))}
      </ul>
      <button type="button" className="btn btn--primary" onClick={onStart} disabled={!!denied} title={denied ?? undefined}>
        <IconPlus /> Importer une playlist
      </button>
    </div>
  );
}
