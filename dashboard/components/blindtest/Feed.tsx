// Game feed: latest events (sign-ups, finds, skipped round…), most recent first. Announced
// politely to screen readers.
import { memo } from 'react';

import { fmtDate, useLang, useT, type Lang } from '@/lib/i18n';
import type { BlindFeedItem } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';

const SHOWN = 12;
/** "9:05:07 AM" (en), "09:05:07" (fr). */
const TIME: Record<Lang, Intl.DateTimeFormatOptions> = {
  en: { hour: 'numeric', minute: '2-digit', second: '2-digit' },
  fr: { hour: '2-digit', minute: '2-digit', second: '2-digit' },
};

function Feed({ items }: { items: BlindFeedItem[] }) {
  const { lang } = useLang();
  const t = useT(messages).feed;
  const rows = items.slice(-SHOWN).reverse();
  return (
    <section className={`card ${styles.feed}`} aria-labelledby="bt-feed-t">
      <h2 className="card-title" id="bt-feed-t">
        {t.title}
      </h2>
      <ol className={styles.feedList} aria-live="polite" aria-relevant="additions">
        {rows.length === 0 && <li className="empty">{t.empty}</li>}
        {rows.map((f, i) => (
          <li key={`${f.t}-${f.text}`} className={`${styles.feedItem} ${i === 0 ? styles.feedNew : ''}`}>
            <time className={styles.feedTime} dateTime={new Date(f.t).toISOString()}>
              {fmtDate(lang, f.t / 1000, TIME[lang])}
            </time>
            <span>{f.text}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export default memo(Feed);
