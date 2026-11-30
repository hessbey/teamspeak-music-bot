// Live leaderboard: rank, nickname, score, round points and the kinds of items found during the
// round (never their text). My row is highlighted, inactive players are dimmed; rows move up
// and down in steps.
import { motion } from 'framer-motion';
import { memo, useMemo } from 'react';

import { STEPS_4 } from '@/components/music/motion';
import type { MotionLevel } from '@/lib/bot';
import type { BlindPlayer, SlotKind } from '@/lib/types';
import styles from './BlindTest.module.css';
import { plusPoints, sortPlayers } from './model';

/** Pixel icon for each kind of item (the accessible text always goes with it). */
export const KIND_ICON: Record<SlotKind, string> = { title: 'note', artist: 'utilisateur', feat: 'plus' };
const KIND_NAME: Record<SlotKind, string> = { title: 'titre', artist: 'artiste', feat: 'featuring' };

function foundText(kinds: SlotKind[]): string {
  if (!kinds.length) return 'rien trouvé pendant la manche';
  return `a trouvé : ${kinds.map((k) => KIND_NAME[k]).join(', ')}`;
}

interface Props {
  players: BlindPlayer[];
  motion: MotionLevel;
  /** Show the round's points and finds (not in the lobby). */
  showRound: boolean;
  title?: string;
}

function Scoreboard({ players, motion: level, showRound, title = 'Classement' }: Props) {
  const rows = useMemo(() => sortPlayers(players), [players]);
  const animate = level !== 'off';
  return (
    <section className={`card ${styles.board}`} aria-labelledby="bt-board-t">
      <h2 className="card-title" id="bt-board-t">
        {title}
      </h2>
      {rows.length === 0 ? (
        <p className="empty">Personne n’est encore inscrit.</p>
      ) : (
        <ol className={styles.boardList}>
          {rows.map((p) => (
            <motion.li
              key={p.id}
              layout={animate ? 'position' : false}
              transition={{ layout: { duration: 0.32, ease: STEPS_4 } }}
              className={`${styles.boardRow} ${p.is_me ? styles.boardMe : ''} ${p.active ? '' : styles.boardIdle}`}
            >
              <span className={styles.boardRank}>
                <span className="visually-hidden">Rang </span>
                {p.rank}
              </span>
              <span className={styles.boardName}>
                <span className={styles.boardNameText} title={p.name}>
                  {p.name}
                </span>
                {p.is_me && <span className="visually-hidden">(toi)</span>}
                {p.is_launcher && (
                  <span className={styles.boardLauncher} title="A lancé la partie">
                    <span className="px-icon px-icon--etoile px-icon--s" aria-hidden="true" />
                    <span className="visually-hidden">(lanceur)</span>
                  </span>
                )}
                {!p.active && <span className="visually-hidden">(inactif)</span>}
              </span>
              {showRound && (
                <span className={styles.boardFound}>
                  <span className="visually-hidden">{foundText(p.round_found)}</span>
                  {p.round_found.map((k, i) => (
                    <span key={`${k}-${i}`} className={`px-icon px-icon--s px-icon--${KIND_ICON[k]} ${styles.boardKind}`} aria-hidden="true" title={KIND_NAME[k]} />
                  ))}
                </span>
              )}
              {showRound && (
                <span className={`${styles.boardDelta} ${p.round_points > 0 ? styles.boardDeltaOn : ''}`}>
                  {p.round_points > 0 ? plusPoints(p.round_points) : ''}
                  {p.round_points > 0 && <span className="visually-hidden"> pendant la manche</span>}
                </span>
              )}
              <span className={styles.boardScore}>
                {p.score.toLocaleString('fr-FR')}
                <span className="visually-hidden"> points</span>
              </span>
            </motion.li>
          ))}
        </ol>
      )}
      {rows.some((p) => !p.active) && <p className={styles.boardNote}>En gris : joueurs inactifs (page fermée ou hors du canal).</p>}
    </section>
  );
}

export default memo(Scoreboard);
