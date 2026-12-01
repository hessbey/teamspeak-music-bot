// Pixel volume slider: a real <input type="range"> (arrows, Page Up/Down, Home/End on the
// keyboard), styled as a notched bar. Immediate display, debounced sending to the bot (not one
// request per notch).
import { useEffect, useId, useRef, useState, type CSSProperties } from 'react';

import { useBot } from '@/lib/bot';
import { useLang } from '@/lib/i18n';
import { Icon } from './icons';
import { messages } from './messages';
import styles from './NowPlaying.module.css';

const SEND_DELAY = 260;

/** `denied`: why the volume cannot be changed (slider disabled), or null. */
export default function Volume({ volume, max, denied = null }: { volume: number; max: number; denied?: string | null }) {
  const { act } = useBot();
  const t = messages[useLang().lang].volume;
  const id = useId();
  const [value, setValue] = useState(volume);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const touchedAt = useRef(0);
  const beforeMute = useRef(volume > 0 ? volume : Math.round(max / 2));

  const latest = useRef(volume);
  latest.current = volume;
  const resync = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  // Follows the bot's volume (changed elsewhere) except during an ongoing adjustment.
  useEffect(() => {
    if (!timer.current && Date.now() - touchedAt.current > 1500) setValue(volume);
  }, [volume]);

  // Permission lost during an adjustment: nothing is sent, the slider goes back to the bot's volume.
  useEffect(() => {
    if (!denied || !timer.current) return;
    clearTimeout(timer.current);
    timer.current = undefined;
    setValue(latest.current);
  }, [denied]);

  useEffect(
    () => () => {
      clearTimeout(timer.current);
      clearTimeout(resync.current);
    },
    [],
  );

  function change(v: number) {
    if (denied) return;
    setValue(v);
    touchedAt.current = Date.now();
    clearTimeout(timer.current);
    clearTimeout(resync.current);
    timer.current = setTimeout(async () => {
      timer.current = undefined;
      touchedAt.current = Date.now();
      await act({ action: 'volume', value: v }, { quiet: true });
      // Resync with the value actually kept by the bot (bounds, refusal…).
      resync.current = setTimeout(() => {
        if (!timer.current) setValue(latest.current);
      }, 1600);
    }, SEND_DELAY);
  }

  function toggleMute() {
    if (value > 0) {
      beforeMute.current = value;
      change(0);
    } else {
      change(beforeMute.current || Math.round(max / 2));
    }
  }

  const ratio = max > 0 ? value / max : 0;
  const muteLabel = value > 0 ? t.mute : t.unmute;
  return (
    <div className={styles.volume} title={denied ?? undefined}>
      <span id={`${id}-l`} className={styles.setLabel}>
        {t.label}
      </span>
      <div className={styles.volRow}>
        <button
          type="button"
          className={`btn btn--icon ${styles.muteBtn}`}
          onClick={toggleMute}
          disabled={!!denied}
          aria-label={muteLabel}
          title={denied ?? muteLabel}
        >
          <Icon name={value > 0 ? 'volume' : 'muet'} />
        </button>
        <input
          type="range"
          className={styles.range}
          min={0}
          max={max}
          step={1}
          value={value}
          onChange={(e) => change(Number(e.target.value))}
          disabled={!!denied}
          aria-labelledby={`${id}-l`}
          aria-valuetext={t.value(value)}
          style={{ '--ratio': ratio } as CSSProperties}
        />
        <output className={styles.volValue} aria-hidden="true">
          {value}
          <small>%</small>
        </output>
      </div>
    </div>
  );
}
