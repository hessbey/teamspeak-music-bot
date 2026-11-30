// Game feed: latest events (sign-ups, finds, skipped round…), most recent first. Announced
// politely to screen readers.
import { memo } from 'react';

import type { BlindFeedItem } from '@/lib/types';
import styles from './BlindTest.module.css';

const SHOWN = 12;
const timeFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit', second: '2-digit' });

function Feed({ items }: { items: BlindFeedItem[] }) {
  const rows = items.slice(-SHOWN).reverse();
  return (
    <section className={`card ${styles.feed}`} aria-labelledby="bt-feed-t">
      <h2 className="card-title" id="bt-feed-t">
        Chronique
      </h2>
      <ol className={styles.feedList} aria-live="polite" aria-relevant="additions">
        {rows.length === 0 && <li className="empty">Rien pour l’instant.</li>}
        {rows.map((f, i) => (
          <li key={`${f.t}-${f.text}`} className={`${styles.feedItem} ${i === 0 ? styles.feedNew : ''}`}>
            <time className={styles.feedTime} dateTime={new Date(f.t).toISOString()}>
              {timeFmt.format(new Date(f.t))}
            </time>
            <span>{f.text}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export default memo(Feed);
