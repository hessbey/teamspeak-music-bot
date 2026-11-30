import { useEffect, useState, type FormEvent } from 'react';

import { api, ApiError } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';
import type { LoginInfo } from '@/lib/types';
import { frenchSpaces } from './login/code';
import TsLogin from './login/TsLogin';
import styles from './Login.module.css';

type Tab = 'ts' | 'password';

/** While sign-in through TeamSpeak is unavailable, the bot is polled again at this interval. */
const INFO_RETRY_MS = 10_000;

export default function Login() {
  const { login, loginTs, authMessage } = useBot();
  /** null during the first load. */
  const [info, setInfo] = useState<LoginInfo | null>(null);
  /** Tab chosen by the person, or set when the password is first shown; otherwise
   *  TeamSpeak. */
  const [chosen, setChosen] = useState<Tab | null>(null);

  useEffect(() => {
    let live = true;
    let t: ReturnType<typeof setTimeout> | undefined;
    // The password form is shown when TeamSpeak is unavailable: it stays on screen when TeamSpeak
    // comes back (only the "Par TeamSpeak" button is re-enabled), so as not to wipe ongoing input.
    const keepPassword = () => setChosen((c) => c ?? 'password');
    const load = () => {
      api
        .loginInfo()
        .then((i) => {
          if (!live) return;
          setInfo(i);
          if (!i.ts_login) {
            keepPassword();
            t = setTimeout(load, INFO_RETRY_MS);
          }
        })
        .catch((e: unknown) => {
          if (!live) return;
          const reason = e instanceof ApiError && e.status === 0 ? e.message : "La connexion par TeamSpeak n'est pas disponible.";
          // A response already received stays displayed; otherwise the TeamSpeak tab is disabled.
          setInfo((prev) => prev ?? { ts_login: false, reason, bot_name: DEFAULT_BOT_NAME });
          keepPassword();
          t = setTimeout(load, INFO_RETRY_MS);
        });
    };
    load();
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, []);

  const tsOff = info !== null && !info.ts_login;
  const tab: Tab | null = info === null ? null : tsOff ? 'password' : (chosen ?? 'ts');
  const botName = info?.bot_name || DEFAULT_BOT_NAME;

  return (
    <main className={styles.wrap}>
      {/* Tavern sign, hanging from two chains. */}
      <section className={`card px-clous ${styles.card}`} aria-labelledby="login-title">
        <span className={styles.chains} aria-hidden="true" />
        <div className={styles.crest} aria-hidden="true" />
        <h1 id="login-title" className={styles.title}>
          {botName}
        </h1>
        <p className={styles.sub}>Tableau de bord</p>
        {authMessage && (
          <p className={`banner ${styles.notice}`} role="status">
            {frenchSpaces(authMessage)}
          </p>
        )}
        <p className={styles.hello}>
          {tab === 'password'
            ? "Bienvenue à la taverne ! Ton mot de passe, et la porte s'ouvre."
            : "Bienvenue à la taverne ! Ton pseudo TeamSpeak, un code, et la porte s'ouvre."}
        </p>

        <div className={styles.tabs} role="group" aria-label="Façon de se connecter">
          <button
            type="button"
            className={`btn btn--ghost ${styles.tab}`}
            aria-pressed={tab === 'ts'}
            disabled={tsOff}
            onClick={() => setChosen('ts')}
          >
            Par TeamSpeak
          </button>
          <button
            type="button"
            className={`btn btn--ghost ${styles.tab}`}
            aria-pressed={tab === 'password'}
            onClick={() => setChosen('password')}
          >
            Mot de passe
          </button>
        </div>
        {tsOff && info.reason && <p className={`small muted ${styles.reason}`}>{frenchSpaces(info.reason)}</p>}

        {tab === null && (
          <p className={`muted ${styles.loading}`} aria-busy="true">
            Le crieur se renseigne<span className="px-anim-clignote">…</span>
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
      setError(err instanceof Error ? err.message : 'Erreur');
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className={styles.form} onSubmit={submit}>
      <label className="field">
        <span>Mot de passe administrateur</span>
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
        {busy ? 'Ouverture…' : 'Entrer'}
      </button>
      <p className={`error ${styles.error}`} role="alert">
        {frenchSpaces(error)}
      </p>
    </form>
  );
}
