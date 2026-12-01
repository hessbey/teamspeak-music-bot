// Countdown of a phase: big digits and a bar that drains in steps. Screen readers only hear
// 10 s, 5 s and the end (live region separate from the digits).
import { useEffect, useRef, useState, type CSSProperties } from 'react';

import { useLang, useT } from '@/lib/i18n';
import styles from './BlindTest.module.css';
import { countdownAnnouncement, displaySeconds, fmtCountdown } from './clock';
import { messages } from './messages';

interface Props {
  /** Remaining ms; null: no deadline (clip loading). */
  remaining: number | null;
  /** Remaining share of the phase (1 → 0), null if unknown. */
  share: number | null;
  /** End announcement ("Temps écoulé."); without it, nothing is announced. */
  endText?: string;
  /** The last seconds are urgent (red, pulsing digits). */
  hurry?: boolean;
  /** Big digits (round) or compact format (lobby, reveal). */
  size?: 'big' | 'small';
  label: string;
}

export default function Countdown({ remaining, share, endText, hurry, size = 'big', label }: Props) {
  const { lang } = useLang();
  const t = useT(messages).countdown;
  const secs = remaining === null ? null : displaySeconds(remaining);
  const prev = useRef<number | null>(null);
  const [said, setSaid] = useState('');
  useEffect(() => {
    if (secs === null) {
      prev.current = null;
      return;
    }
    const a = endText ? countdownAnnouncement(lang, prev.current, secs, endText) : null;
    prev.current = secs;
    if (a) setSaid(a);
  }, [secs, endText, lang]);
  // Region cleared after the announcement: the same sentence will be read again in the next round.
  useEffect(() => {
    if (!said) return;
    const t = setTimeout(() => setSaid(''), 3000);
    return () => clearTimeout(t);
  }, [said]);

  const urgent = !!hurry && secs !== null && secs <= 5 && secs > 0;
  const pct = share === null ? 100 : Math.round(share * 1000) / 10;
  return (
    <div className={`${styles.countdown} ${size === 'big' ? styles.countdownBig : styles.countdownSmall}`}>
      <span className={`${styles.digits} ${urgent ? styles.hurry : ''}`} aria-hidden="true">
        {secs === null ? <span className={`px-icon px-icon--horloge ${size === 'big' ? 'px-icon--l' : ''} px-anim-sautille`} /> : fmtCountdown(secs)}
      </span>
      <span
        className={styles.bar}
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={share === null ? undefined : Math.round(pct)}
        aria-valuetext={secs === null ? t.waiting : `${secs} s`}
      >
        <span className={`${styles.barFill} ${urgent ? styles.barHurry : ''} ${share === null ? styles.barWait : ''}`} style={{ '--w': `${pct}%` } as CSSProperties} />
      </span>
      <span className="visually-hidden" aria-live="assertive" aria-atomic="true">
        {said}
      </span>
    </div>
  );
}
