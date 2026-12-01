import dynamic from 'next/dynamic';
import { Component, memo, useEffect, useId, useMemo, useRef, useState, type ReactNode } from 'react';

import { useWebgl } from '@/components/three/webgl';
import { safeHref } from '@/lib/api';
import type { MotionLevel } from '@/lib/bot';
import { fmtNumber, useLang, useT } from '@/lib/i18n';
import { messages } from './messages';
import styles from './Podium.module.css';
import type { PodiumEntry as SceneEntry } from './PodiumScene';

// WebGL: loaded in the browser only.
const PodiumScene = dynamic(() => import('./PodiumScene'), { ssr: false, loading: () => null });

/** If the 3D scene crashes, the CSS-drawn stand is shown. */
class Guard extends Component<{ fallback: ReactNode; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}

/**
 * Flat stand (animations off, WebGL unavailable or lost): three wooden steps and pixel trophies.
 * It fills its (positioned) container; `count`: number of places taken (0 to 3).
 */
export function FlatPodium({ count }: { count: number }) {
  const blocks = [styles.block2, styles.block1, styles.block3];
  const ranks = [2, 1, 3];
  return (
    <div className={styles.flat} aria-hidden="true">
      <div className={styles.flatSteps}>
        {blocks.map((b, i) => (
          <div key={i} className={`${styles.block} ${b}`}>
            {ranks[i] <= count && <span className={`px-icon px-icon--trophee px-icon--xl ${styles.prize}`} />}
            <span className={styles.blockNum}>{ranks[i]}</span>
          </div>
        ))}
      </div>
      <div className={styles.flatStage} />
    </div>
  );
}

/** One place on the podium (index 0 = first). */
export interface PodiumEntry extends SceneEntry {
  /** Bold text under the name ("12 lectures", "1 240 pts"); by default, the `plays` value. */
  caption?: string;
  /** Detail shown after the caption ("3 h 20 min"). */
  detail?: string;
  /** Link opened from the name (filtered by `safeHref`). */
  link?: string | null;
  /** Rank shown on the medal in case of a tie; by default, the place. */
  rank?: number;
}

interface Props {
  /** Already sorted leaderboard; only the first three entries are shown. */
  entries: PodiumEntry[];
  /** Card title. */
  heading: ReactNode;
  /** Name of the list of three places for screen readers. */
  listLabel: string;
  motion: MotionLevel;
  /** Hovered place, shared with another component; without `onHover`, handled here. */
  hovered?: number | null;
  onHover?: (i: number | null) => void;
  className?: string;
}

const MEDALS = [styles.medal1, styles.medal2, styles.medal3];

/** Displayed rank of each place: the one provided (ties), otherwise the place, clamped to 1–3. */
function ranksOf(top: PodiumEntry[]): number[] {
  return top.map((t, i) => Math.min(Math.max(t.rank ?? i + 1, 1), 3));
}

/** Name of a place for screen readers ("Premier", "Premier ex æquo", "First (tied)"…). */
function placeName(t: (typeof messages)['en']['podium'], ranks: number[], i: number): string {
  const r = ranks[i];
  const place = t.places[r - 1];
  return ranks.some((o, j) => j !== i && o === r) ? t.tied(place) : place;
}

function Podium({ entries, heading, listLabel, motion, hovered: hoveredProp, onHover: onHoverProp, className }: Props) {
  const { lang } = useLang();
  const t = useT(messages).podium;
  const top = useMemo(() => entries.slice(0, 3), [entries]);
  const sceneEntries = useMemo(() => top.map((t) => ({ title: t.title, plays: t.plays })), [top]);
  const ranks = useMemo(() => ranksOf(top), [top]);
  const [ownHover, setOwnHover] = useState<number | null>(null);
  const hovered = onHoverProp ? (hoveredProp ?? null) : ownHover;
  const onHover = onHoverProp ?? setOwnHover;
  const headingId = useId();
  const stage = useRef<HTMLDivElement>(null);
  // Visibility of the scene (null while unknown) and visibility at load time.
  const [inView, setInView] = useState<boolean | null>(null);
  const intro = useRef<boolean | null>(null);
  useEffect(() => {
    const el = stage.current;
    if (!el || typeof IntersectionObserver === 'undefined') {
      intro.current = true;
      setInView(true);
      return;
    }
    const io = new IntersectionObserver(
      (e) => {
        const v = e[e.length - 1].isIntersecting;
        if (intro.current === null) intro.current = v;
        setInView(v);
      },
      { rootMargin: '40px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  // WebGL is only tested if 3D can be used (not with animations off).
  const hasWebgl = useWebgl(motion !== 'off');
  // WebGL context taken away by the browser: the flat stand takes over.
  const [lost, setLost] = useState(false);
  const webgl = lost ? false : hasWebgl;
  const [docHidden, setDocHidden] = useState(false);
  useEffect(() => {
    const on = () => setDocHidden(document.hidden);
    document.addEventListener('visibilitychange', on);
    return () => document.removeEventListener('visibilitychange', on);
  }, []);

  const use3d = motion !== 'off' && webgl === true && inView !== null;
  const sceneKey = top.map((t) => t.title).join('|');
  // The first podium shown off screen appears complete; later ones (period change) replay the
  // entrance as soon as they become visible.
  const firstKey = useRef(sceneKey);
  const flat = <FlatPodium count={top.length} />;

  return (
    <section className={`card ${styles.card} ${className ?? ''}`} aria-labelledby={headingId}>
      <h2 className="card-title" id={headingId}>
        {heading}
      </h2>
      <div ref={stage} className={styles.stage}>
        {use3d ? (
          <Guard fallback={flat}>
            <PodiumScene
              key={sceneKey}
              entries={sceneEntries}
              level={motion === 'full' ? 'full' : 'reduced'}
              paused={!inView || docHidden}
              intro={intro.current === true || sceneKey !== firstKey.current}
              hovered={hovered}
              onHover={onHover}
              onFail={() => setLost(true)}
            />
          </Guard>
        ) : (
          (motion === 'off' || webgl === false) && flat
        )}
      </div>
      <ol className={styles.names} aria-label={listLabel}>
        {[0, 1, 2].map((i) => {
          const e = top[i];
          const href = e ? safeHref(e.link) : undefined;
          const rank = e ? ranks[i] : i + 1;
          return (
            <li
              key={i}
              className={`${styles.name} ${styles[`name${i + 1}`]} ${hovered === i ? styles.nameActive : ''}`}
              onPointerEnter={() => e && onHover(i)}
              onPointerLeave={() => onHover(null)}
            >
              <span className={`${styles.medal} ${MEDALS[rank - 1]}`} aria-hidden="true">
                {rank}
              </span>
              {e ? (
                <span className={styles.nameText}>
                  <span className="visually-hidden">{t.placePrefix(placeName(t, ranks, i))}</span>
                  {href ? (
                    <a
                      className={styles.title}
                      href={href}
                      target="_blank"
                      rel="noopener noreferrer"
                      title={e.title}
                      onFocus={() => onHover(i)}
                      onBlur={() => onHover(null)}
                    >
                      {e.title}
                    </a>
                  ) : (
                    <span className={styles.title} title={e.title}>
                      {e.title}
                    </span>
                  )}
                  <span className={styles.meta}>
                    <strong>{e.caption ?? fmtNumber(lang, e.plays)}</strong>
                    {e.detail && <> · {e.detail}</>}
                  </span>
                </span>
              ) : (
                <span className={styles.vacant}>{t.vacant}</span>
              )}
            </li>
          );
        })}
      </ol>
    </section>
  );
}

export default memo(Podium);
