// Choice of how to play a playlist: replace the queue, add to the end, play next.

import type { ComponentType } from 'react';

import type { PlayMode } from '@/lib/types';
import { IconAppend, IconNext, IconReplace, IconShuffle } from './Icons';
import styles from './PlayOptions.module.css';

export const PLAY_MODES: { mode: PlayMode; label: string; hint: string; Icon: ComponentType<{ className?: string }> }[] = [
  { mode: 'append', label: 'Ajouter à la fin', hint: 'À la suite de la file', Icon: IconAppend },
  { mode: 'next', label: 'Jouer ensuite', hint: 'Juste après le titre en cours', Icon: IconNext },
  { mode: 'replace', label: 'Remplacer la file', hint: 'Vide la file avant de jouer', Icon: IconReplace },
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

/** Play mode to offer: `mode`, or "Ajouter à la fin" if `mode` is refused. */
export function allowedMode(mode: PlayMode, blocked: Partial<Record<PlayMode, string | null>> = {}): PlayMode {
  return blocked[mode] ? 'append' : mode;
}

export default function PlayOptions({ name, mode, shuffle, onMode, onShuffle, inline, disabled = false, blocked = {} }: Props) {
  // Controlled inputs: ignoring the change is enough, React restores the previously checked box.
  return (
    <div className={`${styles.wrap} ${inline ? styles.inline : ''}`}>
      <fieldset className={styles.modes} aria-disabled={disabled}>
        <legend className="visually-hidden">Façon de jouer</legend>
        {PLAY_MODES.map(({ mode: m, label, hint, Icon }) => (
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
        ))}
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
          <span className={styles.label}>Mélanger</span>
        </span>
      </label>
    </div>
  );
}
