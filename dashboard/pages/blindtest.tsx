// Blind test page: launch, lobby, game, answers and podium. The game state comes from
// GET /api/blindtest, polled every 500 ms; countdowns follow the bot's clock.
import Head from 'next/head';
import { useEffect, useState } from 'react';

import styles from '@/components/blindtest/BlindTest.module.css';
import { localPhase, phaseRemaining, remainingShare, serverTime } from '@/components/blindtest/clock';
import FinalPodium from '@/components/blindtest/FinalPodium';
import GameScreen from '@/components/blindtest/GameScreen';
import Launch from '@/components/blindtest/Launch';
import Lobby from '@/components/blindtest/Lobby';
import { messages } from '@/components/blindtest/messages';
import { pageTitle } from '@/components/blindtest/model';
import { shownName } from '@/components/stats/locale';
import { useBlindPoll } from '@/components/blindtest/useBlindPoll';
import { useNow } from '@/components/blindtest/useNow';
import { useBot } from '@/lib/bot';
import { useBotName } from '@/lib/brand';
import { useLang, useT, type Lang } from '@/lib/i18n';
import { disabledReason } from '@/lib/perm';
import type { BlindView } from '@/lib/types';

function subtitle(lang: Lang, view: BlindView | null): string {
  const t = messages[lang].page;
  if (!view || view.phase === 'idle') return t.idle;
  if (view.phase === 'finished') return t.finished;
  if (view.phase === 'lobby') return t.lobby;
  const s = view.settings;
  return s ? t.running(s.rounds, s.round_secs, view.launcher && shownName(lang, view.launcher)) : t.inProgress;
}

export default function BlindTestPage() {
  const { state, motion } = useBot();
  const botName = useBotName();
  const { lang } = useLang();
  const t = useT(messages).page;
  const { view, offset, error, poke } = useBlindPoll();
  // Nickname suggested by the bot: the password session's stored name is shown translated.
  const suggested = view ? shownName(lang, view.suggested_name) : '';
  const now = useNow(motion, !!view && view.phase !== 'idle' && view.phase !== 'finished');
  // « Nouvelle partie » from the podium: the form replaces the result, which stays viewable.
  const [launching, setLaunching] = useState(false);
  const gameId = view?.last_result?.game_id ?? null;
  useEffect(() => setLaunching(false), [gameId]);

  const denied = view && !view.can_play ? ((state && disabledReason(lang, state, 'control', { duringGame: true })) ?? t.playDenied) : null;
  const lp = view ? localPhase(view, offset, now) : null;
  const remaining = lp ? phaseRemaining(lp, offset, now) : null;
  const share = lp ? remainingShare(lp, remaining) : null;
  const sNow = serverTime(offset, now);
  const phase = lp?.phase ?? 'idle';
  const title = view ? pageTitle(lang, phase, view.round, view.settings?.rounds ?? null) : t.title;

  let body;
  if (!view || !lp) {
    body = error ? null : (
      <div className={`card ${styles.loading}`} aria-busy="true">
        <span className="px-icon px-icon--enigme px-icon--l px-anim-sautille" aria-hidden="true" />
        <span>{t.loading}</span>
      </div>
    );
  } else if (phase === 'idle' || (phase === 'finished' && (launching || !view.last_result))) {
    body = (
      <Launch
        suggestedName={suggested}
        denied={denied}
        onStarted={poke}
        onBack={phase === 'finished' && view.last_result ? () => setLaunching(false) : undefined}
      />
    );
  } else if (phase === 'finished' && view.last_result) {
    body = <FinalPodium result={view.last_result} motion={motion} onNew={() => setLaunching(true)} />;
  } else if (phase === 'lobby') {
    body = <Lobby view={view} remaining={remaining} share={share} serverNow={sNow} motion={motion} denied={denied} poke={poke} />;
  } else {
    body = (
      <GameScreen view={view} phase={lp} remaining={remaining} share={share} serverNow={sNow} motion={motion} denied={denied} poke={poke} />
    );
  }

  return (
    <div className={styles.root}>
      <Head>
        <title>{phase === 'idle' || phase === 'finished' ? `${title} · ${botName}` : title}</title>
      </Head>
      <div className="page-head">
        <div>
          <h1 className="page-title">{t.title}</h1>
          <p className="page-sub">{subtitle(lang, view)}</p>
        </div>
      </div>
      {error && (
        <div className={`banner ${styles.pollError}`} role="alert">
          {t.noAnswer(error)}
          {view && t.willResume}
        </div>
      )}
      {body}
    </div>
  );
}
