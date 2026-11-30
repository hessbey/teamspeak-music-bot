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
import { pageTitle } from '@/components/blindtest/model';
import { useBlindPoll } from '@/components/blindtest/useBlindPoll';
import { useNow } from '@/components/blindtest/useNow';
import { useBot } from '@/lib/bot';
import { useBotName } from '@/lib/brand';
import { disabledReason } from '@/lib/perm';
import type { BlindView } from '@/lib/types';

/** Reason shown when the bot refuses to let me play and the local state does not say why. */
const PLAY_DENIED = 'Rejoins le canal du bot pour jouer.';

function subtitle(view: BlindView | null): string {
  if (!view || view.phase === 'idle') {
    return 'Le bot joue des extraits dans son canal : trouve le titre et l’artiste avant les autres.';
  }
  if (view.phase === 'finished') return 'La partie est terminée : voici le palmarès.';
  if (view.phase === 'lobby') return 'La partie va commencer : inscris-toi avant le départ.';
  const s = view.settings;
  return s ? `${s.rounds} manches de ${s.round_secs} s${view.launcher ? `, lancée par ${view.launcher}` : ''}.` : 'Partie en cours.';
}

export default function BlindTestPage() {
  const { state, motion } = useBot();
  const botName = useBotName();
  const { view, offset, error, poke } = useBlindPoll();
  const now = useNow(motion, !!view && view.phase !== 'idle' && view.phase !== 'finished');
  // « Nouvelle partie » from the podium: the form replaces the result, which stays viewable.
  const [launching, setLaunching] = useState(false);
  const gameId = view?.last_result?.game_id ?? null;
  useEffect(() => setLaunching(false), [gameId]);

  const denied = view && !view.can_play ? ((state && disabledReason(state, 'control', { duringGame: true })) ?? PLAY_DENIED) : null;
  const lp = view ? localPhase(view, offset, now) : null;
  const remaining = lp ? phaseRemaining(lp, offset, now) : null;
  const share = lp ? remainingShare(lp, remaining) : null;
  const sNow = serverTime(offset, now);
  const phase = lp?.phase ?? 'idle';
  const title = view ? pageTitle(phase, view.round, view.settings?.rounds ?? null) : 'Blind test';

  let body;
  if (!view || !lp) {
    body = error ? null : (
      <div className={`card ${styles.loading}`} aria-busy="true">
        <span className="px-icon px-icon--enigme px-icon--l px-anim-sautille" aria-hidden="true" />
        <span>On accorde les instruments…</span>
      </div>
    );
  } else if (phase === 'idle' || (phase === 'finished' && (launching || !view.last_result))) {
    body = (
      <Launch
        suggestedName={view.suggested_name}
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
          <h1 className="page-title">Blind test</h1>
          <p className="page-sub">{subtitle(view)}</p>
        </div>
      </div>
      {error && (
        <div className={`banner ${styles.pollError}`} role="alert">
          La partie ne répond pas : {error}
          {view && ' L’affichage reprendra tout seul.'}
        </div>
      )}
      {body}
    </div>
  );
}
