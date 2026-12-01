import { memo, useCallback, useState, type KeyboardEvent } from 'react';

import { useLang, useT } from '@/lib/i18n';
import ChartCard, { PeriodEmpty, Tip } from './ChartCard';
import { fmtListen, nb, type Heat, type HeatCell } from './compute';
import { blurClose, leaveHandler, markHandlers, useTapAway, useWidth } from './hooks';
import { hourLabel, hourPhrase, hourRange, WEEKDAYS, WEEKDAYS_SHORT } from './locale';
import { messages } from './messages';
import styles from './Stats.module.css';

/** Five distinct levels: 0 (no plays) then four quarters of the maximum. */
function level(v: number, max: number): number {
  if (v <= 0 || max <= 0) return 0;
  return Math.min(4, Math.max(1, Math.ceil((v / max) * 4)));
}

interface Props {
  heat: Heat;
  animated: boolean;
  className?: string;
}

const cellKey = (c: HeatCell) => c.day * 24 + c.hour;

/** Day × hour map in pixel cells. */
function Heatmap({ heat, animated, className }: Props) {
  const { lang } = useLang();
  const t = useT(messages);
  const days = WEEKDAYS[lang];
  const daysShort = WEEKDAYS_SHORT[lang];
  const [ref, width, node] = useWidth<HTMLDivElement>();
  // Active cell identified by (day, hour): it stays put right after a data refresh.
  const [activeKey, setActive] = useState<number | null>(null);
  const close = useCallback(() => setActive(null), []);
  useTapAway(node, activeKey !== null, close);
  const active = activeKey === null ? null : heat.cells[Math.floor(activeKey / 24)][activeKey % 24];
  const total = heat.byDay.reduce((a, b) => a + b, 0);

  // Wide: days as rows, hours as columns. Narrow: the other way round (usable with a finger).
  const wide = width >= 520;
  const labelW = wide ? 44 : t.heat.hourAxisWidth;
  const headH = 24;
  const cols = wide ? 24 : 7;
  const rows = wide ? 7 : 24;
  const cw = Math.max(8, Math.floor((width - labelW) / cols));
  const ch = wide ? Math.min(cw, 28) : 20;
  const H = headH + rows * ch;

  const pos = (c: HeatCell) => (wide ? { col: c.hour, row: c.day } : { col: c.day, row: c.hour });
  const at = (col: number, row: number) => (wide ? heat.cells[row][col] : heat.cells[col][row]);

  const move = (e: KeyboardEvent) => {
    const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Escape'];
    if (!keys.includes(e.key)) return;
    e.preventDefault();
    if (e.key === 'Escape') return setActive(null);
    if (!active) return setActive(cellKey(heat.peak ?? heat.cells[0][0]));
    const { col, row } = pos(active);
    const dc = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0;
    const dr = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    setActive(cellKey(at(Math.max(0, Math.min(cols - 1, col + dc)), Math.max(0, Math.min(rows - 1, row + dr)))));
  };

  const peak = heat.peak;
  const sub = peak ? nb(t.heat.sub(days[peak.day], hourPhrase(lang, peak.hour), peak.plays)) : undefined;

  const table = (
    <div className={styles.tableScroll} tabIndex={0} role="region" aria-label={t.heat.tableLabel}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">{t.heat.day}</th>
            {Array.from({ length: 24 }, (_, h) => (
              <th key={h} scope="col" className={styles.num}>
                {hourLabel(lang, h)}
              </th>
            ))}
            <th scope="col" className={styles.num}>
              {t.heat.total}
            </th>
          </tr>
        </thead>
        <tbody>
          {heat.cells.map((row, d) => (
            <tr key={d}>
              <th scope="row">{days[d]}</th>
              {row.map((c) => (
                <td key={c.hour} className={styles.num}>
                  {c.plays || '·'}
                </td>
              ))}
              <td className={styles.num}>
                <strong>{heat.byDay[d]}</strong>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );

  const ap = active ? pos(active) : null;
  const gridW = labelW + cols * cw;

  return (
    <ChartCard title={t.heat.title} sub={sub} className={className} table={table} empty={total === 0 ? <PeriodEmpty /> : undefined}>
      <div ref={ref} className={styles.heatWrap} onPointerLeave={leaveHandler(setActive)}>
        {width > 0 && (
          <svg
            className={styles.svg}
            width={gridW}
            height={H}
            viewBox={`0 0 ${gridW} ${H}`}
            role="img"
            aria-label={t.heat.map(peak ? t.heat.mapPeak(days[peak.day], hourPhrase(lang, peak.hour)) : null)}
            tabIndex={0}
            onKeyDown={move}
            onBlur={blurClose(close)}
          >
            {Array.from({ length: cols }, (_, c) =>
              wide ? (
                c % 3 === 0 && (
                  <text key={c} className={styles.axisText} x={labelW + c * cw} y={16}>
                    {hourLabel(lang, c)}
                  </text>
                )
              ) : (
                <text key={c} className={styles.axisText} x={labelW + c * cw + Math.floor(cw / 2)} y={16} textAnchor="middle">
                  {daysShort[c]}
                </text>
              ),
            )}
            {Array.from({ length: rows }, (_, r) =>
              wide ? (
                <text key={r} className={styles.axisText} x={0} y={headH + r * ch + ch / 2} dy="0.32em">
                  {daysShort[r]}
                </text>
              ) : (
                r % 3 === 0 && (
                  <text key={r} className={styles.axisText} x={labelW - 8} y={headH + r * ch + ch / 2} dy="0.32em" textAnchor="end">
                    {hourLabel(lang, r)}
                  </text>
                )
              ),
            )}
            {heat.cells.flat().map((c) => {
              const { col, row } = pos(c);
              const x = labelW + col * cw;
              const y = headH + row * ch;
              return (
                <g key={`${c.day}-${c.hour}`}>
                  <rect
                    className={`${styles.cell} ${animated ? styles.cellIn : ''}`}
                    x={x}
                    y={y}
                    width={cw - 2}
                    height={ch - 2}
                    style={{
                      fill: `var(--heat-${level(c.plays, heat.max)})`,
                      animationDelay: animated ? `${(wide ? col : row) * 16}ms` : undefined,
                    }}
                  />
                  <rect className={styles.hit} x={x} y={y} width={cw} height={ch} {...markHandlers(cellKey(c), setActive)} />
                </g>
              );
            })}
            {ap && <rect className={styles.cellActive} x={labelW + ap.col * cw + 1} y={headH + ap.row * ch + 1} width={cw - 4} height={ch - 4} />}
          </svg>
        )}
        {active && ap && (
          <Tip
            x={labelW + ap.col * cw + cw / 2}
            y={headH + ap.row * ch < 70 ? headH + (ap.row + 1) * ch - 8 : headH + ap.row * ch}
            width={width}
            below={headH + ap.row * ch < 70}
          >
            <span className={styles.tipValue}>{active.plays ? nb(t.common.playCount(active.plays)) : t.common.noPlays}</span>
            <span className={styles.tipLabel}>
              {days[active.day]}, {hourRange(lang, active.hour)}
            </span>
            {active.secs > 0 && <span className={styles.tipLabel}>{t.common.ofListening(fmtListen(lang, active.secs))}</span>}
          </Tip>
        )}
        <div className="visually-hidden" aria-live="polite">
          {active ? t.heat.live(days[active.day], hourPhrase(lang, active.hour), active.plays) : ''}
        </div>
      </div>
      <div className={styles.scale} aria-hidden="true">
        <span>{t.heat.none}</span>
        <span className={styles.scaleCells}>
          {[0, 1, 2, 3, 4].map((l) => (
            <span key={l} className={styles.scaleCell} style={{ background: `var(--heat-${l})` }} />
          ))}
        </span>
        <span>{nb(t.common.playCount(heat.max))}</span>
      </div>
    </ChartCard>
  );
}

export default memo(Heatmap);
