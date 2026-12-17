import Link from 'next/link';
import { memo, useState } from 'react';

import { fmtNumber, useLang, useT } from '@/lib/i18n';
import type { StatsView } from '@/lib/types';
import { fmtListen } from './compute';
import { shownName } from './locale';
import { messages } from './messages';
import styles from './Stats.module.css';

const columns = ['watched_secs', 'watched', 'started', 'started_secs'] as const;
type Metric = (typeof columns)[number];

function VideoStats({ video }: { video: StatsView['video'] }) {
  const { lang } = useLang();
  const t = useT(messages).video;
  const [metric, setMetric] = useState<Metric>('watched_secs');
  const duration = (secs: number) => fmtListen(lang, secs);
  const number = (n: number) => fmtNumber(lang, n);
  const breakdown = (values: Record<string, number>, format: (n: number) => string) =>
    Object.entries(values).map(([name, count]) => `${name} · ${format(count)}`).join(' / ');
  if (!video.streams) return (
    <section className={`card ${styles.emptyCard}`}>
      <h2 className={styles.emptyTitle}>{t.empty}</h2>
      <p className={styles.emptyText}>{t.note}</p>
      <Link href="/video" className="btn btn--primary">{t.action}</Link>
    </section>
  );

  const sorted = [...video.users].sort((a, b) => b[metric] - a[metric]);
  const tiles = [
    [t.streams, number(video.streams), breakdown(video.platforms, number)],
    [t.started_secs, duration(video.stream_secs)],
    [t.viewers, number(video.viewers)],
    [t.total, duration(video.watched_secs)],
  ];
  return (
    <>
      <div className={styles.videoTiles}>
        {tiles.map(([label, value, detail]) => (
          <div key={label} className={`card ${styles.tile}`}>
            <span className={styles.tileLabel}>{label}</span>
            <span className={styles.tileValue}>{value}</span>
            {detail && <span className={styles.tileSub}>{detail}</span>}
          </div>
        ))}
      </div>
      {video.skipped_segments > 0 && <div className={`card ${styles.chartCard}`}>
        <h2 className="card-title">SponsorBlock</h2>
        <p className={styles.cardSub}>{t.skipped} · {number(video.skipped_segments)} &nbsp; {t.saved} · {new Intl.NumberFormat(lang, { maximumFractionDigits: 2 }).format(video.skipped_ms / 1000)} s</p>
      </div>}
      <section className={`card ${styles.chartCard}`} aria-labelledby="video-members">
        <h2 className="card-title" id="video-members">{t.people}</h2>
        <p className={styles.cardSub}>{t.note}</p>
        <div className={styles.tableScroll} role="region" tabIndex={0} aria-labelledby="video-members">
          <table className={styles.table}>
            <thead>
              <tr>
                <th scope="col">{t.member}</th>
                {columns.map((key) => (
                  <th key={key} scope="col" className={styles.num} aria-sort={metric === key ? 'descending' : undefined}>
                    <button type="button" className={styles.sortVideo} onClick={() => setMetric(key)}>
                      {t[key]}{metric === key && <span aria-hidden="true"> ↓</span>}
                    </button>
                  </th>
                ))}
                <th scope="col">{t.breakdown}</th>
              </tr>
            </thead>
            <tbody>
              {sorted.map((user) => (
                <tr key={user.id}>
                  <th scope="row">{shownName(lang, user.name)}</th>
                  {columns.map((key) => (
                    <td key={key} className={styles.num}>{key.endsWith('_secs') ? duration(user[key]) : number(user[key])}</td>
                  ))}
                  <td>{breakdown(user.platform_secs, duration) || '—'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {video.users_truncated && <p className={styles.capNote}>{t.cut}</p>}
      </section>
    </>
  );
}

export default memo(VideoStats);
