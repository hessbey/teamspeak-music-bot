// Fields of the settings form (label, help, error, locked field, "modifié" marker).
import { useId, useState, type CSSProperties, type KeyboardEvent, type ReactNode, type Ref } from 'react';

import { IconEye, IconLock, IconWarn } from './icons';
import type { Secret } from './model';
import s from './Fields.module.css';

export interface FieldState {
  modified?: boolean;
  error?: string;
  /** Name of the environment variable that sets this field. */
  lockedBy?: string | null;
}

interface A11y {
  id: string;
  'aria-describedby'?: string;
  'aria-invalid'?: true;
  disabled?: boolean;
}

const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(' ');

interface FieldProps {
  label: ReactNode;
  hint?: ReactNode;
  state?: FieldState;
  /** Spans the full width of the grid. */
  wide?: boolean;
  /** Element shown to the right of the label (counter, badge…). */
  aside?: ReactNode;
  /** Hint while typing (neither error nor help), e.g. "saisis la valeur". */
  notice?: ReactNode;
  children: (a: A11y) => ReactNode;
}

export function Field({ label, hint, state = {}, wide, aside, notice, children }: FieldProps) {
  const id = useId();
  const hintId = `${id}-aide`;
  const errId = `${id}-err`;
  const lockId = `${id}-verrou`;
  const noticeId = `${id}-indic`;
  const describedBy = [state.error && errId, notice && noticeId, state.lockedBy && lockId, hint && hintId].filter(Boolean).join(' ');
  return (
    <div className={cx(s.field, wide && s.wide, state.modified && s.modified, state.error && s.invalid)}>
      <div className={s.labelRow}>
        <label htmlFor={id} className={s.label}>
          {label}
        </label>
        {state.modified && <span className={s.modTag}>modifié</span>}
        {aside && <span className={s.aside}>{aside}</span>}
      </div>
      {children({
        id,
        'aria-describedby': describedBy || undefined,
        'aria-invalid': state.error ? true : undefined,
        disabled: !!state.lockedBy || undefined,
      })}
      {state.lockedBy && (
        <p className={s.locked} id={lockId}>
          <IconLock />
          <span>
            Fixé par une variable d&apos;environnement : <code>{state.lockedBy}</code>
          </span>
        </p>
      )}
      {state.error && (
        <p className={s.error} id={errId}>
          <IconWarn /> {state.error}
        </p>
      )}
      {notice && (
        <p className={s.notice} id={noticeId} aria-live="polite">
          {notice}
        </p>
      )}
      {hint && (
        <p className={s.hint} id={hintId}>
          {hint}
        </p>
      )}
    </div>
  );
}

// ---------- Text ----------

interface TextProps {
  label: ReactNode;
  hint?: ReactNode;
  state?: FieldState;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  wide?: boolean;
  maxLength?: number;
  /** Shows "n / max". */
  counter?: number;
  inputMode?: 'text' | 'url' | 'numeric';
  mono?: boolean;
  /** Suggestions (id of a <datalist>). */
  list?: string;
}

export function TextField({ label, hint, state, value, onChange, placeholder, wide, maxLength, counter, inputMode, mono, list }: TextProps) {
  const len = [...value.trim()].length;
  return (
    <Field
      label={label}
      hint={hint}
      state={state}
      wide={wide}
      aside={counter ? <span className={cx(s.counter, len > counter && s.over)}>{`${len} / ${counter}`}</span> : undefined}
    >
      {(a) => (
        <input
          {...a}
          className={cx('input', mono && s.mono)}
          type="text"
          value={value}
          placeholder={placeholder}
          maxLength={maxLength}
          inputMode={inputMode}
          list={list}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
        />
      )}
    </Field>
  );
}

// ---------- Number ----------

interface NumberProps {
  label: ReactNode;
  hint?: ReactNode;
  state?: FieldState;
  value: string;
  onChange: (v: string) => void;
  min: number;
  max: number;
  unit?: string;
  wide?: boolean;
}

/** Integer typed as text: the mouse wheel does not change it by accident while scrolling the
 *  page. The up and down arrows adjust the value (Shift: by 10). */
export function NumberField({ label, hint, state, value, onChange, min, max, unit, wide }: NumberProps) {
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    const cur = /^\s*\d+\s*$/.test(value) ? Number.parseInt(value, 10) : min;
    const step = (e.shiftKey ? 10 : 1) * (e.key === 'ArrowUp' ? 1 : -1);
    onChange(String(Math.min(max, Math.max(min, cur + step))));
  };
  return (
    <Field label={label} hint={hint} state={state} wide={wide}>
      {(a) => (
        <div className={s.affix}>
          <input
            {...a}
            className={cx('input', s.number)}
            type="text"
            inputMode="numeric"
            pattern="[0-9]*"
            autoComplete="off"
            value={value}
            onKeyDown={onKeyDown}
            onChange={(e) => onChange(e.target.value)}
          />
          {unit && (
            <span className={s.unit} aria-hidden="true">
              {unit}
            </span>
          )}
        </div>
      )}
    </Field>
  );
}

// ---------- List (one value per line) ----------

interface LinesProps {
  label: ReactNode;
  hint?: ReactNode;
  state?: FieldState;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  rows?: number;
  /** Word for the counter, e.g. ['réseau', 'réseaux']. */
  noun?: [string, string];
  wide?: boolean;
  notice?: ReactNode;
  inputRef?: Ref<HTMLTextAreaElement>;
  onFocus?: () => void;
  onBlur?: () => void;
}

export function LinesField({ label, hint, state, value, onChange, placeholder, rows = 4, noun, wide = true, notice, inputRef, onFocus, onBlur }: LinesProps) {
  const all = value.split(/\r?\n/);
  const n = all.filter((l) => l.trim()).length;
  // Grows with the content (up to 14 lines) so that the line being typed stays visible.
  const shown = Math.max(rows, Math.min(14, all.length + 1));
  return (
    <Field
      label={label}
      hint={hint}
      state={state}
      wide={wide}
      notice={notice}
      aside={noun ? <span className={s.counter}>{n === 0 ? 'aucun' : `${n} ${n > 1 ? noun[1] : noun[0]}`}</span> : undefined}
    >
      {(a) => (
        <textarea
          {...a}
          ref={inputRef}
          onFocus={onFocus}
          onBlur={onBlur}
          className={cx('textarea', s.textarea)}
          rows={shown}
          value={value}
          placeholder={placeholder}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          wrap="off"
          onChange={(e) => onChange(e.target.value)}
        />
      )}
    </Field>
  );
}

// ---------- Secret (password, key) ----------

interface SecretProps {
  label: ReactNode;
  hint?: ReactNode;
  state?: FieldState;
  /** A secret is currently stored. */
  has: boolean;
  value: Secret;
  onChange: (v: Secret) => void;
  /** What is removed, for the button's accessible name (e.g. "le mot de passe du serveur"). */
  what: string;
}

/** "le mot de passe" → "du mot de passe" (French contraction of "de le"). */
const ofThe = (what: string) => what.replace(/^le /, 'du ').replace(/^la /, 'de la ').replace(/^les /, 'des ').replace(/^l[’']/, 'de l’');

export function SecretField({ label, hint, state = {}, has, value, onChange, what }: SecretProps) {
  const [show, setShow] = useState(false);
  const locked = !!state.lockedBy;
  let status: ReactNode;
  if (value.remove) status = <span className={cx('badge', s.badgeRemove)}>sera retiré</span>;
  else if (value.value) status = <span className="badge">{has ? 'sera remplacé' : 'nouveau'}</span>;
  else if (has) status = <span className="badge badge--ok">défini</span>;
  else status = <span className={cx('badge', s.badgeNone)}>aucun</span>;

  return (
    <Field label={label} hint={hint} state={{ ...state, modified: false }} aside={status}>
      {(a) => (
        <div className={s.secretRow}>
          <input
            {...a}
            className={cx('input', s.grow)}
            type={show ? 'text' : 'password'}
            autoComplete="new-password"
            autoCapitalize="off"
            spellCheck={false}
            disabled={locked || value.remove}
            value={value.remove ? '' : value.value}
            placeholder={
              locked
                ? 'Non modifiable ici'
                : value.remove
                  ? 'Sera retiré à l’enregistrement'
                  : has
                    ? 'Laisse vide pour ne pas changer'
                    : 'Aucun : laisse vide si inutile'
            }
            onChange={(e) => onChange({ value: e.target.value, remove: false })}
          />
          <button
            type="button"
            className={cx('btn btn--icon btn--ghost', s.eye)}
            onClick={() => setShow((v) => !v)}
            aria-pressed={show}
            aria-label={show ? `Masquer la saisie (${what})` : `Afficher la saisie (${what})`}
            title={show ? 'Masquer la saisie' : 'Afficher la saisie'}
            disabled={locked || value.remove}
          >
            <IconEye off={show} />
          </button>
          {has && !locked && (
            <button
              type="button"
              className={cx('btn btn--small', value.remove ? 'btn--ghost' : 'btn--danger', s.secretBtn)}
              onClick={() => onChange({ value: '', remove: !value.remove })}
              aria-label={value.remove ? `Annuler le retrait ${ofThe(what)}` : `Retirer ${what}`}
            >
              {value.remove ? 'Annuler le retrait' : 'Retirer'}
            </button>
          )}
        </div>
      )}
    </Field>
  );
}

// ---------- Switch ----------

interface ToggleProps {
  label: ReactNode;
  hint?: ReactNode;
  checked: boolean;
  onChange: (v: boolean) => void;
  modified?: boolean;
  /** The setting has no effect for now (explanatory text). */
  inert?: ReactNode;
  /** Read-only (the reason is given in `inert`). */
  disabled?: boolean;
}

export function Toggle({ label, hint, checked, onChange, modified, inert, disabled }: ToggleProps) {
  const id = useId();
  return (
    <label className={cx(s.toggle, modified && s.modified, !!inert && s.inert)} htmlFor={id}>
      <span className={s.toggleText}>
        <span className={s.toggleLabel}>
          <span id={`${id}-l`}>{label}</span>
          {modified && (
            <span className={s.modTag} aria-hidden="true">
              modifié
            </span>
          )}
        </span>
        {hint && (
          <span className={s.hint} id={`${id}-h`}>
            {hint}
          </span>
        )}
        {inert && (
          <span className={s.inertNote} id={`${id}-i`}>
            {inert}
          </span>
        )}
      </span>
      <input
        id={id}
        type="checkbox"
        role="switch"
        className={s.switchInput}
        checked={checked}
        disabled={disabled}
        aria-labelledby={`${id}-l`}
        aria-describedby={[hint && `${id}-h`, inert && `${id}-i`].filter(Boolean).join(' ') || undefined}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className={s.track} aria-hidden="true">
        <span className={s.trackOn}>oui</span>
        <span className={s.trackOff}>non</span>
        <span className={s.knob} />
      </span>
    </label>
  );
}

// ---------- Slider ----------

interface SliderProps {
  label: ReactNode;
  hint?: ReactNode;
  value: number;
  onChange: (v: number) => void;
  min: number;
  max: number;
  step?: number;
  format: (v: number) => string;
  modified?: boolean;
  presets?: { value: number; label: string }[];
}

export function Slider({ label, hint, value, onChange, min, max, step = 1, format, modified, presets }: SliderProps) {
  const id = useId();
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <div className={cx(s.field, modified && s.modified)}>
      <div className={s.labelRow}>
        <label htmlFor={id} className={s.label}>
          {label}
        </label>
        {modified && <span className={s.modTag}>modifié</span>}
        <output htmlFor={id} className={s.value}>
          {format(value)}
        </output>
      </div>
      <input
        id={id}
        type="range"
        className={cx('px-range', s.range)}
        style={{ '--pct': `${pct}%` } as CSSProperties}
        min={min}
        max={max}
        step={step}
        value={value}
        aria-valuetext={format(value)}
        aria-describedby={hint ? `${id}-h` : undefined}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      {presets && (
        <div className={s.presets} role="group" aria-label="Valeurs suggérées">
          {presets.map((p) => (
            <button
              key={p.value}
              type="button"
              className={cx('btn btn--small', s.chip)}
              aria-pressed={p.value === value}
              onClick={() => onChange(p.value)}
            >
              {p.label}
            </button>
          ))}
        </div>
      )}
      {hint && (
        <p className={s.hint} id={`${id}-h`}>
          {hint}
        </p>
      )}
    </div>
  );
}

// ---------- Miscellaneous ----------

interface ChipProps {
  children: ReactNode;
  onClick: () => void;
  pressed?: boolean;
  title?: string;
  label?: string;
}

export function Chip({ children, onClick, pressed, title, label }: ChipProps) {
  return (
    <button type="button" className={cx('btn btn--small', s.chip)} onClick={onClick} aria-pressed={pressed} title={title} aria-label={label}>
      {children}
    </button>
  );
}

export function Grid({ children, cols = 2 }: { children: ReactNode; cols?: 2 | 3 }) {
  return <div className={cx(s.grid, cols === 3 && s.grid3)}>{children}</div>;
}

export function Toggles({ children }: { children: ReactNode }) {
  return <div className={s.toggles}>{children}</div>;
}

/** Information box (note, warning, success). */
export function Note({ tone = 'info', icon, children }: { tone?: 'info' | 'warn' | 'ok' | 'danger'; icon?: ReactNode; children: ReactNode }) {
  return (
    <div className={cx(s.note, s[`note_${tone}`])}>
      {icon && <span className={s.noteIcon}>{icon}</span>}
      <div className={s.noteBody}>{children}</div>
    </div>
  );
}

export function SubTitle({ children }: { children: ReactNode }) {
  return <h3 className={s.subTitle}>{children}</h3>;
}
