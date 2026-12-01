import { useEffect, useRef, useState, type FormEvent } from 'react';

import { api, ApiError, hasCode } from '@/lib/api';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import type { CodeChallenge, VerifyBody } from '@/lib/types';
import { botText, fmtWait, secondsLeft } from './code';
import CodeStep from './CodeStep';
import { messages } from './messages';
import NameCombobox from './NameCombobox';
import styles from './TsLogin.module.css';
import WaitText from './WaitText';

type Step =
  | { kind: 'name' }
  | { kind: 'code'; mode: 'web'; challenge: CodeChallenge; at: number; resent: boolean }
  | { kind: 'code'; mode: 'ts'; name: string };

interface Props {
  botName: string;
  onLogin: (body: VerifyBody) => Promise<void>;
}

/** Sign-in through TeamSpeak: nickname choice (code sent as a private message), then code entry. */
export default function TsLogin({ botName, onLogin }: Props) {
  const { lang } = useLang();
  const t = useT(messages);
  const common = useT(commonMessages);
  const [step, setStep] = useState<Step>({ kind: 'name' });
  const [name, setName] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  /** Wait imposed by the bot before a new code request (timestamp in ms). */
  const [waitUntil, setWaitUntil] = useState(0);
  /** Bot message accompanying this wait, and announced delay (s). */
  const [waitMsg, setWaitMsg] = useState<{ text: string; secs: number } | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const nameRef = useRef<HTMLInputElement>(null);

  const waitIn = secondsLeft(waitUntil, now);
  useEffect(() => {
    if (waitUntil <= Date.now()) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [waitUntil]);

  /** Back to the nickname step, with an optional message (code expired…). */
  function back(message?: string) {
    setStep({ kind: 'name' });
    setError(message ?? '');
    setBusy(false);
  }

  // Focus returns to the nickname field when it reappears or becomes usable again.
  const onName = step.kind === 'name';
  useEffect(() => {
    if (onName && !busy) nameRef.current?.focus();
  }, [onName, busy]);

  function fail(e: unknown) {
    const msg = e instanceof Error ? e.message : common.error;
    if (e instanceof ApiError && e.retryIn) {
      setWaitUntil(Date.now() + e.retryIn * 1000);
      setNow(Date.now());
    }
    if (hasCode(e, 'locked_out', 'rate_limited') && e.retryIn) {
      // The delay in the message counts down along with the button's.
      setWaitMsg({ text: msg, secs: e.retryIn });
      setError('');
    } else {
      setError(msg);
    }
  }

  /** Requests a code; the error is propagated to the caller. */
  async function request(resent: boolean) {
    const c = await api.requestCode(name.trim());
    setError('');
    setStep({ kind: 'code', mode: 'web', challenge: c, at: Date.now(), resent });
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || waitIn > 0) return;
    if (!name.trim()) {
      setError(t.typeNickname);
      return;
    }
    setBusy(true);
    setError('');
    try {
      await request(false);
    } catch (err) {
      fail(err);
    } finally {
      setBusy(false);
    }
  }

  function switchToTsCode() {
    const n = step.kind === 'code' && step.mode === 'web' ? step.challenge.name : name.trim();
    if (!n) {
      setError(t.nicknameFirst);
      nameRef.current?.focus();
      return;
    }
    setError('');
    setStep({ kind: 'code', mode: 'ts', name: n });
  }

  if (step.kind === 'code') {
    const web = step.mode === 'web';
    return (
      <CodeStep
        key={web ? step.challenge.challenge : `ts:${step.name}`}
        mode={step.mode}
        name={web ? step.challenge.name : step.name}
        challenge={web ? step.challenge : null}
        receivedAt={web ? step.at : 0}
        resent={web && step.resent}
        botName={botName}
        onVerify={onLogin}
        onResend={() => request(true)}
        onBack={back}
        onUseTsCode={switchToTsCode}
      />
    );
  }

  return (
    <form className={styles.form} onSubmit={submit} noValidate>
      <NameCombobox id="ts-pseudo" value={name} onChange={setName} disabled={busy} autoFocus inputRef={nameRef} />
      <button type="submit" className={`btn btn--primary ${styles.submit}`} disabled={busy || waitIn > 0}>
        {busy ? t.sendingCode : waitIn > 0 ? t.getCodeIn(fmtWait(waitIn)) : t.getCode}
      </button>
      <p className={`error ${styles.error}`} role="alert">
        {error || !waitMsg || waitIn === 0 ? botText(lang, error) : <WaitText message={waitMsg.text} first={waitMsg.secs} left={waitIn} />}
      </p>
      <p className={styles.alt}>
        <button type="button" className="link-btn" onClick={switchToTsCode}>
          {t.gotCode}
        </button>
      </p>
    </form>
  );
}
