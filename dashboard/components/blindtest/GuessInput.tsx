// Answer field: a single field, Enter to submit. Whatever is found clears the field and shows up
// as notifications ("+128 · Titre (1er)"); a guess with nothing new keeps the text selected and
// shakes the field (or says "Déjà trouvé").
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';

import { api, hasCode } from '@/lib/api';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import type { BlindPhase, BlindSlot } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { featCount, foundNotice, guessBlocked } from './model';

interface Props {
  phase: BlindPhase;
  round: number;
  slots: BlindSlot[];
  /** Why I cannot play (outside the channel…), null if I can. */
  denied: string | null;
  /** After a guess accepted by the bot: poll right away. */
  onAnswered: () => void;
}

interface Notice {
  id: number;
  text: string;
}

const NOTICE_MS = 2600;
const SHAKE: Keyframe[] = [
  { transform: 'translateX(0)' },
  { transform: 'translateX(-8px)' },
  { transform: 'translateX(8px)' },
  { transform: 'translateX(-4px)' },
  { transform: 'translateX(0)' },
];
const MAX_LEN = 80;

export default function GuessInput({ phase, round, slots, denied, onAnswered }: Props) {
  const id = useId();
  const { lang } = useLang();
  const t = useT(messages).guess;
  const common = useT(commonMessages);
  const input = useRef<HTMLInputElement>(null);
  const [text, setText] = useState('');
  const [msg, setMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notices, setNotices] = useState<Notice[]>([]);
  const noticeId = useRef(0);

  // New round: the previous round's messages no longer make sense.
  useEffect(() => {
    setMsg(null);
  }, [round, phase]);

  function notify(lines: string[]) {
    const added = lines.map((t) => ({ id: ++noticeId.current, text: t }));
    setNotices((n) => [...n.slice(-4), ...added]);
    const ids = new Set(added.map((a) => a.id));
    setTimeout(() => setNotices((n) => n.filter((x) => !ids.has(x.id))), NOTICE_MS);
  }

  /** Nothing new: text kept and selected; without a message, a small pixel shake (four
     *  steps), unless animations are off. */
  function miss(message: string | null) {
    setMsg(message);
    const el = input.current;
    if (!el) return;
    el.focus();
    el.select();
    if (!message && document.documentElement.dataset.motion !== 'off' && typeof el.animate === 'function') {
      el.animate(SHAKE, { duration: 280, easing: 'steps(4, end)' });
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const sent = text.trim();
    if (!sent || busy || denied) return;
    const blocked = guessBlocked(lang, phase, slots);
    if (blocked) {
      setMsg(blocked);
      return;
    }
    setBusy(true);
    try {
      const r = await api.blindGuess(sent);
      if (r.found.length) {
        const feats = featCount(slots);
        notify(r.found.map((f) => foundNotice(lang, f, feats)));
        setMsg(r.round_done ? t.everything : null);
        // The player may have kept typing while the guess was sent: only the sent text is cleared.
        setText((t) => (t.trim() === sent ? '' : t));
      } else if (r.already.length) {
        miss(t.already);
      } else {
        miss(null);
      }
      onAnswered();
    } catch (err) {
      // Slow down!, no more guesses, round over…: short message below the field.
      if (hasCode(err, 'rate_limited', 'not_round', 'invalid', 'no_game', 'not_player', 'not_in_channel')) miss(err.message);
      else miss(err instanceof Error ? err.message : common.error);
      if (hasCode(err, 'not_round', 'no_game', 'not_player')) onAnswered();
    } finally {
      setBusy(false);
      input.current?.focus();
    }
  }

  const hintId = `${id}-h`;
  const msgId = `${id}-m`;
  return (
    <form className={styles.guess} onSubmit={submit} aria-busy={busy}>
      <ul className={styles.notices} aria-live="polite" aria-label={t.noticesLabel}>
        {notices.map((n) => (
          <li key={n.id} className={styles.notice}>
            {n.text}
          </li>
        ))}
      </ul>
      <label className={styles.guessLabel} htmlFor={`${id}-q`}>
        {t.label}
      </label>
      <div className={styles.guessRow}>
        <input
          ref={input}
          id={`${id}-q`}
          className={`input ${styles.guessInput}`}
          type="text"
          enterKeyHint="send"
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          maxLength={MAX_LEN}
          value={text}
          onChange={(e) => setText(e.target.value)}
          disabled={!!denied}
          title={denied ?? undefined}
          placeholder={denied ? undefined : t.placeholder}
          aria-describedby={`${hintId} ${msgId}`}
          autoFocus={!denied}
        />
        <button type="submit" className="btn btn--primary" disabled={!!denied || !text.trim()} title={denied ?? undefined}>
          {t.send}
        </button>
      </div>
      <p id={msgId} className={styles.guessMsg} role="status">
        {msg}
      </p>
      <p id={hintId} className={styles.guessHint}>
        {denied ?? t.hint}
      </p>
    </form>
  );
}
