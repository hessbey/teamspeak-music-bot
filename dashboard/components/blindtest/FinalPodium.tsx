// End of game: podium of the top three, full leaderboard, round summary and "Nouvelle partie"
// button.
import { useMemo } from 'react';

import Podium from '@/components/stats/Podium';
import type { MotionLevel } from '@/lib/bot';
import type { BlindFinal } from '@/lib/types';
import styles from './BlindTest.module.css';
import { bestFinder, featLine, foundSummary, plusPoints, podiumEntries, pointsText, rankLabel, revealHeadline, sortStandings } from './model';

interface Props {
  result: BlindFinal;
  motion: MotionLevel;
  onNew: () => void;
}

const endFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });

export default function FinalPodium({ result, motion, onNew }: Props) {
  // Memoised: the 3D scene is recreated when the sequence of names changes.
  const entries = useMemo(() => podiumEntries(result.standings), [result.standings]);
  const rows = useMemo(() => sortStandings(result.standings), [result.standings]);
  const me = rows.find((r) => r.is_me);

  return (
    <div className={styles.final}>
      <section className={`card card--parchemin px-clous ${styles.finalHead}`} aria-labelledby="bt-final-t">
        <h2 className={styles.finalTitle} id="bt-final-t">
          {result.aborted ? 'Partie arrêtée' : 'Fin du blind test !'}
        </h2>
        <p className={styles.finalSub}>
          {result.rounds_played} manche{result.rounds_played > 1 ? 's' : ''} jouée{result.rounds_played > 1 ? 's' : ''}, terminée à{' '}
          {endFmt.format(new Date(result.ended_at))}.
          {me && (
            <>
              {' '}
              Tu finis <strong>{rankLabel(me.rank)}</strong> avec <strong>{pointsText(me.score)}</strong>.
            </>
          )}
        </p>
        {result.aborted && <p className={styles.finalAbort}>{result.reason ?? 'La partie a été arrêtée avant la fin.'}</p>}
        <button type="button" className="btn btn--primary" onClick={onNew}>
          <span className="px-icon px-icon--lecture" aria-hidden="true" />
          Nouvelle partie
        </button>
      </section>

      {entries.length > 0 && (
        <Podium entries={entries} heading="Podium" listLabel="Les trois premiers de la partie" motion={motion} className={styles.finalPodium} />
      )}

      <div className={styles.finalGrid}>
        <section className={`card ${styles.finalCard}`} aria-labelledby="bt-standings-t">
          <h2 className="card-title" id="bt-standings-t">
            Classement complet
          </h2>
          {rows.length === 0 ? (
            <p className="empty">Personne n’a joué.</p>
          ) : (
            <div className={styles.tableFlow}>
              <table className={styles.table}>
                <thead>
                  <tr>
                    <th scope="col">Rang</th>
                    <th scope="col">Joueur</th>
                    <th scope="col" className={styles.num}>
                      Points
                    </th>
                    <th scope="col" className={styles.wideOnly}>
                      Trouvé
                    </th>
                    <th scope="col" className={`${styles.num} ${styles.wideOnly}`}>
                      Manches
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
                        {s.name}
                        {s.is_me && <span className="visually-hidden"> (toi)</span>}
                      </th>
                      <td className={styles.num}>{s.score.toLocaleString('fr-FR')}</td>
                      <td className={styles.wideOnly}>{foundSummary(s)}</td>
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
            Les manches
          </h2>
          {result.rounds.length === 0 ? (
            <p className="empty">Aucune manche révélée.</p>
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
                        {best ? (
                          <>
                            Meilleur : {best.name} ({plusPoints(best.points)})
                          </>
                        ) : (
                          'Personne n’a trouvé'
                        )}
                        {r.skipped_by && <> · passée par {r.skipped_by}</>}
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
