// Live leaderboard: rank, nickname, score, round points and the kinds of items found during the
// round (never their text). My row is highlighted, inactive players are dimmed; rows move up
// and down in steps.
import { motion } from 'framer-motion';
import { memo, useMemo } from 'react';

import { STEPS_4 } from '@/components/music/motion';
import { shownName } from '@/components/stats/locale';
import type { MotionLevel } from '@/lib/bot';
import { fmtNumber, useLang, useT } from '@/lib/i18n';
import type { BlindPlayer, SlotKind } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { plusPoints, sortPlayers } from './model';

/** Pixel icon for each kind of item (the accessible text always goes with it). */
export const KIND_ICON: Record<SlotKind, string> = { title: 'note', artist: 'utilisateur', feat: 'plus' };
function foundText(t: (typeof messages)['en']['board'], kinds: SlotKind[]): string {
  if (!kinds.length) return t.nothing;
  return t.found(kinds.map((k) => t.kinds[k]).join(', '));
}

interface Props {
  players: BlindPlayer[];
  motion: MotionLevel;
  /** Show the round's points and finds (not in the lobby). */
  showRound: boolean;
  title?: string;
}

function Scoreboard({ players, motion: level, showRound, title }: Props) {
  const { lang } = useLang();
  const t = useT(messages).board;
  const rows = useMemo(() => sortPlayers(players), [players]);
  const animate = level !== 'off';
  return (
    <section className={`card ${styles.board}`} aria-labelledby="bt-board-t">
      <h2 className="card-title" id="bt-board-t">
        {title ?? t.title}
      </h2>
      {rows.length === 0 ? (
        <p className="empty">{t.empty}</p>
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
                <span className="visually-hidden">{t.rank}</span>
                {p.rank}
              </span>
              <span className={styles.boardName}>
                <span className={styles.boardNameText} title={shownName(lang, p.name)}>
                  {shownName(lang, p.name)}
                </span>
                {p.is_me && <span className="visually-hidden">{t.you}</span>}
                {p.is_launcher && (
                  <span className={styles.boardLauncher} title={t.host}>
                    <span className="px-icon px-icon--etoile px-icon--s" aria-hidden="true" />
                    <span className="visually-hidden">{t.hostHidden}</span>
                  </span>
                )}
                {!p.active && <span className="visually-hidden">{t.inactive}</span>}
              </span>
              {showRound && (
                <span className={styles.boardFound}>
                  <span className="visually-hidden">{foundText(t, p.round_found)}</span>
                  {p.round_found.map((k, i) => (
                    <span key={`${k}-${i}`} className={`px-icon px-icon--s px-icon--${KIND_ICON[k]} ${styles.boardKind}`} aria-hidden="true" title={t.kinds[k]} />
                  ))}
                </span>
              )}
              {showRound && (
                <span className={`${styles.boardDelta} ${p.round_points > 0 ? styles.boardDeltaOn : ''}`}>
                  {p.round_points > 0 ? plusPoints(lang, p.round_points) : ''}
                  {p.round_points > 0 && <span className="visually-hidden">{t.thisRound}</span>}
                </span>
              )}
              <span className={styles.boardScore}>
                {fmtNumber(lang, p.score)}
                <span className="visually-hidden">{t.points}</span>
              </span>
            </motion.li>
          ))}
        </ol>
      )}
      {rows.some((p) => !p.active) && <p className={styles.boardNote}>{t.note}</p>}
    </section>
  );
}

export default memo(Scoreboard);
