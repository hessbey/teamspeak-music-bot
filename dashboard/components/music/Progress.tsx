// Pixel progress bar of the current track. The position comes from the shared clock (bot
// position extrapolated locally), read on every frame without a React re-render. The bar moves
// in 4 px steps (the art style grid) and is only redrawn when it gains a step or when the
// displayed second changes: a handful of times per second at most.
import { useEffect, useRef, useState } from 'react';

import { fmtDuration } from '@/lib/format';
import { useLang } from '@/lib/i18n';
import type { PlayClock } from './clock';
import { messages } from './messages';
import styles from './NowPlaying.module.css';

/** Grid step: the filled part is always a multiple of 4 px. */
const STEP = 4;

interface Props {
  clock: PlayClock;
  duration: number | null;
  paused: boolean;
  /** Update on every frame (otherwise: twice per second). */
  smooth: boolean;
}

export default function Progress({ clock, duration, paused, smooth }: Props) {
  const t = messages[useLang().lang].progress;
  const fillRef = useRef<HTMLDivElement>(null);
  const headRef = useRef<HTMLSpanElement>(null);
  const timeRef = useRef<HTMLSpanElement>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const drawn = useRef({ shown: -1, px: -1, width: 0 });
  // Elapsed time text set at mount: after that only paint() writes it. If it depended on the
  // received position, every poll would reset it to the server value, often a second behind the
  // interpolation, and the display would go backwards before jumping.
  const [initialTime] = useState(() => fmtDuration(clock.read()));

  useEffect(() => {
    let raf = 0;
    let timer: ReturnType<typeof setInterval> | undefined;
    const d0 = drawn.current;
    d0.px = -1;
    d0.shown = -1;
    d0.width = barRef.current?.clientWidth ?? 0;
    const ro =
      typeof ResizeObserver !== 'undefined' && barRef.current
        ? new ResizeObserver((entries) => {
            drawn.current.width = entries[0]?.contentRect.width ?? 0;
            drawn.current.px = -1;
          })
        : null;
    if (ro && barRef.current) ro.observe(barRef.current);

    const paint = () => {
      const d = drawn.current;
      const pos = clock.read();
      const ratio = duration ? Math.min(1, pos / duration) : 0;
      const px = Math.round((ratio * d.width) / STEP) * STEP;
      const sec = Math.floor(pos);
      if (px === d.px && sec === d.shown) return;
      if (px !== d.px) {
        d.px = px;
        if (fillRef.current) fillRef.current.style.width = `${px}px`;
        if (headRef.current) headRef.current.style.transform = `translateX(${px}px)`;
      }
      if (sec !== d.shown && barRef.current) {
        d.shown = sec;
        if (timeRef.current) timeRef.current.textContent = fmtDuration(sec);
        barRef.current.setAttribute('aria-valuenow', String(sec));
        barRef.current.setAttribute(
          'aria-valuetext',
          duration ? t.of(fmtDuration(sec), fmtDuration(duration)) : t.elapsed(fmtDuration(sec)),
        );
      }
    };
    if (smooth) {
      const loop = () => {
        paint();
        raf = requestAnimationFrame(loop);
      };
      raf = requestAnimationFrame(loop);
    } else {
      paint();
      timer = setInterval(paint, 500);
    }
    return () => {
      cancelAnimationFrame(raf);
      if (timer) clearInterval(timer);
      ro?.disconnect();
    };
  }, [clock, smooth, duration, t]);

  const live = !duration;
  return (
    <div className={styles.progress}>
      <div
        ref={barRef}
        className={`${styles.bar} ${live ? styles.barLive : ''} ${paused ? styles.barPaused : ''}`}
        role="progressbar"
        aria-label={t.label}
        aria-valuemin={0}
        aria-valuemax={duration ?? undefined}
      >
        {!live && <div ref={fillRef} className={styles.fill} />}
        {!live && <span ref={headRef} className={styles.head} aria-hidden="true" />}
      </div>
      <div className={styles.times}>
        <span ref={timeRef}>{initialTime}</span>
        <span>{live ? t.unknown : fmtDuration(duration)}</span>
      </div>
    </div>
  );
}

/** Empty bar (no current track). */
export function EmptyProgress() {
  return (
    <div className={styles.progress} aria-hidden="true">
      <div className={styles.bar} />
      <div className={styles.times}>
        <span>0:00</span>
        <span>—</span>
      </div>
    </div>
  );
}
