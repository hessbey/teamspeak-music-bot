import { memo, useState, type CSSProperties } from 'react';

import { safeHref } from '@/lib/api';
import { fmtNumber, useLang, useT } from '@/lib/i18n';
import ChartCard, { PeriodEmpty } from './ChartCard';
import { fmtListen, fmtPct, pct } from './compute';
import { ordinal } from './locale';
import { messages } from './messages';
import styles from './Stats.module.css';

export interface RankItem {
  key: string;
  name: string;
  link?: string | null;
  plays: number;
  secs: number;
}

interface Props {
  title: string;
  sub?: string;
  items: RankItem[];
  /** Total plays for the period (for the shares). */
  total: number;
  animated: boolean;
  className?: string;
  /** Rank highlighted from outside (podium hover). */
  highlight?: number | null;
  onHighlight?: (i: number | null) => void;
  limit?: number;
}

const MEDAL = [styles.medal1, styles.medal2, styles.medal3];

/** Track leaderboard: rank, name, block bar, plays and listening time. */
function RankedBars({ title, sub, items, total, animated, className, highlight, onHighlight, limit = 10 }: Props) {
  const [all, setAll] = useState(false);
  const { lang } = useLang();
  const msgs = useT(messages);
  const t = msgs.common;
  const shown = all ? items : items.slice(0, limit);
  const max = Math.max(1, ...items.map((i) => i.plays));

  const show = (i: number) => () => onHighlight?.(i);
  const hide = () => onHighlight?.(null);

  const table = (
    <div className={styles.tableScroll} tabIndex={0} role="region" aria-label={t.tableOf(title.toLowerCase())}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col" className={`${styles.num} ${styles.wideOnly}`}>
              {t.rank}
            </th>
            <th scope="col" className={styles.nameCol}>
              {t.track}
            </th>
            <th scope="col" className={styles.num}>
              {t.plays}
            </th>
            <th scope="col" className={`${styles.num} ${styles.wideOnly}`}>
              {t.share}
            </th>
            <th scope="col" className={styles.num}>
              {t.listening}
            </th>
          </tr>
        </thead>
        <tbody>
          {items.map((it, i) => (
            <tr key={it.key}>
              <td className={`${styles.num} ${styles.wideOnly}`}>{i + 1}</td>
              <td className={styles.nameCol}>{it.name}</td>
              <td className={styles.num}>{fmtNumber(lang, it.plays)}</td>
              <td className={`${styles.num} ${styles.wideOnly}`}>{fmtPct(lang, pct(it.plays, total))}</td>
              <td className={styles.num}>{fmtListen(lang, it.secs)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );

  return (
    <ChartCard title={title} sub={sub} className={className} table={table} empty={items.length === 0 ? <PeriodEmpty /> : undefined}>
      <ol className={styles.rankList} aria-label={title}>
        {shown.map((it, i) => {
          const href = safeHref(it.link);
          return (
            <li
              key={it.key}
              className={`${styles.rankRow} ${highlight === i ? styles.rankRowActive : ''} ${styles.rise}`}
              style={animated ? { animationDelay: `${80 + i * 40}ms` } : undefined}
              onPointerEnter={show(i)}
              onPointerLeave={hide}
              onFocus={show(i)}
              onBlur={hide}
            >
              <span className={`${styles.rankNum} ${MEDAL[i] ?? ''}`} aria-hidden="true">
                {i + 1}
              </span>
              <div className={styles.rankMain}>
                <div className={styles.nameLine}>
                  <span className="visually-hidden">{t.rankPrefix(ordinal(lang, i + 1))}</span>
                  {href ? (
                    <a className={styles.rankName} href={href} target="_blank" rel="noopener noreferrer" title={it.name}>
                      {it.name}
                    </a>
                  ) : (
                    <span className={styles.rankName} title={it.name}>
                      {it.name}
                    </span>
                  )}
                  <span className={styles.rankTime}>
                    {fmtListen(lang, it.secs)}
                    <span className="visually-hidden">{msgs.ranked.hiddenTime(fmtPct(lang, pct(it.plays, total)))}</span>
                  </span>
                </div>
                <div className={styles.barLine}>
                  <span className={styles.bar} aria-hidden="true">
                    <span
                      className={styles.barFill}
                      style={{ '--ratio': (it.plays / max).toFixed(4), animationDelay: `${120 + i * 40}ms` } as CSSProperties}
                    />
                  </span>
                  <span className={styles.barValue}>
                    {fmtNumber(lang, it.plays)}
                    <span className="visually-hidden"> {msgs.ranked.playsWord(it.plays)}</span>
                  </span>
                </div>
              </div>
            </li>
          );
        })}
      </ol>
      {items.length > limit && (
        <button type="button" className={`btn btn--ghost btn--small ${styles.more}`} onClick={() => setAll((v) => !v)} aria-expanded={all}>
          {all ? t.showLess : t.showAll(items.length)}
        </button>
      )}
    </ChartCard>
  );
}

export default memo(RankedBars);
