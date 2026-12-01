import { useEffect, useRef, useState, type CSSProperties, type FormEvent } from 'react';

import { ApiError, hasCode } from '@/lib/api';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import type { CodeChallenge, VerifyBody } from '@/lib/types';
import { botText, CODE_LENGTH, codeDigits, fmtClock, fmtWait, isCompleteCode, sanitizeCode, secondsLeft } from './code';
import styles from './CodeStep.module.css';
import { messages } from './messages';
import WaitText from './WaitText';

/** Attempts allowed per code (beyond that, the bot cancels it). */
const MAX_ATTEMPTS = 3;

interface Props {
  /** "web": code requested from this page; "ts": code received by typing !login (!connexion). */
  mode: 'web' | 'ts';
  /** Chosen nickname (the one the bot recognised for a code requested here). */
  name: string;
  /** Code requested here; null in !login (!connexion) mode. */
  challenge: CodeChallenge | null;
  /** Arrival time of the bot's response (ms): start of the countdowns. */
  receivedAt: number;
  /** This code replaces a previous one ("Resend the code"). */
  resent: boolean;
  botName: string;
  onVerify: (body: VerifyBody) => Promise<void>;
  /** Requests a new code; the bot's error is propagated. */
  onResend: () => Promise<void>;
  /** Back to the nickname choice, with the message to show there. */
  onBack: (message?: string) => void;
  /** Switches to !login (!connexion) mode for the same nickname. */
  onUseTsCode: () => void;
}

/** Step 2: entering the code received as a private message in TeamSpeak. */
export default function CodeStep({ mode, name, challenge, receivedAt, resent, botName, onVerify, onResend, onBack, onUseTsCode }: Props) {
  const { lang } = useLang();
  const t = useT(messages);
  const common = useT(commonMessages);
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [sending, setSending] = useState(false);
  const [now, setNow] = useState(() => Date.now());
  /** Wrong codes already typed for this code. */
  const [misses, setMisses] = useState(0);
  /** Wait imposed by the bot (too many attempts): end timestamp in ms. */
  const [waitUntil, setWaitUntil] = useState(0);
  /** Bot message accompanying this wait, and announced delay (s). */
  const [waitMsg, setWaitMsg] = useState<{ text: string; secs: number } | null>(null);
  /** Last code sent: automatic validation does not send it a second time. */
  const sent = useRef('');
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, []);

  const web = mode === 'web' && challenge !== null;
  const expiresIn = web ? secondsLeft(receivedAt + challenge.expires_in * 1000, now) : null;
  const resendIn = web ? secondsLeft(receivedAt + challenge.resend_in * 1000, now) : 0;
  const waitIn = secondsLeft(waitUntil, now);
  const expired = expiresIn === 0;
  const exhausted = misses >= MAX_ATTEMPTS;
  const blocked = expired || exhausted || waitIn > 0;

  // Focus returns to the field when it becomes usable again (end of a wait).
  useEffect(() => {
    if (!blocked && !busy) inputRef.current?.focus();
  }, [blocked, busy]);

  /** Wait imposed by the bot: the message is shown with the remaining time, counting down. */
  function wait(msg: string, retryIn: number | undefined) {
    if (!retryIn) {
      setError(msg);
      return;
    }
    setWaitUntil(Date.now() + retryIn * 1000);
    setNow(Date.now());
    setWaitMsg({ text: msg, secs: retryIn });
    setError('');
  }

  async function verify(value: string) {
    const digits = codeDigits(value);
    if (digits.length !== CODE_LENGTH || busy || blocked) return;
    sent.current = value;
    setBusy(true);
    setError('');
    try {
      await onVerify(web ? { challenge: challenge.challenge, code: digits } : { name, code: digits });
      // Signed in: the sign-in page goes away.
    } catch (e) {
      const msg = e instanceof Error ? e.message : common.error;
      if (hasCode(e, 'expired')) {
        onBack(msg);
        return;
      }
      if (hasCode(e, 'bad_code')) {
        setMisses((m) => m + 1);
        setCode('');
        sent.current = '';
        setError(msg);
      } else if (hasCode(e, 'locked_out', 'rate_limited')) {
        wait(msg, e.retryIn);
      } else {
        setError(msg);
      }
      setBusy(false);
    }
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    if (!isCompleteCode(code)) {
      setError(t.codeDigits(CODE_LENGTH));
      return;
    }
    void verify(code);
  }

  async function resend() {
    setSending(true);
    setError('');
    try {
      await onResend();
    } catch (e) {
      const msg = e instanceof Error ? e.message : common.error;
      if (hasCode(e, 'locked_out', 'rate_limited')) wait(msg, e.retryIn);
      else {
        if (e instanceof ApiError && e.retryIn) setWaitUntil(Date.now() + e.retryIn * 1000);
        setError(msg);
      }
      setSending(false);
    }
  }

  // Automatic validation as soon as the 6th digit is typed: only a new code triggers sending, with
  // the `verify` from the latest render (current state).
  const verifyRef = useRef(verify);
  verifyRef.current = verify;
  useEffect(() => {
    if (isCompleteCode(code) && code !== sent.current) void verifyRef.current(code);
  }, [code]);

  let status = '';
  if (exhausted) status = web ? t.exhaustedWeb : t.exhaustedTs;
  else if (expired) status = t.expired;

  const pct = web && expiresIn !== null ? Math.round((expiresIn / Math.max(1, challenge.expires_in)) * 100) : 0;

  return (
    <form className={styles.step} onSubmit={submit} noValidate>
      <p className={styles.lead}>
        {web ? (
          <>
            {resent ? t.newCodeSent : ''}
            {t.codeSent}
          </>
        ) : (
          t.typeTsCode
        )}
      </p>
      <p className={styles.who}>
        <span aria-hidden="true" className="px-icon px-icon--utilisateur" />
        <span className={styles.whoName} title={name}>
          {name}
        </span>
        <button type="button" className="link-btn" onClick={() => onBack()}>
          {t.changeNickname}
        </button>
      </p>

      <label className={`field ${styles.field}`}>
        <span>{t.codeLabel}</span>
        <input
          ref={inputRef}
          className={`input ${styles.code}`}
          type="text"
          name="one-time-code"
          inputMode="numeric"
          autoComplete="one-time-code"
          pattern="[0-9 ]*"
          maxLength={CODE_LENGTH + 1}
          placeholder="000000"
          spellCheck={false}
          autoFocus
          disabled={busy || blocked}
          value={code}
          onChange={(e) => {
            setCode(sanitizeCode(e.target.value));
            if (error && !blocked) setError('');
          }}
        />
      </label>

      {web && expiresIn !== null && (
        <div className={styles.timer}>
          <span className="px-progress" style={{ '--pct': `${pct}%` } as CSSProperties} aria-hidden="true" />
          <span className={`small ${expired ? 'error' : 'muted'}`}>
            <span aria-hidden="true" className="px-icon px-icon--s px-icon--horloge" /> {expired ? t.expiredShort : t.expiresIn(fmtClock(expiresIn))}
          </span>
        </div>
      )}

      <p className={`error ${styles.error}`} role="alert">
        {!error && waitMsg && waitIn > 0 ? (
          <WaitText message={waitMsg.text} first={waitMsg.secs} left={waitIn} />
        ) : (
          botText(lang, error || status)
        )}
      </p>

      <button type="submit" className={`btn btn--primary ${styles.submit}`} disabled={busy || blocked || !isCompleteCode(code)}>
        {busy ? t.checking : waitIn > 0 ? t.waitIn(fmtWait(waitIn)) : t.enter}
      </button>
      {web && (
        <button type="button" className={`btn btn--ghost ${styles.resend}`} onClick={resend} disabled={sending || busy || resendIn > 0 || waitIn > 0}>
          {sending ? t.sending : resendIn > 0 ? t.resendIn(resendIn) : t.resend}
        </button>
      )}

      <details className={styles.help}>
        <summary>{t.noCode}</summary>
        <p>
          {t.helpBefore}
          <code>{t.helpCommand}</code>
          {t.helpMiddle(botName)}
        </p>
        {web && (
          <p>
            <button type="button" className="link-btn" onClick={onUseTsCode}>
              {t.gotCode}
            </button>
          </p>
        )}
      </details>
    </form>
  );
}
