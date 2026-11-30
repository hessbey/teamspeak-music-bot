import { memo, useCallback, useId, useMemo, useState, type KeyboardEvent } from 'react';

import { plural } from '@/lib/format';
import ChartCard, { PeriodEmpty, Tip } from './ChartCard';
import { fmtListen, nb, niceTicks, partialLabel, type Bucket, type Series } from './compute';
import { blurClose, leaveHandler, markHandlers, useTapAway, useWidth } from './hooks';
import styles from './Stats.module.css';

const UNIT: Record<Series['granularity'], { title: string; per: string; col: string }> = {
  day: { title: 'Écoute par jour', per: 'par jour', col: 'Jour' },
  week: { title: 'Écoute par semaine', per: 'par semaine', col: 'Semaine' },
  month: { title: 'Écoute par mois', per: 'par mois', col: 'Mois' },
};

/** Height of a column block (6 px solid + 2 px joint). */
const BLOCK = 8;

function partialText(b: Bucket, g: Series['granularity']): string {
  const name = partialLabel(g);
  return b.partial === 'end' ? `${name}, en cours` : `${name}, début de période`;
}

interface Props {
  series: Series;
  animated: boolean;
  className?: string;
}

/** Columns of stacked blocks, one per day (week or month over a long period). */
function DailyChart({ series, animated, className }: Props) {
  const [ref, width, node] = useWidth<HTMLDivElement>();
  // Active slot identified by its start: it stays put right after a data refresh.
  const [active, setActive] = useState<number | null>(null);
  const close = useCallback(() => setActive(null), []);
  useTapAway(node, active !== null, close);
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const pat = { fill: `bf${uid}`, act: `ba${uid}`, part: `bp${uid}` };

  const { buckets, granularity, max, peak, mean } = series;
  const unit = UNIT[granularity];
  const total = buckets.reduce((a, b) => a + b.plays, 0);
  const hasPartial = buckets.some((b) => b.partial);

  const narrow = width < 560;
  const plotH = narrow ? 160 : 200;
  const M = { top: 24, right: 4, bottom: 28, left: narrow ? 32 : 40 };
  const H = M.top + plotH + M.bottom;
  const baseY = M.top + plotH;
  const plotW = Math.max(10, width - M.left - M.right);
  // The scale includes the average: scaled to the actual duration, it can exceed the highest slot
  // when the edge slots are partial.
  const ticks = useMemo(() => niceTicks(Math.max(max, mean), narrow ? 3 : 4), [max, mean, narrow]);
  const top = ticks[ticks.length - 1] || 1;
  const n = buckets.length;
  const band = plotW / n;
  const gap = band >= 12 ? 4 : band >= 5 ? 2 : 0;
  const colW = Math.max(1, Math.min(24, Math.floor(band) - gap));
  const yOf = (v: number) => baseY - Math.round((v / top) * plotH);
  const barH = (v: number) => (v > 0 ? Math.max(BLOCK, Math.round(((v / top) * plotH) / BLOCK) * BLOCK) : 0);
  const colX = (i: number) => M.left + Math.floor(i * band + (band - colW) / 2);

  // X axis labels spaced out so they never overlap (anchored on the most recent one).
  const every = Math.max(1, Math.ceil((narrow ? 72 : 64) / band));
  const peakIndex = peak ? buckets.indexOf(peak) : -1;
  const idx = active === null ? -1 : buckets.findIndex((b) => b.start === active);

  const move = (e: KeyboardEvent) => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End', 'Escape'].includes(e.key)) return;
    e.preventDefault();
    if (e.key === 'Escape') return setActive(null);
    let i: number;
    if (e.key === 'Home') i = 0;
    else if (e.key === 'End') i = n - 1;
    else if (idx < 0) i = peakIndex >= 0 ? peakIndex : n - 1;
    else i = Math.max(0, Math.min(n - 1, idx + (e.key === 'ArrowLeft' ? -1 : 1)));
    setActive(buckets[i].start);
  };

  const first = buckets[0];
  const last = buckets[n - 1];
  const meanText = mean.toLocaleString('fr-FR', { maximumFractionDigits: 1 });
  const summary =
    `Colonnes : lectures ${unit.per}, de ${first.long} à ${last.long}. ` +
    (peak ? `Maximum : ${plural(peak.plays, 'lecture', 'lectures')}, ${peak.long}. ` : '') +
    `Moyenne : ${meanText} ${unit.per}. Flèches gauche et droite pour parcourir.`;

  const act = idx >= 0 ? buckets[idx] : null;
  const actX = idx >= 0 ? colX(idx) + colW / 2 : 0;
  const actTop = act ? Math.min(baseY - barH(act.plays), baseY - 4) : 0;
  // Near the top, the tooltip moves below the point so as not to cover the card title.
  const tipBelow = actTop < M.top + 70;

  const table = (
    <div className={styles.tableScroll} tabIndex={0} role="region" aria-label={`Tableau : ${unit.title.toLowerCase()}`}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">{unit.col}</th>
            <th scope="col" className={styles.num}>
              Lectures
            </th>
            <th scope="col" className={styles.num}>
              Écoute
            </th>
          </tr>
        </thead>
        <tbody>
          {[...buckets].reverse().map((b) => (
            <tr key={b.start}>
              <td>
                {b.long}
                {b.partial && <span className={styles.partialTag}> ({partialText(b, granularity)})</span>}
              </td>
              <td className={styles.num}>{b.plays.toLocaleString('fr-FR')}</td>
              <td className={styles.num}>{b.secs ? fmtListen(b.secs) : '—'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );

  const tipLines = act
    ? [act.secs ? `${fmtListen(act.secs)} d'écoute` : "pas d'écoute", act.long, ...(act.partial ? [partialText(act, granularity)] : [])]
    : [];

  return (
    <ChartCard
      title={unit.title}
      className={className}
      sub={total > 0 ? nb(`Lectures ${unit.per}, sur ${plural(total, 'lecture', 'lectures')} au total.`) : undefined}
      table={table}
      empty={total === 0 ? <PeriodEmpty /> : undefined}
    >
      <div ref={ref} className={styles.heatWrap} onPointerLeave={leaveHandler(setActive)}>
        {width > 0 && (
          <svg
            className={styles.svg}
            width={width}
            height={H}
            viewBox={`0 0 ${width} ${H}`}
            role="img"
            aria-label={summary}
            tabIndex={0}
            onKeyDown={move}
            onBlur={blurClose(close)}
          >
            <defs>
              {/* 6 px blocks separated by 2 px joints, aligned on the baseline. */}
              <pattern id={pat.fill} width={BLOCK} height={BLOCK} y={baseY} patternUnits="userSpaceOnUse">
                <rect className={styles.blockFill} y="2" width={BLOCK} height="6" />
              </pattern>
              <pattern id={pat.act} width={BLOCK} height={BLOCK} y={baseY} patternUnits="userSpaceOnUse">
                <rect className={styles.blockActive} y="2" width={BLOCK} height="6" />
              </pattern>
              {/* Partial slot: checkerboard-dithered blocks. */}
              <pattern id={pat.part} width="4" height={BLOCK} y={baseY} patternUnits="userSpaceOnUse">
                <rect className={styles.blockPartial} x="0" y="2" width="2" height="2" />
                <rect className={styles.blockPartial} x="2" y="4" width="2" height="2" />
                <rect className={styles.blockPartial} x="0" y="6" width="2" height="2" />
              </pattern>
            </defs>
            {ticks.map((t) => (
              <g key={t}>
                <rect className={t === 0 ? styles.baseLine : styles.gridLine} x={M.left} width={plotW} y={yOf(t)} height={2} />
                <text className={styles.axisText} x={M.left - 8} y={yOf(t) + 1} dy="0.32em" textAnchor="end">
                  {t.toLocaleString('fr-FR')}
                </text>
              </g>
            ))}
            {buckets.map((b, i) => {
              const h = barH(b.plays);
              if (h <= 0) return null;
              const fill = idx === i ? pat.act : b.partial ? pat.part : pat.fill;
              return (
                <rect
                  key={b.start}
                  className={animated ? styles.grow : undefined}
                  x={colX(i)}
                  y={baseY - h}
                  width={colW}
                  height={h}
                  style={{
                    fill: `url(#${fill})`,
                    animationDelay: animated ? `${Math.round((i / n) * 480)}ms` : undefined,
                  }}
                />
              );
            })}
            {mean > 0 && (
              <line
                className={styles.meanLine}
                x1={M.left}
                x2={M.left + plotW}
                y1={yOf(mean)}
                y2={yOf(mean)}
                aria-hidden="true"
              />
            )}
            {peak && peakIndex >= 0 && (
              <text
                className={styles.peakLabel}
                x={Math.max(M.left + 8, Math.min(width - M.right - 8, colX(peakIndex) + colW / 2))}
                y={baseY - barH(peak.plays) - 8}
                textAnchor="middle"
              >
                {peak.plays.toLocaleString('fr-FR')}
              </text>
            )}
            {buckets.map((b, i) =>
              (n - 1 - i) % every === 0 ? (
                <text
                  key={b.start}
                  className={styles.axisText}
                  // The most recent one aligns with the right edge, the first with the left edge: nothing overflows.
                  x={i === n - 1 ? width - M.right : i === 0 ? M.left : colX(i) + colW / 2}
                  y={H - 6}
                  textAnchor={i === n - 1 ? 'end' : i === 0 ? 'start' : 'middle'}
                >
                  {b.short}
                </text>
              ) : null,
            )}
            {buckets.map((b, i) => (
              <rect
                key={b.start}
                className={styles.hit}
                x={M.left + i * band}
                y={M.top - 8}
                width={band}
                height={plotH + 8}
                {...markHandlers(b.start, setActive)}
              />
            ))}
          </svg>
        )}
        {act && (
          <Tip x={actX} y={tipBelow ? actTop + 6 : actTop} width={width} below={tipBelow}>
            <span className={styles.tipValue}>{nb(plural(act.plays, 'lecture', 'lectures'))}</span>
            {tipLines.map((l) => (
              <span key={l} className={styles.tipLabel}>
                {l}
              </span>
            ))}
          </Tip>
        )}
        <div className="visually-hidden" aria-live="polite">
          {act ? `${act.long} : ${plural(act.plays, 'lecture', 'lectures')}, ${tipLines[0]}${act.partial ? `, ${tipLines[2]}` : ''}.` : ''}
        </div>
      </div>
      <div className={styles.chartKey} aria-hidden="true">
        <span className={styles.keyItem}>
          <span className={styles.keyMean} />
          {nb(`moyenne : ${meanText} ${unit.per}`)}
        </span>
        {hasPartial && (
          <span className={styles.keyItem}>
            <span className={styles.keyPartial} />
            {partialLabel(granularity)}
          </span>
        )}
      </div>
    </ChartCard>
  );
}

export default memo(DailyChart);
