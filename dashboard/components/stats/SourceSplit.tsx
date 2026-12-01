import { memo, useCallback, useState, type KeyboardEvent } from 'react';

import { fmtNumber, useLang, useT } from '@/lib/i18n';
import ChartCard, { PeriodEmpty, Tip } from './ChartCard';
import { fmtListen, fmtPct, nb, pct } from './compute';
import { blurClose, leaveHandler, markHandlers, useTapAway, useWidth } from './hooks';
import { messages } from './messages';
import { sourceShares, type SourceDef } from './sources';
import styles from './Stats.module.css';

interface Props {
  sources: { name: string; plays: number; secs: number }[];
  animated: boolean;
  className?: string;
}

/** Breakdown by source: one bar in crisp slices (a single whole) + legend with numbers. */
function SourceSplit({ sources, animated, className }: Props) {
  const { lang } = useLang();
  const msgs = useT(messages);
  const t = msgs.sources;
  const c = msgs.common;
  const shares = sourceShares(lang, sources);
  const total = shares.reduce((a, s) => a + s.plays, 0);
  const share = (plays: number) => fmtPct(lang, pct(plays, total));
  const [ref, width, node] = useWidth<HTMLDivElement>();
  const [active, setActive] = useState<SourceDef['key'] | null>(null);
  const close = useCallback(() => setActive(null), []);
  useTapAway(node, active !== null, close);

  const gaps = Math.max(0, shares.length - 1) * 2;
  const segW = (p: number) => ((width - gaps) * p) / 100;
  // Position of the centre of each segment, for the tooltip.
  let acc = 0;
  const centers = shares.map((s) => {
    const w = segW(pct(s.plays, total));
    const c = acc + w / 2;
    acc += w + 2;
    return c;
  });

  const idx = shares.findIndex((s) => s.key === active);
  const act = idx >= 0 ? shares[idx] : null;
  const lead = shares.reduce<(typeof shares)[number] | null>((a, s) => (!a || s.plays > a.plays ? s : a), null);

  const move = (e: KeyboardEvent) => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End', 'Escape'].includes(e.key) || !shares.length) return;
    e.preventDefault();
    if (e.key === 'Escape') return setActive(null);
    let i: number;
    if (e.key === 'Home') i = 0;
    else if (e.key === 'End') i = shares.length - 1;
    else if (idx < 0) i = 0;
    else i = Math.max(0, Math.min(shares.length - 1, idx + (e.key === 'ArrowLeft' ? -1 : 1)));
    setActive(shares[i].key);
  };

  const table = (
    <table className={styles.table}>
      <thead>
        <tr>
          <th scope="col">{c.source}</th>
          <th scope="col" className={styles.num}>
            {c.plays}
          </th>
          <th scope="col" className={styles.num}>
            {c.share}
          </th>
          <th scope="col" className={styles.num}>
            {c.listening}
          </th>
        </tr>
      </thead>
      <tbody>
        {shares.map((s) => (
          <tr key={s.key}>
            <td>{s.label}</td>
            <td className={styles.num}>{fmtNumber(lang, s.plays)}</td>
            <td className={styles.num}>{share(s.plays)}</td>
            <td className={styles.num}>{fmtListen(lang, s.secs)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );

  return (
    <ChartCard
      title={t.title}
      sub={lead ? nb(t.lead(lead.label, share(lead.plays))) : undefined}
      className={className}
      table={table}
      empty={total === 0 ? <PeriodEmpty /> : undefined}
    >
      <div ref={ref} className={styles.heatWrap} onPointerLeave={leaveHandler(setActive)}>
        <div
          className={styles.segBar}
          role="img"
          tabIndex={0}
          aria-label={t.bar(shares.map((s) => `${s.label} ${share(s.plays)}`).join(', '))}
          onKeyDown={move}
          onBlur={blurClose(close)}
        >
          {width > 0 &&
            shares.map((s, i) => {
              const p = pct(s.plays, total);
              const label = fmtPct(lang, p);
              const fits = segW(p) >= label.length * 8 + 16;
              return (
                <span
                  key={s.key}
                  className={`${styles.seg} ${active === s.key ? styles.segActive : ''}`}
                  style={{
                    flex: `${p} 1 0`,
                    padding: fits ? '0 8px 4px' : 0,
                    background: s.color,
                    color: s.ink,
                    animationDelay: animated ? `${120 + i * 80}ms` : undefined,
                  }}
                  {...markHandlers(s.key, setActive)}
                >
                  {fits ? label : ''}
                </span>
              );
            })}
        </div>
        {act && (
          <Tip x={centers[idx]} y={34} width={width} below>
            <span className={styles.tipValue}>{nb(c.playCount(act.plays))}</span>
            <span className={styles.tipRow}>
              <span className={styles.tipKey} style={{ background: act.color }} />
              <span className={styles.tipLabel}>
                {act.label} · {share(act.plays)}
              </span>
            </span>
            <span className={styles.tipLabel}>{c.ofListening(fmtListen(lang, act.secs))}</span>
          </Tip>
        )}
        <div className="visually-hidden" aria-live="polite">
          {act ? t.live(act.label, act.plays, share(act.plays), fmtListen(lang, act.secs)) : ''}
        </div>
        <ul className={styles.legend}>
          {shares.map((s) => (
            <li
              key={s.key}
              className={`${styles.legendRow} ${active === s.key ? styles.legendRowActive : ''}`}
              {...markHandlers(s.key, setActive)}
            >
              <span className={styles.swatch} style={{ background: s.color }} aria-hidden="true" />
              <span className={styles.legendName}>{s.label}</span>
              <span className={styles.legendNum}>
                {fmtNumber(lang, s.plays)}
                <span className="visually-hidden">{t.playsHidden}</span>
              </span>
              <span className={styles.legendTime}>{fmtListen(lang, s.secs)}</span>
            </li>
          ))}
        </ul>
      </div>
    </ChartCard>
  );
}

export default memo(SourceSplit);
