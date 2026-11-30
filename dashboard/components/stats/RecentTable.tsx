import { memo, useState } from 'react';

import { safeHref } from '@/lib/api';
import { fmtDuration } from '@/lib/format';
import type { StatsView } from '@/lib/types';
import { sourceDef } from './sources';
import styles from './Stats.module.css';

/** Outcome of a play: label, colour and pixel icon (never the colour alone). */
const END: Record<string, { label: string; cls: string; icon: string }> = {
  fini: { label: 'Terminé', cls: styles.stGood, icon: 'coche' },
  passe: { label: 'Passé', cls: styles.stWarn, icon: 'suivant' },
  arret: { label: 'Arrêté', cls: styles.stSerious, icon: 'pause' },
  echec: { label: 'Échec', cls: styles.stBad, icon: 'croix' },
};

/** Unknown outcome (future server value): neutral label and icon. */
const UNKNOWN = { label: 'Inconnue', cls: styles.stNeutral, icon: 'rond' };

const dayFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });
const timeFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });

/** "28 nov. à 01:59". */
function whenFmt(t: number): string {
  const d = new Date(t * 1000);
  return `${dayFmt.format(d)} à ${timeFmt.format(d)}`;
}

function relative(t: number, now: number): string {
  const d = Math.max(0, now - t);
  if (d < 60) return "à l'instant";
  if (d < 3600) return `il y a ${Math.floor(d / 60)} min`;
  if (d < 86_400) return `il y a ${Math.floor(d / 3600)} h`;
  return whenFmt(t);
}

const FIRST = 10;

/** Log of the latest plays (all periods). */
function RecentTable({ view }: { view: StatsView }) {
  // Server clock, like r.t: the browser's may be off.
  const now = view.now;
  const [all, setAll] = useState(false);
  const rows = all ? view.recent : view.recent.slice(0, FIRST);
  return (
    <>
      <div className={`${styles.tableFlow} ${styles.recentFlow}`}>
        <table className={`${styles.table} ${styles.recent}`}>
          <caption className="visually-hidden">Les {rows.length} dernières écoutes, toutes périodes confondues</caption>
          <thead>
            <tr>
              <th scope="col">Titre</th>
              <th scope="col">Quand</th>
              <th scope="col">Demandé par</th>
              <th scope="col">Source</th>
              <th scope="col" className={styles.num}>
                Durée
              </th>
              <th scope="col">Issue</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const href = safeHref(r.link);
              const src = sourceDef(r.src);
              const end = END[r.end] ?? UNKNOWN;
              return (
                <tr key={`${r.t}-${i}`}>
                  <td className={styles.recentTitle} title={r.title}>
                    {href ? (
                      <a href={href} target="_blank" rel="noopener noreferrer">
                        {r.title}
                      </a>
                    ) : (
                      r.title
                    )}
                  </td>
                  <td className={styles.when}>
                    <time dateTime={new Date(r.t * 1000).toISOString()} title={whenFmt(r.t)}>
                      {relative(r.t, now)}
                    </time>
                  </td>
                  <td className={styles.cellBy}>
                    <span className={styles.srcTag}>
                      <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
                      {r.by}
                    </span>
                  </td>
                  <td className={styles.cellSrc}>
                    <span className={styles.srcTag}>
                      <span className={styles.srcDot} style={{ background: src.color }} aria-hidden="true" />
                      {src.label}
                    </span>
                  </td>
                  <td className={`${styles.num} ${styles.cellSecs}`}>{r.secs ? fmtDuration(r.secs) : '—'}</td>
                  <td className={styles.cellEnd}>
                    <span className={`${styles.status} ${end.cls}`}>
                      <span className={`px-icon px-icon--${end.icon} px-icon--s`} aria-hidden="true" />
                      {end.label}
                    </span>
                    {r.end === 'passe' && r.skipped_by && <span className={styles.skipper}> par {r.skipped_by}</span>}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {view.recent.length > FIRST && (
        <button type="button" className={`btn btn--ghost btn--small ${styles.more}`} onClick={() => setAll((v) => !v)} aria-expanded={all}>
          {all ? 'Réduire' : `Voir les ${view.recent.length}`}
        </button>
      )}
    </>
  );
}

export default memo(RecentTable);
