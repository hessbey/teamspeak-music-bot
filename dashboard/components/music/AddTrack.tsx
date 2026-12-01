// "Ajouter" card: link (YouTube, Spotify, Apple Music, SoundCloud…) or search, to add at the end
// of the queue or to play right after the current track.
import Link from 'next/link';
import { useId, useRef, useState, type FormEvent } from 'react';

import { useBot } from '@/lib/bot';
import { useLang } from '@/lib/i18n';
import { disabledReason } from '@/lib/perm';
import styles from './AddTrack.module.css';
import { Icon } from './icons';
import { messages } from './messages';
import { useMotionPrefs } from './motion';
import { describeInput } from './title';

export default function AddTrack() {
  const { act, state } = useBot();
  const { lang } = useLang();
  // Adding refused (outside the bot's channel, game in progress…): everything stays visible, disabled.
  const denied = state ? disabledReason(lang, state, 'control') : null;
  const { rich } = useMotionPrefs();
  const t = messages[lang].add;
  const id = useId();
  const [query, setQuery] = useState('');
  const [busy, setBusy] = useState<'append' | 'next' | null>(null);
  const [done, setDone] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const source = describeInput(lang, query);

  async function add(next: boolean) {
    const q = query.trim();
    if (!q || busy || denied) return;
    setBusy(next ? 'next' : 'append');
    const ok = await act({ action: 'play', query: q, next });
    setBusy(null);
    if (ok) {
      setQuery('');
      setDone((d) => d + 1);
    }
    inputRef.current?.focus();
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    add(false);
  }

  return (
    <section className={`card ${styles.card}`} aria-labelledby={`${id}-t`}>
      <h2 id={`${id}-t`} className="card-title">
        {t.title}
      </h2>
      <form onSubmit={submit} className={styles.form} aria-busy={busy !== null}>
        <label className={styles.label} htmlFor={`${id}-q`}>
          {t.label}
        </label>
        <div className={styles.inputWrap}>
          <span className={styles.inputIcon} aria-hidden="true">
            <Icon name={source && source.kind !== 'search' ? 'lien' : 'loupe'} />
          </span>
          <input
            ref={inputRef}
            id={`${id}-q`}
            className={`input ${styles.input}`}
            type="text"
            inputMode="search"
            enterKeyHint="send"
            autoComplete="off"
            spellCheck={false}
            placeholder={t.placeholder}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            readOnly={busy !== null}
            disabled={!!denied}
            title={denied ?? undefined}
            aria-describedby={`${id}-h`}
            maxLength={500}
          />
        </div>
        <div className={styles.footer}>
          <p id={`${id}-h`} className={styles.hint}>
            <span key={denied ?? source?.label ?? 'aide'} className={`${styles.hintInner} ${rich && source && !denied ? styles.pop : ''}`}>
              {denied ? (
                denied
              ) : source ? (
                source.kind === 'search' ? (
                  <>
                    <span className={`px-chip ${styles.src}`}>{source.label}</span>
                    {t.firstResult}
                  </>
                ) : (
                  <>
                    {t.recognized}
                    <span className={`px-chip ${styles.src} ${styles[source.kind] ?? ''}`}>{source.label}</span>
                  </>
                )
              ) : (
                t.help
              )}
            </span>
          </p>
          <div className={styles.actions}>
            <button type="submit" className="btn btn--primary" disabled={!query.trim() || busy !== null || !!denied} title={denied ?? undefined}>
              <Icon name={busy === 'append' ? 'sablier' : 'plus'} className={busy === 'append' ? styles.wait : ''} />
              {t.append}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => add(true)}
              disabled={!query.trim() || busy !== null || !!denied}
              title={denied ?? undefined}
            >
              <Icon name={busy === 'next' ? 'sablier' : 'ensuite'} className={busy === 'next' ? styles.wait : ''} />
              {t.next}
            </button>
          </div>
        </div>
        <span className="visually-hidden" role="status">
          {busy ? t.adding : ''}
        </span>
      </form>
      {done > 0 && rich && (
        <span key={done} className={styles.hop} aria-hidden="true">
          <Icon name="note" />
        </span>
      )}
      <p className={styles.more}>
        {t.moreBefore}
        <Link href="/playlists">{t.moreLink}</Link>
        {t.moreAfter}
      </p>
    </section>
  );
}
