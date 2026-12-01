// Game screen (loading, "Prêts ?", round, answer): header with the countdown, plates, answer
// field, live leaderboard and event feed.
import type { MotionLevel } from '@/lib/bot';
import { useLang, useT } from '@/lib/i18n';
import type { BlindView } from '@/lib/types';
import { shownName } from '@/components/stats/locale';
import styles from './BlindTest.module.css';
import type { LocalPhase } from './clock';
import ControlBar from './ControlBar';
import Countdown from './Countdown';
import Feed from './Feed';
import GuessInput from './GuessInput';
import JoinCard from './JoinCard';
import { messages } from './messages';
import { phaseLabel, roundLabel } from './model';
import Reveal from './Reveal';
import Scoreboard from './Scoreboard';
import Slots from './Slots';

interface Props {
  view: BlindView;
  /** Displayed phase (the round may start here before the bot's response). */
  phase: LocalPhase;
  remaining: number | null;
  share: number | null;
  serverNow: number;
  motion: MotionLevel;
  denied: string | null;
  poke: () => void;
}

export default function GameScreen({ view, phase, remaining, share, serverNow, motion, denied, poke }: Props) {
  const { lang } = useLang();
  const t = useT(messages).game;
  const p = phase.phase;
  const inRound = p === 'round';
  const shownPrev = (p === 'countdown' || p === 'loading') && view.previous_reveal;
  // Control view with the local phase and its end ("Passer" stays greyed out for the first 5
  // seconds, and again when the phase is ending).
  const control = { ...view, phase: p, phase_ends_at: phase.endsAt };
  return (
    <div className={styles.layout}>
      <div className={styles.main}>
        <section className={`card ${styles.head} ${inRound ? styles.headLive : ''}`} aria-labelledby="bt-round-t">
          <div className={styles.headText}>
            <h2 className={styles.roundTitle} id="bt-round-t">
              {roundLabel(lang, view)}
            </h2>
            <p className={`${styles.phase} ${inRound ? styles.phaseLive : ''}`} aria-live="polite">
              {phaseLabel(lang, p)}
            </p>
          </div>
          <div className={styles.headClock}>
            <Countdown
              remaining={remaining}
              share={share}
              size={inRound ? 'big' : 'small'}
              hurry={inRound}
              endText={inRound ? t.timeUp : undefined}
              label={inRound ? t.answerTime : t.nextTime}
            />
          </div>
          {view.can_control && (
            <div className={styles.headControls}>
              <ControlBar view={control} serverNow={serverNow} onDone={poke} />
            </div>
          )}
        </section>

        {shownPrev && view.previous_reveal && <Reveal reveal={view.previous_reveal} compact />}
        {p === 'reveal' && view.reveal && <Reveal reveal={view.reveal} />}
        {view.message && <p className={`${styles.message} ${styles.messageCard}`}>{view.message}</p>}

        <section className={`card ${styles.play}`} aria-labelledby="bt-play-t">
          <h2 className="card-title" id="bt-play-t">
            {t.toFind}
          </h2>
          {view.slots.length ? (
            <Slots slots={view.slots} reveal={p === 'reveal'} />
          ) : (
            <p className="empty">{p === 'loading' ? t.clipLoading : t.itemsLater}</p>
          )}
          {view.me ? (
            <GuessInput phase={p} round={view.round} slots={view.slots} denied={denied} onAnswered={poke} />
          ) : (
            <p className={styles.spectator}>{t.spectator}</p>
          )}
        </section>

        {!view.me && <JoinCard suggested={shownName(lang, view.suggested_name)} mode="join" denied={denied} onDone={poke} />}
      </div>
      <div className={styles.side}>
        <Scoreboard players={view.players} motion={motion} showRound />
        <Feed items={view.feed} />
      </div>
    </div>
  );
}
