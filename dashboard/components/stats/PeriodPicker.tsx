import { useT } from '@/lib/i18n';
import { messages } from './messages';
import styles from './Stats.module.css';

export const PERIODS = [{ days: 7 }, { days: 30 }, { days: 90 }, { days: 365 }, { days: 3650 }] as const;

interface Props {
  value: number;
  onChange: (days: number) => void;
}

/** Period selector: real radio buttons (keyboard arrows included). */
export default function PeriodPicker({ value, onChange }: Props) {
  const t = useT(messages).periods;
  return (
    <fieldset className={styles.period}>
      <legend>{t.legend}</legend>
      {PERIODS.map((p) => {
        const text = t[String(p.days) as `${(typeof PERIODS)[number]['days']}`];
        return (
          <label key={p.days} className={styles.periodOpt}>
            <input type="radio" name="stats-period" value={p.days} checked={value === p.days} onChange={() => onChange(p.days)} />
            {/* Accessible name = visible label, completed (WCAG 2.5.3): "7 j (7 derniers jours)". */}
            <span className={styles.periodText}>
              {text.label}
              <span className="visually-hidden"> ({text.long})</span>
            </span>
          </label>
        );
      })}
    </fieldset>
  );
}
