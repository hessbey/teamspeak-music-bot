import { memo, useEffect, useRef, useState, type ReactNode } from 'react';

import { fmtNumber, useLang, useT, type Lang } from '@/lib/i18n';
import type { StatsView } from '@/lib/types';
import { compact, fmtPct, nb, pct, type Series } from './compute';
import { useWidth } from './hooks';
import { messages } from './messages';
import styles from './Stats.module.css';

const COUNT_STEPS = 10;
const COUNT_TICK = 60;

/** Counter that rises in steps (10 frames in 0.6 s), from the old value up to `value`. */
function useCountUp(value: number, enabled: boolean): number {
  const [v, setV] = useState(enabled ? 0 : value);
  const prev = useRef(enabled ? 0 : value);
  useEffect(() => {
    const from = prev.current;
    prev.current = value;
    if (!enabled || from === value) {
      setV(value);
      return;
    }
    let step = 0;
    const id = window.setInterval(() => {
      step += 1;
      const t = step / COUNT_STEPS;
      setV(from + (value - from) * (1 - (1 - t) ** 2));
      if (step >= COUNT_STEPS) window.clearInterval(id);
    }, COUNT_TICK);
    return () => {
      window.clearInterval(id);
      setV(value);
    };
  }, [value, enabled]);
  return v;
}

/** Days, hours and minutes of a duration (days only from 48 hours on). */
function split(secs: number): { d: number; h: number; m: number } {
  const s = Math.max(0, Math.round(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h >= 48 ? { d: Math.floor(h / 24), h: h % 24, m } : { d: 0, h, m };
}

/** Short duration ("42 min", "3 h 05"), from rounded minutes. */
function shortDuration(lang: Lang, secs: number): string {
  const m = Math.round(secs / 60);
  return messages[lang].kpi.shortDuration(m < 60 ? 0 : Math.floor(m / 60), m < 60 ? m : m % 60);
}

/** Pixel mini histogram: one column per slot, height in 4 px steps. */
function Spark({ values }: { values: number[] }) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const h = 24;
  const max = Math.max(1, ...values);
  const n = values.length;
  // A column is at least 2 px wide; if there are too many slots, the most recent ones are kept.
  const shown = Math.max(1, Math.min(n, Math.floor((width + 2) / 4)));
  const vals = values.slice(n - shown);
  const col = Math.max(2, Math.floor((width + 2) / shown) - 2);
  return (
    <div ref={ref} className={styles.spark} aria-hidden="true">
      {width > 0 && (
        <svg width={width} height={h} viewBox={`0 0 ${width} ${h}`} shapeRendering="crispEdges">
          {vals.map((v, i) => {
            const bh = v > 0 ? Math.max(4, Math.round((v / max) * (h / 4)) * 4) : 0;
            if (!bh) return null;
            return (
              <rect
                key={i}
                className={i === vals.length - 1 ? styles.sparkLast : styles.sparkBar}
                x={i * (col + 2)}
                y={h - bh}
                width={col}
                height={bh}
              />
            );
          })}
        </svg>
      )}
    </div>
  );
}

interface TileProps {
  icon: string;
  label: string;
  /** Final value read by screen readers. */
  spoken: string;
  children: ReactNode;
  sub: ReactNode;
  spark?: number[];
  delay: number;
}

function Tile({ icon, label, spoken, children, sub, spark, delay }: TileProps) {
  return (
    <div className={`card ${styles.tile} ${styles.rise}`} style={{ animationDelay: `${delay}ms` }}>
      <div className={styles.tileTop}>
        <span className={`px-icon px-icon--${icon}`} aria-hidden="true" />
        <span className={styles.tileLabel}>{label}</span>
      </div>
      <div className={styles.tileValue}>
        <span aria-hidden="true">{children}</span>
        <span className="visually-hidden">{spoken}</span>
      </div>
      <div className={styles.tileSub}>{typeof sub === 'string' ? nb(sub) : sub}</div>
      {spark && spark.length > 1 && spark.some((v) => v > 0) && <Spark values={spark} />}
    </div>
  );
}

interface Props {
  view: StatsView;
  series: Series;
  animated: boolean;
}

function KpiTiles({ view, series, animated }: Props) {
  const { lang } = useLang();
  const msgs = useT(messages);
  const t = msgs.kpi;
  const common = msgs.common;
  const num = (n: number) => fmtNumber(lang, n);
  const p = view.period;
  const all = view.all_time;
  const isAll = view.days >= 3650;
  // Old history without per-person listening time: music lovers (requesters) are counted instead.
  const hasListeners = p.distinct_listeners > 0;
  const people = hasListeners ? p.distinct_listeners : p.distinct_requesters;
  const plays = useCountUp(p.plays, animated);
  const secs = useCountUp(p.listened_secs, animated);
  const distinct = useCountUp(p.distinct_tracks, animated);
  const peopleN = useCountUp(people, animated);
  const skips = useCountUp(p.skips, animated);

  // Listeners who also requested tracks: requesters are not all listeners (a request can come from
  // another channel). The server ranks by listening time first: as long as every listener is in
  // the list, even truncated, the count is exact.
  const listenersListed = view.users.filter((u) => u.listened_secs > 0);
  const listenersRequesting = listenersListed.filter((u) => u.requested > 0).length;
  const requestingExact = listenersListed.length >= p.distinct_listeners;

  const perDay = p.listened_secs / series.spanDays;
  const playsSpark = series.buckets.map((b) => b.plays);
  const listened = split(p.listened_secs);
  const listenedText = t.durationText(listened.d, listened.h, listened.m);
  const secsParts = split(secs);
  const secsSpark = series.buckets.map((b) => b.secs);

  return (
    <div className={styles.tiles}>
      <Tile
        icon="note"
        label={t.played}
        spoken={num(p.plays)}
        sub={isAll ? t.perDay(fmtNumber(lang, p.plays / series.spanDays, { maximumFractionDigits: 1 })) : t.sinceStart(compact(lang, all.plays))}
        spark={playsSpark}
        delay={0}
      >
        {num(Math.round(plays))}
      </Tile>
      <Tile
        icon="horloge"
        label={t.music}
        spoken={listenedText}
        sub={p.plays > 0 ? t.perDay(shortDuration(lang, perDay)) : t.silence}
        spark={secsSpark}
        delay={60}
      >
        {t.durationParts(secsParts.d, secsParts.h, secsParts.m).map(([n, u], i) => (
          <span key={i}>
            {n}
            {u && <span className={styles.tileUnit}>{u}</span>}
          </span>
        ))}
      </Tile>
      <Tile
        icon="liste"
        label={t.repertoire}
        spoken={t.distinctSpoken(p.distinct_tracks)}
        sub={isAll ? t.distinctAll(compact(lang, p.plays)) : t.distinctPeriod(compact(lang, all.distinct_tracks))}
        delay={120}
      >
        {num(Math.round(distinct))}
      </Tile>
      <Tile
        icon="utilisateur"
        label={hasListeners ? t.listeners : t.musicLovers}
        spoken={num(people)}
        sub={
          hasListeners
            ? listenersRequesting > 0
              ? t.listenersRequesting(listenersRequesting, requestingExact)
              : p.distinct_requesters > 0
                ? t.membersRequesting(p.distinct_requesters)
                : t.noneRequested
            : people > 0
              ? t.perPerson(Math.round(p.requested_plays / people))
              : t.nobodyYet
        }
        delay={180}
      >
        {num(Math.round(peopleN))}
      </Tile>
      <Tile
        icon="suivant"
        label={t.skipped}
        spoken={num(p.skips)}
        sub={
          <>
            {p.plays > 0 ? nb(common.ofPlays(fmtPct(lang, pct(p.skips, p.plays)))) : common.noPlays}
            {p.failures > 0 && (
              <>
                {' '}
                <span className={styles.nowrap}>
                  · {t.failures(p.failures)}
                </span>
              </>
            )}
          </>
        }
        delay={240}
      >
        {num(Math.round(skips))}
      </Tile>
    </div>
  );
}

export default memo(KpiTiles);
