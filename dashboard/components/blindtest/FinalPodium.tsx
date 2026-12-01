// End of game: podium of the top three, full leaderboard, round summary and "Nouvelle partie"
// button.
import { useMemo } from 'react';

import Podium from '@/components/stats/Podium';
import type { MotionLevel } from '@/lib/bot';
import { fmtDate, fmtNumber, useLang, useT } from '@/lib/i18n';
import type { BlindFinal } from '@/lib/types';
import { shownName, TIME_OPTS } from '@/components/stats/locale';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { bestFinder, featLine, foundSummary, plusPoints, podiumEntries, pointsText, rankLabel, revealHeadline, sortStandings } from './model';

interface Props {
  result: BlindFinal;
  motion: MotionLevel;
  onNew: () => void;
}

export default function FinalPodium({ result, motion, onNew }: Props) {
  // Memoised: the 3D scene is recreated when the sequence of names changes.
  const { lang } = useLang();
  const msgs = useT(messages);
  const t = msgs.final;
  const entries = useMemo(() => podiumEntries(lang, result.standings), [lang, result.standings]);
  const rows = useMemo(() => sortStandings(result.standings), [result.standings]);
  const me = rows.find((r) => r.is_me);

  return (
    <div className={styles.final}>
      <section className={`card card--parchemin px-clous ${styles.finalHead}`} aria-labelledby="bt-final-t">
        <h2 className={styles.finalTitle} id="bt-final-t">
          {result.aborted ? t.stopped : t.over}
        </h2>
        <p className={styles.finalSub}>
          {t.played(result.rounds_played, fmtDate(lang, result.ended_at / 1000, TIME_OPTS[lang]))}
          {me && (
            <>
              {' '}
              {t.youFinish}
              <strong>{rankLabel(lang, me.rank)}</strong>
              {t.with}
              <strong>{pointsText(lang, me.score)}</strong>
              {t.end}
            </>
          )}
        </p>
        {result.aborted && <p className={styles.finalAbort}>{result.reason ?? t.stoppedEarly}</p>}
        <button type="button" className="btn btn--primary" onClick={onNew}>
          <span className="px-icon px-icon--lecture" aria-hidden="true" />
          {t.newGame}
        </button>
      </section>

      {entries.length > 0 && (
        <Podium entries={entries} heading={t.podium} listLabel={t.podiumList} motion={motion} className={styles.finalPodium} />
      )}

      <div className={styles.finalGrid}>
        <section className={`card ${styles.finalCard}`} aria-labelledby="bt-standings-t">
          <h2 className="card-title" id="bt-standings-t">
            {t.standings}
          </h2>
          {rows.length === 0 ? (
            <p className="empty">{t.nobodyPlayed}</p>
          ) : (
            <div className={styles.tableFlow}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    <th scope="col">{t.rank}</th>
                    <th scope="col">{t.player}</th>
                    <th scope="col" className={styles.num}>
                      {t.points}
                    </th>
                    <th scope="col" className={styles.wideOnly}>
                      {t.found}
                    </th>
                    <th scope="col" className={`${styles.num} ${styles.wideOnly}`}>
                      {t.rounds}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((s) => (
                    <tr key={s.id} className={s.is_me ? styles.rowMe : undefined}>
                      <td>
                        {s.rank === 1 ? (
                          <span className={styles.crown}>
                            <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" /> 1
                          </span>
                        ) : (
                          s.rank
                        )}
                      </td>
                      <th scope="row">
                        {shownName(lang, s.name)}
                        {s.is_me && <span className="visually-hidden">{t.you}</span>}
                      </th>
                      <td className={styles.num}>{fmtNumber(lang, s.score)}</td>
                      <td className={styles.wideOnly}>{foundSummary(lang, s)}</td>
                      <td className={`${styles.num} ${styles.wideOnly}`}>{s.rounds_played}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>

        <section className={`card ${styles.finalCard}`} aria-labelledby="bt-rounds-t">
          <h2 className="card-title" id="bt-rounds-t">
            {t.roundsTitle}
          </h2>
          {result.rounds.length === 0 ? (
            <p className="empty">{t.noRound}</p>
          ) : (
            <ol className={styles.recap}>
              {result.rounds.map((r) => {
                const best = bestFinder(r);
                const feat = featLine(r.feats);
                return (
                  <li key={r.round} className={styles.recapItem}>
                    <span className={styles.recapNum}>{r.round}</span>
                    <span className={styles.recapText}>
                      <strong>{revealHeadline(r)}</strong>
                      {feat && <span className={styles.recapFeat}>{feat}</span>}
                      <span className={styles.recapBest}>
                        {best ? t.best(shownName(lang, best.name), plusPoints(lang, best.points)) : msgs.reveal.nobody}
                        {r.skipped_by && t.skippedBy(shownName(lang, r.skipped_by))}
                      </span>
                    </span>
                  </li>
                );
              })}
            </ol>
          )}
        </section>
      </div>
    </div>
  );
}
