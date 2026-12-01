// Controls for the game starter (and administrators): "Passer" (or "C'est parti" in the lobby)
// and "Arrêter la partie", with confirmation.
import { useState } from 'react';

import { ConfirmDialog } from '@/components/music/Dialog';
import { api, hasCode } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { commonMessages, useT } from '@/lib/i18n';
import type { BlindView } from '@/lib/types';
import styles from './BlindTest.module.css';
import { displaySeconds } from './clock';
import { messages } from './messages';
import { skipTooLate, skipWait } from './model';

interface Props {
  /** `phase` / `phase_ends_at`: displayed phase and its end (which may run ahead of the bot's). */
  view: Pick<BlindView, 'phase' | 'round' | 'phase_ends_at' | 'first_ready' | 'skip_available_at'>;
  /** Bot time estimated now (Unix ms). */
  serverNow: number;
  /** After an accepted command: poll right away. */
  onDone: () => void;
}

/** Label of the "Passer" button depending on the phase. */
function skipLabel(t: (typeof messages)['en']['controls'], view: Props['view']): string {
  if (view.phase === 'lobby') return view.first_ready ? t.start : t.startWhenReady;
  if (view.phase === 'reveal') return t.nextRound;
  if (view.phase === 'loading') return t.otherClip;
  return t.skip;
}

export default function ControlBar({ view, serverNow, onDone }: Props) {
  const { toast } = useBot();
  const t = useT(messages).controls;
  const common = useT(commonMessages);
  const [busy, setBusy] = useState<'skip' | 'stop' | null>(null);
  const [confirm, setConfirm] = useState(false);
  const wait = view.phase === 'round' ? skipWait(view.skip_available_at, serverNow) : 0;
  const waitSecs = displaySeconds(wait);
  // Phase over here but not yet reported by polling: the click would skip the next one.
  const late = skipTooLate(view.phase_ends_at, serverNow);
  const lobby = view.phase === 'lobby';
  const label = skipLabel(t, view);

  async function run(kind: 'skip' | 'stop') {
    if (busy) return;
    setBusy(kind);
    try {
      // "Passer" targets the displayed round and phase: if the game has already left them (round
      // ended earlier, loading finished), the bot refuses and we simply poll again.
      const r = kind === 'skip' ? await api.blindSkip({ round: view.round, phase: view.phase }) : await api.blindStop();
      if (kind === 'stop' && r.message) toast(r.message);
      onDone();
    } catch (e) {
      if (!(kind === 'skip' && hasCode(e, 'phase_changed'))) toast(e instanceof Error ? e.message : common.error, true);
      onDone();
    } finally {
      setBusy(null);
    }
  }

  const skipTitle = wait > 0 ? t.skipIn(waitSecs) : late ? t.coming : undefined;
  return (
    <div className={styles.controls} role="group" aria-label={t.label}>
      <button
        type="button"
        className={`btn ${lobby ? 'btn--primary' : ''}`}
        onClick={() => run('skip')}
        disabled={wait > 0 || late || busy !== null}
        title={skipTitle}
      >
        <span className="px-icon px-icon--suivant" aria-hidden="true" />
        {label}
        {wait > 0 && <span className={styles.wait}> ({waitSecs} s)</span>}
      </button>
      <button type="button" className="btn btn--ghost" onClick={() => setConfirm(true)} disabled={busy !== null}>
        <span className="px-icon px-icon--croix" aria-hidden="true" />
        {t.stop}
      </button>
      <ConfirmDialog
        open={confirm}
        title={t.stopTitle}
        message={<p>{t.stopText}</p>}
        confirmLabel={t.stopConfirm}
        danger
        onConfirm={() => run('stop')}
        onClose={() => setConfirm(false)}
      />
    </div>
  );
}
