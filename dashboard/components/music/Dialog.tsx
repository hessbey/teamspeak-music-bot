// Modal dialogs (native <dialog> element: focus trap, Escape, focus returned to the originating
// button), styled as a nailed parchment poster. Four variants: confirmation, name input, a choice
// from a list, and a form with fields of its own.
import { useEffect, useId, useRef, useState, type FormEvent, type ReactNode } from 'react';

import { useLang } from '@/lib/i18n';
import styles from './Dialog.module.css';
import { Icon } from './icons';
import { messages } from './messages';

interface BaseProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children?: ReactNode;
}

function useModal(open: boolean, onClose: () => void) {
  const ref = useRef<HTMLDialogElement>(null);
  // onClose is often recreated on every render (the bot state changes every second): it goes
  // through a ref so that the "cancel" listener is only subscribed once.
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  });
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    const onCancel = (e: Event) => {
      e.preventDefault();
      closeRef.current();
    };
    d.addEventListener('cancel', onCancel);
    return () => d.removeEventListener('cancel', onCancel);
  }, []);
  return ref;
}

function Frame({
  open,
  onClose,
  children,
  describedBy,
  titleId,
}: BaseProps & { describedBy?: string; titleId: string }) {
  const ref = useModal(open, onClose);
  const downOnBackdrop = useRef(false);
  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby={titleId}
      aria-describedby={describedBy}
      onPointerDown={(e) => {
        downOnBackdrop.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        // Click on the backdrop (outside the poster): close.
        if (downOnBackdrop.current && e.target === e.currentTarget) onClose();
        downOnBackdrop.current = false;
      }}
    >
      <div className={`card card--parchemin px-clous ${styles.sheet}`}>{open && children}</div>
    </dialog>
  );
}

export function ConfirmDialog({
  open,
  title,
  message,
  confirmLabel,
  danger,
  onConfirm,
  onClose,
}: BaseProps & { message: ReactNode; confirmLabel: string; danger?: boolean; onConfirm: () => void }) {
  const t = messages[useLang().lang].dialog;
  const id = useId();
  return (
    <Frame open={open} title={title} onClose={onClose} titleId={`${id}-t`} describedBy={`${id}-d`}>
      <h2 id={`${id}-t`} className={`${styles.title} ${danger ? styles.titleDanger : ''}`}>
        {title}
      </h2>
      <div id={`${id}-d`} className={styles.text}>
        {message}
      </div>
      <div className={styles.actions}>
        <button type="button" className="btn btn--ghost" onClick={onClose} autoFocus>
          {t.cancel}
        </button>
        <button
          type="button"
          className="btn btn--primary"
          onClick={() => {
            onConfirm();
            onClose();
          }}
        >
          {confirmLabel}
        </button>
      </div>
    </Frame>
  );
}

export function PromptDialog({
  open,
  title,
  message,
  label,
  placeholder,
  submitLabel,
  initialValue = '',
  maxLength = 100,
  onSubmit,
  onClose,
}: BaseProps & {
  message?: ReactNode;
  label: string;
  placeholder?: string;
  submitLabel: string;
  initialValue?: string;
  maxLength?: number;
  /** Returns true if the operation succeeded (the dialog then closes). */
  onSubmit: (value: string) => Promise<boolean>;
}) {
  const t = messages[useLang().lang].dialog;
  const id = useId();
  const [value, setValue] = useState(initialValue);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setValue(initialValue);
      setBusy(false);
    }
  }, [open, initialValue]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const v = value.trim();
    if (!v || busy) return;
    setBusy(true);
    const ok = await onSubmit(v);
    setBusy(false);
    if (ok) onClose();
  }

  return (
    <Frame
      open={open}
      title={title}
      onClose={onClose}
      titleId={`${id}-t`}
      describedBy={message ? `${id}-d` : undefined}
    >
      <form onSubmit={submit} className={styles.form} aria-busy={busy}>
        <h2 id={`${id}-t`} className={styles.title}>
          {title}
        </h2>
        {message && (
          <div id={`${id}-d`} className={styles.text}>
            {message}
          </div>
        )}
        <label className="field">
          <span>{label}</span>
          <input
            className="input"
            type="text"
            value={value}
            maxLength={maxLength}
            placeholder={placeholder}
            onChange={(e) => setValue(e.target.value)}
            required
            autoFocus
            readOnly={busy}
          />
        </label>
        <div className={styles.actions}>
          <button type="button" className="btn btn--ghost" onClick={onClose}>
            {t.cancel}
          </button>
          <button type="submit" className="btn btn--primary" disabled={busy || !value.trim()}>
            {busy && <Icon name="sablier" className={styles.wait} />}
            {busy ? t.saving : submitLabel}
          </button>
        </div>
      </form>
    </Frame>
  );
}

export function SelectDialog({
  open,
  title,
  message,
  label,
  options,
  submitLabel,
  placeholder,
  onSubmit,
  onClose,
}: BaseProps & {
  message?: ReactNode;
  label: string;
  /** Choices, in display order. */
  options: { value: string; label: string }[];
  /** First line, chosen at opening: nothing is selected (nor can be submitted) until a real choice. */
  placeholder?: string;
  submitLabel: string;
  /** Returns true if the operation succeeded (the dialog then closes). */
  onSubmit: (value: string) => Promise<boolean>;
}) {
  const t = messages[useLang().lang].dialog;
  const id = useId();
  const [value, setValue] = useState('');
  const [busy, setBusy] = useState(false);
  const first = placeholder === undefined ? (options[0]?.value ?? '') : '';

  useEffect(() => {
    if (open) {
      setValue(first);
      setBusy(false);
    }
  }, [open, first]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!value || busy) return;
    setBusy(true);
    const ok = await onSubmit(value);
    setBusy(false);
    if (ok) onClose();
  }

  return (
    <Frame
      open={open}
      title={title}
      onClose={onClose}
      titleId={`${id}-t`}
      describedBy={message ? `${id}-d` : undefined}
    >
      <form onSubmit={submit} className={styles.form} aria-busy={busy}>
        <h2 id={`${id}-t`} className={styles.title}>
          {title}
        </h2>
        {message && (
          <div id={`${id}-d`} className={styles.text}>
            {message}
          </div>
        )}
        <label className="field">
          <span>{label}</span>
          <select className="select" value={value} onChange={(e) => setValue(e.target.value)} disabled={busy} autoFocus>
            {placeholder !== undefined && (
              <option value="" disabled>
                {placeholder}
              </option>
            )}
            {options.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
        <div className={styles.actions}>
          <button type="button" className="btn btn--ghost" onClick={onClose}>
            {t.cancel}
          </button>
          <button type="submit" className="btn btn--primary" disabled={busy || !value}>
            {busy && <Icon name="sablier" className={styles.wait} />}
            {busy ? t.saving : submitLabel}
          </button>
        </div>
      </form>
    </Frame>
  );
}

/** A form with fields of its own (`children`, given whether the form is busy), Cancel and a
 *  submit button. */
export function FormDialog({
  open,
  title,
  message,
  submitLabel,
  busyLabel,
  canSubmit,
  onSubmit,
  onClose,
  fields,
}: Omit<BaseProps, 'children'> & {
  message?: ReactNode;
  submitLabel: string;
  /** Submit button while the operation runs. */
  busyLabel?: string;
  canSubmit: boolean;
  /** Returns true if the operation succeeded (the dialog then closes). */
  onSubmit: () => Promise<boolean>;
  fields: (busy: boolean) => ReactNode;
}) {
  const t = messages[useLang().lang].dialog;
  const id = useId();
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) setBusy(false);
  }, [open]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!canSubmit || busy) return;
    setBusy(true);
    const ok = await onSubmit();
    setBusy(false);
    if (ok) onClose();
  }

  return (
    <Frame open={open} title={title} onClose={onClose} titleId={`${id}-t`} describedBy={message ? `${id}-d` : undefined}>
      <form onSubmit={submit} className={styles.form} aria-busy={busy}>
        <h2 id={`${id}-t`} className={styles.title}>
          {title}
        </h2>
        {message && (
          <div id={`${id}-d`} className={styles.text}>
            {message}
          </div>
        )}
        {fields(busy)}
        <div className={styles.actions}>
          <button type="button" className="btn btn--ghost" onClick={onClose}>
            {t.cancel}
          </button>
          <button type="submit" className="btn btn--primary" disabled={busy || !canSubmit}>
            {busy && <Icon name="sablier" className={styles.wait} />}
            {busy ? (busyLabel ?? t.saving) : submitLabel}
          </button>
        </div>
      </form>
    </Frame>
  );
}
