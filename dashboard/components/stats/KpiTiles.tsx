import { memo, useEffect, useRef, useState, type ReactNode } from 'react';

import { plural } from '@/lib/format';
import type { StatsView } from '@/lib/types';
import { compact, fmtPct, nb, pct, type Series } from './compute';
import { useWidth } from './hooks';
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

/** Duration in "number + unit" chunks for a readable large value. */
function durationParts(secs: number): [string, string][] {
  const s = Math.max(0, Math.round(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h >= 48) {
    return [
      [Math.floor(h / 24).toLocaleString('fr-FR'), 'j'],
      [String(h % 24), 'h'],
    ];
  }
  if (h > 0)
    return [
      [String(h), 'h'],
      [String(m).padStart(2, '0'), ''],
    ];
  return [[String(m), 'min']];
}

function durationText(secs: number): string {
  const s = Math.round(secs);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h >= 48) return `${Math.floor(h / 24)} jours et ${h % 24} heures`;
  if (h > 0) return `${h} heure${h > 1 ? 's' : ''} et ${m} minute${m > 1 ? 's' : ''}`;
  return `${m} minute${m > 1 ? 's' : ''}`;
}

function shortDuration(secs: number): string {
  const m = Math.round(secs / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  return `${h} h ${String(m % 60).padStart(2, '0')}`;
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
  const secsSpark = series.buckets.map((b) => b.secs);

  return (
    <div className={styles.tiles}>
      <Tile
        icon="note"
        label="Titres joués"
        spoken={p.plays.toLocaleString('fr-FR')}
        sub={
          isAll
            ? `env. ${(p.plays / series.spanDays).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} par jour`
            : `${compact(all.plays)} depuis le début`
        }
        spark={playsSpark}
        delay={0}
      >
        {Math.round(plays).toLocaleString('fr-FR')}
      </Tile>
      <Tile
        icon="horloge"
        label="Musique jouée"
        spoken={durationText(p.listened_secs)}
        sub={p.plays > 0 ? `env. ${shortDuration(perDay)} par jour` : 'Silence complet'}
        spark={secsSpark}
        delay={60}
      >
        {durationParts(secs).map(([n, u], i) => (
          <span key={i}>
            {n}
            {u && <span className={styles.tileUnit}>{u}</span>}
          </span>
        ))}
      </Tile>
      <Tile
        icon="liste"
        label="Répertoire"
        spoken={`${plural(p.distinct_tracks, 'titre différent', 'titres différents')}`}
        sub={isAll ? `titres différents, sur ${compact(p.plays)} lectures` : `titres différents · ${compact(all.distinct_tracks)} depuis le début`}
        delay={120}
      >
        {Math.round(distinct).toLocaleString('fr-FR')}
      </Tile>
      <Tile
        icon="utilisateur"
        label={hasListeners ? 'Auditeurs' : 'Mélomanes'}
        spoken={people.toLocaleString('fr-FR')}
        sub={
          hasListeners
            ? listenersRequesting > 0
              ? `dont ${requestingExact ? '' : 'au moins '}${plural(listenersRequesting, 'a demandé', 'ont demandé')} des titres`
              : p.distinct_requesters > 0
                ? `${plural(p.distinct_requesters, 'membre a', 'membres ont')} demandé des titres`
                : 'aucun n’a rien demandé'
            : people > 0
              ? `env. ${plural(Math.round(p.requested_plays / people), 'titre', 'titres')} chacun`
              : 'Personne encore'
        }
        delay={180}
      >
        {Math.round(peopleN).toLocaleString('fr-FR')}
      </Tile>
      <Tile
        icon="suivant"
        label="Titres passés"
        spoken={p.skips.toLocaleString('fr-FR')}
        sub={
          <>
            {p.plays > 0 ? nb(`${fmtPct(pct(p.skips, p.plays))} des lectures`) : 'Aucune lecture'}
            {p.failures > 0 && (
              <>
                {' '}
                <span className={styles.nowrap}>
                  · {p.failures.toLocaleString('fr-FR')}&nbsp;échec{p.failures > 1 ? 's' : ''}
                </span>
              </>
            )}
          </>
        }
        delay={240}
      >
        {Math.round(skips).toLocaleString('fr-FR')}
      </Tile>
    </div>
  );
}

export default memo(KpiTiles);
