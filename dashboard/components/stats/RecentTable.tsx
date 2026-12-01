import { memo, useState } from 'react';

import { safeHref } from '@/lib/api';
import { fmtDuration } from '@/lib/format';
import { useLang, useT, type Lang } from '@/lib/i18n';
import type { StatsView } from '@/lib/types';
import { dayAt, shownName } from './locale';
import { messages } from './messages';
import { sourceDef } from './sources';
import styles from './Stats.module.css';

/** Outcome of a play: colour and pixel icon (never the colour alone); the label is translated. */
const END: Record<string, { key: 'fini' | 'passe' | 'arret' | 'echec'; cls: string; icon: string }> = {
  fini: { key: 'fini', cls: styles.stGood, icon: 'coche' },
  passe: { key: 'passe', cls: styles.stWarn, icon: 'suivant' },
  arret: { key: 'arret', cls: styles.stSerious, icon: 'pause' },
  echec: { key: 'echec', cls: styles.stBad, icon: 'croix' },
};

/** Unknown outcome (future server value): neutral label and icon. */
const UNKNOWN = { key: null, cls: styles.stNeutral, icon: 'rond' };

function relative(lang: Lang, t: number, now: number): string {
  const r = messages[lang].recent;
  const d = Math.max(0, now - t);
  if (d < 60) return r.justNow;
  if (d < 3600) return r.minutesAgo(Math.floor(d / 60));
  if (d < 86_400) return r.hoursAgo(Math.floor(d / 3600));
  return dayAt(lang, new Date(t * 1000));
}

const FIRST = 10;

/** Log of the latest plays (all periods). */
function RecentTable({ view }: { view: StatsView }) {
  // Server clock, like r.t: the browser's may be off.
  const now = view.now;
  const [all, setAll] = useState(false);
  const { lang } = useLang();
  const msgs = useT(messages);
  const t = msgs.recent;
  const rows = all ? view.recent : view.recent.slice(0, FIRST);
  return (
    <>
      <div className={`${styles.tableFlow} ${styles.recentFlow}`}>
        <table className={`${styles.table} ${styles.recent}`}>
          <caption className="visually-hidden">{t.caption(rows.length)}</caption>
          <thead>
            <tr>
              <th scope="col">{msgs.common.track}</th>
              <th scope="col">{t.when}</th>
              <th scope="col">{t.requestedBy}</th>
              <th scope="col">{msgs.common.source}</th>
              <th scope="col" className={styles.num}>
                {t.duration}
              </th>
              <th scope="col">{t.outcome}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const href = safeHref(r.link);
              const src = sourceDef(lang, r.src);
              const end = END[r.end] ?? UNKNOWN;
              return (
                <tr key={`${r.t}-${i}`}>
                  <td className={styles.recentTitle} title={r.title}>
                    {href ? (
                      <a href={href} target="_blank" rel="noopener noreferrer">
                        {r.title}
                      </a>
                    ) : (
                      r.title
                    )}
                  </td>
                  <td className={styles.when}>
                    <time dateTime={new Date(r.t * 1000).toISOString()} title={dayAt(lang, new Date(r.t * 1000))}>
                      {relative(lang, r.t, now)}
                    </time>
                  </td>
                  <td className={styles.cellBy}>
                    <span className={styles.srcTag}>
                      <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
                      {shownName(lang, r.by)}
                    </span>
                  </td>
                  <td className={styles.cellSrc}>
                    <span className={styles.srcTag}>
                      <span className={styles.srcDot} style={{ background: src.color }} aria-hidden="true" />
                      {src.label}
                    </span>
                  </td>
                  <td className={`${styles.num} ${styles.cellSecs}`}>{r.secs ? fmtDuration(r.secs) : '—'}</td>
                  <td className={styles.cellEnd}>
                    <span className={`${styles.status} ${end.cls}`}>
                      <span className={`px-icon px-icon--${end.icon} px-icon--s`} aria-hidden="true" />
                      {end.key ? t.end[end.key] : t.unknown}
                    </span>
                    {r.end === 'passe' && r.skipped_by && <span className={styles.skipper}>{t.skippedBy(shownName(lang, r.skipped_by))}</span>}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {view.recent.length > FIRST && (
        <button type="button" className={`btn btn--ghost btn--small ${styles.more}`} onClick={() => setAll((v) => !v)} aria-expanded={all}>
          {all ? msgs.common.showLess : msgs.common.showAll(view.recent.length)}
        </button>
      )}
    </>
  );
}

export default memo(RecentTable);
