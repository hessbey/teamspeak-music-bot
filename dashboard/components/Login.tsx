import { useEffect, useState, type FormEvent } from 'react';

import { api, ApiError } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import type { LoginInfo } from '@/lib/types';
import { botText } from './login/code';
import { messages } from './login/messages';
import TsLogin from './login/TsLogin';
import styles from './Login.module.css';

type Tab = 'ts' | 'password';

/** While sign-in through TeamSpeak is unavailable, the bot is polled again at this interval. */
const INFO_RETRY_MS = 10_000;

export default function Login() {
  const { login, loginTs, authMessage } = useBot();
  const { lang } = useLang();
  const t = useT(messages);
  /** null during the first load. */
  const [info, setInfo] = useState<LoginInfo | null>(null);
  /** The bot could not be asked (no answer yet): TeamSpeak is shown as unavailable, with the
   *  network error if there is one, otherwise a generic reason in the viewer's language. */
  const [unreachable, setUnreachable] = useState(false);
  /** Tab chosen by the person, or set when the password is first shown; otherwise
   *  TeamSpeak. */
  const [chosen, setChosen] = useState<Tab | null>(null);

  useEffect(() => {
    let live = true;
    let t: ReturnType<typeof setTimeout> | undefined;
    /** A response from the bot was received: it stays displayed when a later request fails. */
    let received = false;
    // The password form is shown when TeamSpeak is unavailable: it stays on screen when TeamSpeak
    // comes back (only the "With TeamSpeak" button is re-enabled), so as not to wipe ongoing input.
    const keepPassword = () => setChosen((c) => c ?? 'password');
    const load = () => {
      api
        .loginInfo()
        .then((i) => {
          if (!live) return;
          received = true;
          setInfo(i);
          setUnreachable(false);
          if (!i.ts_login) {
            keepPassword();
            t = setTimeout(load, INFO_RETRY_MS);
          }
        })
        .catch((e: unknown) => {
          if (!live) return;
          const reason = e instanceof ApiError && e.status === 0 ? e.message : null;
          // A response already received stays displayed; otherwise the TeamSpeak tab is disabled.
          if (!received) {
            setInfo({ ts_login: false, reason, bot_name: DEFAULT_BOT_NAME });
            setUnreachable(true);
          }
          keepPassword();
          t = setTimeout(load, INFO_RETRY_MS);
        });
    };
    load();
    return () => {
      live = false;
      clearTimeout(t);
    };
    // Asked again when the viewer's language changes: the unavailability reason is written by the
    // bot in the language of the request (the first request may leave before the language is
    // known, and the EN/FR switch changes it).
  }, [lang]);

  const tsOff = info !== null && !info.ts_login;
  const tab: Tab | null = info === null ? null : tsOff ? 'password' : (chosen ?? 'ts');
  const botName = info?.bot_name || DEFAULT_BOT_NAME;
  const reason = info?.reason ?? (unreachable ? t.tsUnavailable : null);

  return (
    <main className={styles.wrap}>
      {/* Tavern sign, hanging from two chains. */}
      <section className={`card px-clous ${styles.card}`} aria-labelledby="login-title">
        <span className={styles.chains} aria-hidden="true" />
        <div className={styles.crest} aria-hidden="true" />
        <h1 id="login-title" className={styles.title}>
          {botName}
        </h1>
        <p className={styles.sub}>{t.subtitle}</p>
        {authMessage && (
          <p className={`banner ${styles.notice}`} role="status">
            {botText(lang, authMessage)}
          </p>
        )}
        <p className={styles.hello}>
          {tab === 'password' ? t.helloPassword : t.helloTs}
        </p>

        <div className={styles.tabs} role="group" aria-label={t.tabs}>
          <button
            type="button"
            className={`btn btn--ghost ${styles.tab}`}
            aria-pressed={tab === 'ts'}
            disabled={tsOff}
            onClick={() => setChosen('ts')}
          >
            {t.tabTs}
          </button>
          <button
            type="button"
            className={`btn btn--ghost ${styles.tab}`}
            aria-pressed={tab === 'password'}
            onClick={() => setChosen('password')}
          >
            {t.tabPassword}
          </button>
        </div>
        {tsOff && reason && <p className={`small muted ${styles.reason}`}>{botText(lang, reason)}</p>}

        {tab === null && (
          <p className={`muted ${styles.loading}`} aria-busy="true">
            {t.loading}
            <span className="px-anim-clignote">…</span>
          </p>
        )}
        {tab === 'ts' && <TsLogin botName={botName} onLogin={loginTs} />}
        {tab === 'password' && <PasswordForm onLogin={login} />}
      </section>
    </main>
  );
}

/** Sign-in with the administrator password. */
function PasswordForm({ onLogin }: { onLogin: (password: string) => Promise<void> }) {
  const { lang } = useLang();
  const t = useT(messages);
  const common = useT(commonMessages);
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError('');
    try {
      await onLogin(password);
      setPassword('');
    } catch (err) {
      setError(err instanceof Error ? err.message : common.error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className={styles.form} onSubmit={submit}>
      <label className="field">
        <span>{t.passwordLabel}</span>
        <input
          className="input"
          type="password"
          name="password"
          autoComplete="current-password"
          required
          autoFocus
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />
      </label>
      <button type="submit" className={`btn btn--primary ${styles.submit}`} disabled={busy}>
        {busy ? t.opening : t.enter}
      </button>
      <p className={`error ${styles.error}`} role="alert">
        {botText(lang, error)}
      </p>
    </form>
  );
}
