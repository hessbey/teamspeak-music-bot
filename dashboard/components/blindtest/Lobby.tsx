// Lobby: automatic start, game settings, signed-up players, sign-up and "C'est parti" for the
// game starter.
import { useState } from 'react';

import type { MotionLevel } from '@/lib/bot';
import { useLang, useT } from '@/lib/i18n';
import type { BlindView } from '@/lib/types';
import { shownName } from '@/components/stats/locale';
import styles from './BlindTest.module.css';
import ControlBar from './ControlBar';
import Countdown from './Countdown';
import Feed from './Feed';
import JoinCard from './JoinCard';
import { messages } from './messages';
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
  const { lang } = useLang();
  const t = useT(messages).lobby;
  const s = view.settings;
  return (
    <div className={styles.layout}>
      <div className={styles.main}>
        <section className={`card px-clous ${styles.lobby}`} aria-labelledby="bt-lobby-t">
          <h2 className="card-title" id="bt-lobby-t">
            {t.title}
          </h2>
          <div className={styles.lobbyTop}>
            <div className={styles.lobbyStart}>
              <p className={styles.lobbyLead}>{remaining !== null ? t.startsIn : t.start}</p>
              {remaining !== null ? (
                <Countdown remaining={remaining} share={share} size="big" label={t.startLabel} endText={t.starting} />
              ) : (
                <p className={styles.lobbyWait}>{t.whenReady}</p>
              )}
              {!view.first_ready && <p className={styles.lobbyNote}>{t.preparing}</p>}
            </div>
            {s && (
              <ul className={styles.lobbyFacts} aria-label={t.settings}>
                <li>
                  <strong>{s.rounds}</strong>
                  {t.rounds}
                </li>
                <li>
                  <strong>{fmtSecs(lang, s.round_secs)}</strong>
                  {t.perRound}
                </li>
                <li>
                  {t.answerShown}
                  <strong>{fmtSecs(lang, s.reveal_secs)}</strong>
                </li>
                {view.launcher && (
                  <li>
                    {t.startedBy}
                    <strong>{shownName(lang, view.launcher)}</strong>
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
              {t.playingAs}
              <strong>{t.quoted(shownName(lang, view.me.name))}</strong>
              {t.end}{' '}
              <button type="button" className="link-btn" onClick={() => setRenaming(true)}>
                {t.rename}
              </button>
            </p>
          )}
          {view.can_control && <ControlBar view={view} serverNow={serverNow} onDone={poke} />}
        </section>
        {!view.me && <JoinCard suggested={shownName(lang, view.suggested_name)} mode="join" denied={denied} onDone={poke} />}
        {view.me && renaming && (
          <JoinCard
            suggested={shownName(lang, view.me.name)}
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
        <Scoreboard players={view.players} motion={motion} showRound={false} title={t.signedUp(view.players.length)} />
        <Feed items={view.feed} />
      </div>
    </div>
  );
}
