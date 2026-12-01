import { useId, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';

import { useT } from '@/lib/i18n';
import { messages } from './messages';
import styles from './Stats.module.css';

interface Props {
  title: string;
  sub?: ReactNode;
  className?: string;
  style?: CSSProperties;
  /** Chart (default view). */
  children: ReactNode;
  /** Accessible table equivalent; adds the "Tableau" button. */
  table?: ReactNode;
  /** Replaces the chart and the button (no data for the period). */
  empty?: ReactNode;
}

/** Chart card: title, subtitle, chart ↔ table toggle. */
export default function ChartCard({ title, sub, className, style, children, table, empty }: Props) {
  const [asTable, setAsTable] = useState(false);
  const id = useId();
  const t = useT(messages);
  return (
    <section className={`card ${styles.chartCard} ${className ?? ''}`} style={style} aria-labelledby={`${id}-t`}>
      <div className={styles.cardHead}>
        <h2 className="card-title" id={`${id}-t`}>
          {title}
        </h2>
        {table && !empty && (
          <button
            type="button"
            className={`btn btn--ghost btn--small ${styles.toggle}`}
            aria-pressed={asTable}
            title={asTable ? t.chart.backToChart : t.chart.showTable}
            onClick={() => setAsTable((v) => !v)}
          >
            <span className="px-icon px-icon--liste px-icon--s" aria-hidden="true" />
            {t.common.table}
          </button>
        )}
      </div>
      {sub && <p className={styles.cardSub}>{sub}</p>}
      <div className={styles.chartBody}>{empty ?? (asTable && table ? table : children)}</div>
    </section>
  );
}

export function PeriodEmpty({ children }: { children?: ReactNode }) {
  const t = useT(messages).chart;
  return (
    <div className={styles.periodEmpty}>
      <p className="empty">
        {children ?? (
          <>
            {t.emptyLine1}
            <br />
            {t.emptyLine2}
          </>
        )}
      </p>
    </div>
  );
}

interface TipProps {
  x: number;
  y: number;
  /** Width of the container, to keep the tooltip inside. */
  width: number;
  children: ReactNode;
  /** Place below the point rather than above. */
  below?: boolean;
}

/** Tooltip positioned inside the chart container (text content only). */
export function Tip({ x, y, width, children, below }: TipProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(180);
  // Measures after every render on purpose; setW bails out when the width is unchanged.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useLayoutEffect(() => {
    if (ref.current) setW(ref.current.offsetWidth);
  });
  const half = Math.min(w / 2, width / 2);
  // Whole-pixel position: a half pixel would blur the pixel text.
  const left = Math.round(Math.max(half, Math.min(width - half, x)) - w / 2);
  return (
    <div
      ref={ref}
      className={styles.tip}
      role="presentation"
      style={{
        left,
        top: Math.round(y),
        transform: below ? 'translateY(12px)' : 'translateY(calc(-100% - 12px))',
      }}
    >
      {children}
    </div>
  );
}
