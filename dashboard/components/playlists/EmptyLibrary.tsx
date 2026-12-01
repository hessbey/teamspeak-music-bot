// Empty library: a tavern chest (pixelated 3D) opens and shows that there is nothing inside yet.

import { useLang } from '@/lib/i18n';
import { IconPlus } from './Icons';
import styles from './EmptyLibrary.module.css';
import { messages } from './messages';
import SourceCrest, { sourceName } from './SourceCrest';
import Tavern from './Tavern';

/** `denied`: why importing is refused (button disabled), or null. */
export default function EmptyLibrary({ animated, onStart, denied = null }: { animated: boolean; onStart: () => void; denied?: string | null }) {
  const { lang } = useLang();
  const t = messages[lang].empty;
  return (
    <div className={`card ${styles.wrap}`}>
      <Tavern kind="coffre" animated={animated} className={styles.scene} />
      <h3 className={styles.title}>{t.title}</h3>
      <p className={styles.text}>{t.text}</p>
      <ul className={styles.sources} aria-label={t.sources}>
        {['youtube', 'spotify', 'apple', 'soundcloud'].map((s) => (
          <li key={s}>
            <SourceCrest source={s} title={sourceName(lang, s)} />
          </li>
        ))}
      </ul>
      <button type="button" className="btn btn--primary" onClick={onStart} disabled={!!denied} title={denied ?? undefined}>
        <IconPlus /> {t.import}
      </button>
    </div>
  );
}
