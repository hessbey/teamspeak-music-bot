// Answer of a round: parchment card (title, artist, featured artists, playlist, link, who found
// what). Reduced version above the plates during the next countdown.
import { memo } from 'react';

import { shownName } from '@/components/stats/locale';
import { safeHref } from '@/lib/api';
import { useLang, useT } from '@/lib/i18n';
import type { BlindReveal } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { bestFinder, featLine, fmtAnswerTime, plusPoints, rankLabel, revealHeadline, slotLabel } from './model';

function Reveal({ reveal, compact = false }: { reveal: BlindReveal; compact?: boolean }) {
  const { lang } = useLang();
  const t = useT(messages).reveal;
  const href = safeHref(reveal.link);
  const feat = featLine(reveal.feats);
  const feats = reveal.feats.length;

  if (compact) {
    const best = bestFinder(reveal);
    return (
      <section className={`px-frame px-frame--fin ${styles.prev}`} aria-label={t.label(reveal.round)}>
        <span className={styles.prevRound}>{t.round(reveal.round)}</span>
        <span className={styles.prevText}>
          <strong>{revealHeadline(reveal)}</strong>
          {feat && <span className={styles.prevFeat}> · {feat}</span>}
        </span>
        <span className={styles.prevBest}>
          {best ? (
            <>
              <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" /> {shownName(lang, best.name)} ({plusPoints(lang, best.points)})
            </>
          ) : (
            t.nobody
          )}
        </span>
      </section>
    );
  }

  return (
    <section className={`card card--parchemin px-clous ${styles.reveal}`} aria-labelledby="bt-reveal-t">
      <p className={styles.revealKicker}>{t.kicker}</p>
      <h2 className={styles.revealHead} id="bt-reveal-t">
        {revealHeadline(reveal)}
      </h2>
      {feat && <p className={styles.revealFeat}>{feat}</p>}
      <p className={styles.revealMeta}>
        <span>
          {t.playlist}
          <strong>{reveal.playlist}</strong>
        </span>
        {href && (
          <a href={href} target="_blank" rel="noopener noreferrer">
            {t.listen}
          </a>
        )}
      </p>
      {reveal.skipped_by && <p className={styles.revealSkip}>{t.skipped(shownName(lang, reveal.skipped_by))}</p>}
      {reveal.finds.length === 0 ? (
        <p className={styles.revealNone}>{t.nobodyThisTime}</p>
      ) : (
        <div className={styles.tableFlow}>
          <table className={styles.table}>
            <caption className="visually-hidden">{t.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{t.player}</th>
                <th scope="col">{t.item}</th>
                <th scope="col">{t.rank}</th>
                <th scope="col" className={styles.num}>
                  {t.time}
                </th>
                <th scope="col" className={styles.num}>
                  {t.points}
                </th>
              </tr>
            </thead>
            <tbody>
              {reveal.finds.map((f, i) => (
                <tr key={`${f.player_id}-${f.kind}-${f.index}-${i}`}>
                  <th scope="row">{shownName(lang, f.name)}</th>
                  <td>{slotLabel(lang, f.kind, f.index, feats)}</td>
                  <td>{rankLabel(lang, f.rank)}</td>
                  <td className={styles.num}>{fmtAnswerTime(lang, f.ms)}</td>
                  <td className={styles.num}>{plusPoints(lang, f.points)}</td>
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
