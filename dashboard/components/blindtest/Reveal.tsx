// Answer of a round: parchment card (title, artist, featured artists, playlist, link, who found
// what). Reduced version above the plates during the next countdown.
import { memo } from 'react';

import { safeHref } from '@/lib/api';
import type { BlindReveal } from '@/lib/types';
import styles from './BlindTest.module.css';
import { bestFinder, featLine, fmtAnswerTime, plusPoints, rankLabel, revealHeadline, slotLabel } from './model';

function Reveal({ reveal, compact = false }: { reveal: BlindReveal; compact?: boolean }) {
  const href = safeHref(reveal.link);
  const feat = featLine(reveal.feats);
  const feats = reveal.feats.length;

  if (compact) {
    const best = bestFinder(reveal);
    return (
      <section className={`px-frame px-frame--fin ${styles.prev}`} aria-label={`Réponse de la manche ${reveal.round}`}>
        <span className={styles.prevRound}>Manche {reveal.round}</span>
        <span className={styles.prevText}>
          <strong>{revealHeadline(reveal)}</strong>
          {feat && <span className={styles.prevFeat}> · {feat}</span>}
        </span>
        <span className={styles.prevBest}>
          {best ? (
            <>
              <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" /> {best.name} ({plusPoints(best.points)})
            </>
          ) : (
            'Personne n’a trouvé'
          )}
        </span>
      </section>
    );
  }

  return (
    <section className={`card card--parchemin px-clous ${styles.reveal}`} aria-labelledby="bt-reveal-t">
      <p className={styles.revealKicker}>La réponse</p>
      <h2 className={styles.revealHead} id="bt-reveal-t">
        {revealHeadline(reveal)}
      </h2>
      {feat && <p className={styles.revealFeat}>{feat}</p>}
      <p className={styles.revealMeta}>
        <span>
          Playlist <strong>{reveal.playlist}</strong>
        </span>
        {href && (
          <a href={href} target="_blank" rel="noopener noreferrer">
            Écouter en entier
          </a>
        )}
      </p>
      {reveal.skipped_by && <p className={styles.revealSkip}>Manche passée par {reveal.skipped_by}.</p>}
      {reveal.finds.length === 0 ? (
        <p className={styles.revealNone}>Personne n’a trouvé cette fois.</p>
      ) : (
        <div className={styles.tableFlow}>
          <table className={styles.table}>
            <caption className="visually-hidden">Qui a trouvé quoi, dans l’ordre d’arrivée</caption>
            <thead>
              <tr>
                <th scope="col">Joueur</th>
                <th scope="col">Élément</th>
                <th scope="col">Rang</th>
                <th scope="col" className={styles.num}>
                  Temps
                </th>
                <th scope="col" className={styles.num}>
                  Points
                </th>
              </tr>
            </thead>
            <tbody>
              {reveal.finds.map((f, i) => (
                <tr key={`${f.player_id}-${f.kind}-${f.index}-${i}`}>
                  <th scope="row">{f.name}</th>
                  <td>{slotLabel(f.kind, f.index, feats)}</td>
                  <td>{rankLabel(f.rank)}</td>
                  <td className={styles.num}>{fmtAnswerTime(f.ms)}</td>
                  <td className={styles.num}>{plusPoints(f.points)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

export default memo(Reveal);
