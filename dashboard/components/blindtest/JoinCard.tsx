// Sign-up for the current game (game nickname prefilled), or nickname change before the first
// round.
import { useId, useState, type FormEvent } from 'react';

import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { NAME_MAX, compactName, nameProblem } from './model';

interface Props {
  suggested: string;
  /** "join": not signed up yet; "rename": new nickname before round 1. */
  mode: 'join' | 'rename';
  /** Why I cannot play, null if I can. */
  denied: string | null;
  onDone: () => void;
  onCancel?: () => void;
}

export default function JoinCard({ suggested, mode, denied, onDone, onCancel }: Props) {
  const { toast } = useBot();
  const { lang } = useLang();
  const t = useT(messages).join;
  const common = useT(commonMessages);
  const id = useId();
  const [name, setName] = useState(suggested);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || denied) return;
    const problem = nameProblem(lang, name);
    if (problem) {
      setError(problem);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const r = await api.blindJoin(compactName(name));
      if (r.message) toast(r.message);
      onDone();
    } catch (err) {
      setError(err instanceof Error ? err.message : common.error);
    } finally {
      setBusy(false);
    }
  }

  const join = mode === 'join';
  return (
    <section className={`card ${join ? 'card--parchemin px-clous' : ''} ${styles.join}`} aria-labelledby={`${id}-t`}>
      <h2 className="card-title" id={`${id}-t`}>
        {join ? t.title : t.rename}
      </h2>
      {join && <p className={styles.joinText}>{t.text}</p>}
      <form className={styles.joinForm} onSubmit={submit} aria-busy={busy}>
        <label className="field">
          <span>{t.nickname}</span>
          <input
            className="input"
            type="text"
            value={name}
            maxLength={NAME_MAX * 2}
            autoComplete="off"
            spellCheck={false}
            onChange={(e) => setName(e.target.value)}
            disabled={!!denied}
            title={denied ?? undefined}
            aria-invalid={error ? true : undefined}
            aria-describedby={`${id}-e`}
            required
          />
        </label>
        <div className={styles.joinActions}>
          <button type="submit" className="btn btn--primary" disabled={busy || !!denied || !name.trim()} title={denied ?? undefined}>
            {busy ? t.joining : join ? t.join : t.change}
          </button>
          {onCancel && (
            <button type="button" className="btn btn--ghost" onClick={onCancel}>
              {t.cancel}
            </button>
          )}
        </div>
      </form>
      <p id={`${id}-e`} className={error ? `error ${styles.formError}` : styles.formHint} role={error ? 'alert' : undefined}>
        {error ?? denied ?? ''}
      </p>
    </section>
  );
}
