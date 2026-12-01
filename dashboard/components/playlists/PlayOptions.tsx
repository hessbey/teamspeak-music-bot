// Choice of how to play a playlist: replace the queue, add to the end, play next.

import type { ComponentType } from 'react';

import { useLang } from '@/lib/i18n';
import type { PlayMode } from '@/lib/types';
import { IconAppend, IconNext, IconReplace, IconShuffle } from './Icons';
import { messages } from './messages';
import styles from './PlayOptions.module.css';

/** Play modes, in display order (labels and hints: messages.ts, `play.modes`). */
export const PLAY_MODES: { mode: PlayMode; Icon: ComponentType<{ className?: string }> }[] = [
  { mode: 'append', Icon: IconAppend },
  { mode: 'next', Icon: IconNext },
  { mode: 'replace', Icon: IconReplace },
];

interface Props {
  /** Unique prefix for the name of the radio button group. */
  name: string;
  mode: PlayMode;
  shuffle: boolean;
  onMode: (m: PlayMode) => void;
  onShuffle: (v: boolean) => void;
  /** Inline version (tracks dialog): options side by side, no hint. */
  inline?: boolean;
  /** Frozen options (sending in progress). They stay focusable (aria-disabled): a disabled
     *  control that has focus would send it back to <body>. Choices are ignored while frozen. */
  disabled?: boolean;
  /** Refused play modes, with the reason (option disabled, reason in a tooltip). */
  blocked?: Partial<Record<PlayMode, string | null>>;
}

/** Play mode to offer: `mode`, or "Add to the end" if `mode` is refused. */
export function allowedMode(mode: PlayMode, blocked: Partial<Record<PlayMode, string | null>> = {}): PlayMode {
  return blocked[mode] ? 'append' : mode;
}

export default function PlayOptions({ name, mode, shuffle, onMode, onShuffle, inline, disabled = false, blocked = {} }: Props) {
  const t = messages[useLang().lang].play;
  // Controlled inputs: ignoring the change is enough, React restores the previously checked box.
  return (
    <div className={`${styles.wrap} ${inline ? styles.inline : ''}`}>
      <fieldset className={styles.modes} aria-disabled={disabled}>
        <legend className="visually-hidden">{t.legend}</legend>
        {PLAY_MODES.map(({ mode: m, Icon }) => {
          const { label, hint } = t.modes[m];
          return (
            <label key={m} className={`${styles.mode} ${mode === m ? styles.on : ''}`} title={blocked[m] ?? undefined}>
              <input
                type="radio"
                name={name}
                value={m}
                checked={mode === m}
                disabled={!!blocked[m]}
                onChange={() => !disabled && !blocked[m] && onMode(m)}
                aria-disabled={disabled}
                className={`px-check ${styles.radio}`}
              />
              <Icon className={styles.icon} />
              <span className={styles.text}>
                <span className={styles.label}>{label}</span>
                {!inline && <span className={styles.hint}>{hint}</span>}
              </span>
            </label>
          );
        })}
      </fieldset>
      <label className={`${styles.mode} ${styles.shuffle} ${shuffle ? styles.on : ''}`}>
        <input
          type="checkbox"
          checked={shuffle}
          onChange={(e) => !disabled && onShuffle(e.target.checked)}
          aria-disabled={disabled}
          className={`px-check ${styles.radio}`}
        />
        <IconShuffle className={styles.icon} />
        <span className={styles.text}>
          <span className={styles.label}>{t.shuffle}</span>
        </span>
      </label>
    </div>
  );
}
