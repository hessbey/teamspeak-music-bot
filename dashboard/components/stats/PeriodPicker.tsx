import styles from './Stats.module.css';

export const PERIODS = [
  { days: 7, label: '7\u00a0j', long: '7 derniers jours' },
  { days: 30, label: '30\u00a0j', long: '30 derniers jours' },
  { days: 90, label: '90\u00a0j', long: '90 derniers jours' },
  { days: 365, label: '1\u00a0an', long: 'Douze derniers mois' },
  { days: 3650, label: 'Tout', long: 'Depuis le début' },
] as const;

interface Props {
  value: number;
  onChange: (days: number) => void;
}

/** Period selector: real radio buttons (keyboard arrows included). */
export default function PeriodPicker({ value, onChange }: Props) {
  return (
    <fieldset className={styles.period}>
      <legend>Période</legend>
      {PERIODS.map((p) => (
        <label key={p.days} className={styles.periodOpt}>
          <input type="radio" name="stats-period" value={p.days} checked={value === p.days} onChange={() => onChange(p.days)} />
          {/* Accessible name = visible label, completed (WCAG 2.5.3): "7 j (7 derniers jours)". */}
          <span className={styles.periodText}>
            {p.label}
            <span className="visually-hidden"> ({p.long})</span>
          </span>
        </label>
      ))}
    </fieldset>
  );
}
