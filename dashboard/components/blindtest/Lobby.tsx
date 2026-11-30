// Lobby: automatic start, game settings, signed-up players, sign-up and "C'est parti" for the
// game starter.
import { useState } from 'react';

import type { MotionLevel } from '@/lib/bot';
import type { BlindView } from '@/lib/types';
import styles from './BlindTest.module.css';
import ControlBar from './ControlBar';
import Countdown from './Countdown';
import Feed from './Feed';
import JoinCard from './JoinCard';
import { fmtSecs } from './model';
import Scoreboard from './Scoreboard';

interface Props {
  view: BlindView;
  remaining: number | null;
  share: number | null;
  serverNow: number;
  motion: MotionLevel;
  denied: string | null;
  poke: () => void;
}

export default function Lobby({ view, remaining, share, serverNow, motion, denied, poke }: Props) {
  const [renaming, setRenaming] = useState(false);
  const s = view.settings;
  return (
    <div className={styles.layout}>
      <div className={styles.main}>
        <section className={`card px-clous ${styles.lobby}`} aria-labelledby="bt-lobby-t">
          <h2 className="card-title" id="bt-lobby-t">
            Salle d’attente
          </h2>
          <div className={styles.lobbyTop}>
            <div className={styles.lobbyStart}>
              <p className={styles.lobbyLead}>{remaining !== null ? 'Départ dans' : 'Départ'}</p>
              {remaining !== null ? (
                <Countdown remaining={remaining} share={share} size="big" label="Temps avant le départ" endText="La partie commence." />
              ) : (
                <p className={styles.lobbyWait}>dès que le premier extrait est prêt</p>
              )}
              {!view.first_ready && <p className={styles.lobbyNote}>Préparation du premier extrait…</p>}
            </div>
            {s && (
              <ul className={styles.lobbyFacts} aria-label="Réglages de la partie">
                <li>
                  <strong>{s.rounds}</strong> manches
                </li>
                <li>
                  <strong>{fmtSecs(s.round_secs)}</strong> par manche
                </li>
                <li>
                  Réponse affichée <strong>{fmtSecs(s.reveal_secs)}</strong>
                </li>
                {view.launcher && (
                  <li>
                    Lancée par <strong>{view.launcher}</strong>
                  </li>
                )}
              </ul>
            )}
          </div>
          {s && s.playlists.length > 0 && (
            <p className={styles.lobbyPlaylists}>
              <span className="px-icon px-icon--liste px-icon--s" aria-hidden="true" /> {s.playlists.map((p) => p.name).join(' · ')}
            </p>
          )}
          {view.message && <p className={styles.message}>{view.message}</p>}
          {view.me && !renaming && (
            <p className={styles.lobbyMe}>
              Tu joues sous le nom <strong>« {view.me.name} »</strong>.{' '}
              <button type="button" className="link-btn" onClick={() => setRenaming(true)}>
                Changer de pseudo
              </button>
            </p>
          )}
          {view.can_control && <ControlBar view={view} serverNow={serverNow} onDone={poke} />}
        </section>
        {!view.me && <JoinCard suggested={view.suggested_name} mode="join" denied={denied} onDone={poke} />}
        {view.me && renaming && (
          <JoinCard
            suggested={view.me.name}
            mode="rename"
            denied={denied}
            onDone={() => {
              setRenaming(false);
              poke();
            }}
            onCancel={() => setRenaming(false)}
          />
        )}
      </div>
      <div className={styles.side}>
        <Scoreboard players={view.players} motion={motion} showRound={false} title={`Inscrits (${view.players.length})`} />
        <Feed items={view.feed} />
      </div>
    </div>
  );
}
