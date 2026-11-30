import Link from 'next/link';
import { memo, useEffect, useId, useMemo, useRef, useState } from 'react';

import type { Leaderboard } from '@/lib/types';
import lb from './BlindLeaderboard.module.css';
import {
  BOARD_ANCHOR,
  emptyText,
  fmtAvg,
  fmtPts,
  FIRST_GAMES,
  FIRST_ROWS,
  foundSpoken,
  gamesCell,
  isEmpty,
  lastPlayedText,
  noWinnerText,
  playersText,
  playlistsText,
  rankEntries,
  rankText,
  roundsText,
  SOLO_NOTE,
  summary,
  whenText,
  winnerText,
} from './leaderboard';
import styles from './Stats.module.css';

interface Props {
  /** Leaderboard for the period, null before the first response. */
  board: Leaderboard | null;
  /** Failure of the last load (the displayed leaderboard, if any, is then the previous one). */
  error: string | null;
  /** Numbers being reloaded or from another period. */
  stale: boolean;
  animated: boolean;
  /** Why the reset is refused, or null if it is allowed. */
  resetDenied: string | null;
  onRetry: () => void;
  /** Resets the leaderboard; true if the bot did it. */
  onReset: () => Promise<boolean>;
}

const MEDAL = [styles.medal1, styles.medal2, styles.medal3];

/** "Blind test — tableau d'honneur" card of the Statistics page. */
function BlindLeaderboard({ board, error, stale, animated, resetDenied, onRetry, onReset }: Props) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const [allRows, setAllRows] = useState(false);
  const [allGames, setAllGames] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [resetting, setResetting] = useState(false);
  const root = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const resetBtn = useRef<HTMLButtonElement>(null);
  const cancelBtn = useRef<HTMLButtonElement>(null);
  const wasConfirming = useRef(false);
  const scrolled = useRef(false);

  const ranked = useMemo(() => (board ? rankEntries(board.entries) : []), [board]);
  const sub = board ? summary(board) : '';

  // Focus: "Annuler" when the confirmation opens, then back to the originating button (or to the
  // card title if it has disappeared: nothing left to clear).
  useEffect(() => {
    if (confirm) cancelBtn.current?.focus();
    else if (wasConfirming.current) (resetBtn.current ?? heading.current)?.focus();
    wasConfirming.current = confirm;
  }, [confirm]);

  // A game starts during the confirmation: the button becomes disabled again, with its reason.
  useEffect(() => {
    if (resetDenied && !resetting) setConfirm(false);
  }, [resetDenied, resetting]);

  // Direct link to the card (/stats#tableau-d-honneur): the page renders after loading, so the
  // browser cannot scroll down to it on its own.
  useEffect(() => {
    if (!board || scrolled.current) return;
    scrolled.current = true;
    if (window.location.hash === `#${BOARD_ANCHOR}`) root.current?.scrollIntoView({ block: 'start' });
  }, [board]);

  const reset = async () => {
    setResetting(true);
    const done = await onReset();
    setResetting(false);
    if (done) setConfirm(false);
  };

  const titleId = `${uid}-t`;
  const empty = !!board && isEmpty(board);
  // Nothing to clear: no game, ever.
  const resettable = !!board && !(empty && board.days >= 3650);
  const rows = allRows ? ranked : ranked.slice(0, FIRST_ROWS);
  const games = board ? (allGames ? board.recent_games : board.recent_games.slice(0, FIRST_GAMES)) : [];

  return (
    <section
      ref={root}
      id={BOARD_ANCHOR}
      className={`card ${lb.card} ${styles.rise} ${animated ? '' : lb.still}`}
      aria-labelledby={titleId}
      aria-busy={stale}
    >
      <h2 className="card-title" id={titleId} ref={heading} tabIndex={-1}>
        <span className="px-icon px-icon--enigme" aria-hidden="true" />
        Blind test — tableau d&apos;honneur
      </h2>

      {error && (
        <div className={lb.error} role="alert">
          <span className="px-icon px-icon--croix px-icon--s" aria-hidden="true" />
          <span className={lb.errorText}>
            <strong>Impossible de lire le tableau d&apos;honneur.</strong> {error}
            {board && ' Le classement affiché est celui du dernier chargement réussi.'}
          </span>
          <button type="button" className="btn btn--small" onClick={onRetry}>
            Réessayer
          </button>
        </div>
      )}

      {!board ? (
        !error && (
          <p className={lb.loading} aria-busy="true">
            On déroule le parchemin<span className={styles.dots}>…</span>
          </p>
        )
      ) : empty ? (
        <div className={lb.empty}>
          <span className={`px-icon px-icon--trophee px-icon--xl ${lb.emptyArt}`} aria-hidden="true" />
          <div className={lb.emptyBody}>
            <p className={lb.emptyText}>{emptyText(board.days)}</p>
            <p className={lb.emptyHint}>Les points de chaque partie s&apos;ajoutent ici, joueur par joueur. {SOLO_NOTE}</p>
          </div>
          <Link href="/blindtest" className="btn btn--primary">
            Jouer une partie
          </Link>
        </div>
      ) : (
        <div className={`${lb.body} ${stale ? styles.stale : ''}`}>
          {sub && <p className={lb.sub}>{sub}</p>}

          {ranked.length > 0 ? (
            <>
              <div className={`${styles.tableFlow} ${lb.flow}`}>
                <table className={`${styles.table} ${lb.table}`}>
                  <caption className="visually-hidden">
                    Tableau d&apos;honneur du blind test : joueurs classés par points, puis par victoires, puis par moyenne par manche.
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col" className={lb.colRank}>
                        Rang
                      </th>
                      <th scope="col">Joueur</th>
                      <th scope="col" className={styles.num}>
                        Points
                      </th>
                      <th scope="col" className={styles.num}>
                        Parties
                      </th>
                      <th scope="col" className={styles.num}>
                        Victoires
                      </th>
                      <th scope="col" className={styles.num}>
                        Podiums
                      </th>
                      <th scope="col" className={styles.num}>
                        <abbr title="Moyenne de points par manche">Moy. par manche</abbr>
                      </th>
                      <th scope="col" className={styles.num}>
                        Titres
                      </th>
                      <th scope="col" className={styles.num}>
                        Artistes
                      </th>
                      <th scope="col" className={styles.num}>
                        <abbr title="Featurings">Feat.</abbr>
                      </th>
                      <th scope="col" className={styles.num}>
                        Meilleure partie
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((r, i) => {
                      const e = r.entry;
                      const g = gamesCell(e);
                      const medal = r.rank <= 3 ? MEDAL[r.rank - 1] : '';
                      return (
                        <tr key={e.id} className={`${lb.row} ${r.rank === 1 ? lb.first : ''} ${styles.rise}`} style={animated ? { animationDelay: `${i * 30}ms` } : undefined}>
                          <td className={lb.cellRank}>
                            <span className={`${styles.rankNum} ${medal}`}>
                              <span className="visually-hidden">{rankText(r)}</span>
                              {r.rank === 1 ? (
                                <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" />
                              ) : (
                                <span aria-hidden="true">{r.rank}</span>
                              )}
                            </span>
                          </td>
                          <th scope="row" className={lb.cellName} title={lastPlayedText(e, board.now) || undefined}>
                            {e.name}
                            {r.tied && <span className={lb.tied}>ex æquo</span>}
                          </th>
                          <td className={`${styles.num} ${lb.cellPoints}`} data-label="Points">
                            {e.points.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Parties">
                            {g.total}
                            {g.solo && (
                              <span className={lb.solo} title="Les parties jouées seul ne comptent pas dans le classement.">
                                {g.solo}
                              </span>
                            )}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Victoires">
                            {e.wins.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Podiums">
                            {e.podiums.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Moy. par manche">
                            {fmtAvg(e.avg_round, e.rounds)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Titres">
                            {e.titles.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Artistes">
                            {e.artists.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Feat." title={foundSpoken(e)}>
                            {e.feats.toLocaleString('fr-FR')}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label="Meilleure partie">
                            {e.best_game > 0 ? fmtPts(e.best_game) : '—'}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              {ranked.length > FIRST_ROWS && (
                <button
                  type="button"
                  className={`btn btn--ghost btn--small ${styles.more}`}
                  onClick={() => setAllRows((v) => !v)}
                  aria-expanded={allRows}
                >
                  {allRows ? 'Réduire' : `Voir les ${ranked.length} joueurs`}
                </button>
              )}
            </>
          ) : (
            <p className="empty">Personne n&apos;est encore classé sur cette période : il faut une partie à deux joueurs ou plus.</p>
          )}
          <p className={lb.note}>
            <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
            {SOLO_NOTE}
          </p>

          {board.recent_games.length > 0 && (
            <div className={lb.games}>
              <h3 className={lb.gamesTitle} id={`${uid}-g`}>
                Dernières parties
              </h3>
              <div className={`${styles.tableFlow} ${lb.gamesFlow}`}>
                <table className={`${styles.table} ${lb.gamesTable}`} aria-labelledby={`${uid}-g`}>
                  <thead>
                    <tr>
                      <th scope="col">Date</th>
                      <th scope="col">Vainqueur</th>
                      <th scope="col">Joueurs</th>
                      <th scope="col">Playlists</th>
                      <th scope="col">Manches</th>
                    </tr>
                  </thead>
                  <tbody>
                    {games.map((g, i) => {
                      const winner = winnerText(g);
                      return (
                        <tr key={`${g.t}-${i}`} className={g.solo ? lb.soloGame : undefined}>
                          <td className={lb.gWhen}>
                            <time dateTime={new Date(g.t * 1000).toISOString()}>{whenText(g.t, board.now)}</time>
                          </td>
                          <td className={lb.gWinner}>
                            {winner ? (
                              <span className={lb.winner}>
                                <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" />
                                {winner}
                              </span>
                            ) : (
                              <span className={lb.muted}>{noWinnerText(g)}</span>
                            )}
                          </td>
                          <td className={lb.gPlayers}>
                            {g.solo ? (
                              <span className="px-chip px-chip--muted" title="Partie hors classement">
                                {playersText(g)}
                              </span>
                            ) : (
                              playersText(g)
                            )}
                          </td>
                          <td className={lb.gPlaylists} title={g.playlists.length > 2 ? g.playlists.join(', ') : undefined}>
                            {playlistsText(g.playlists)}
                          </td>
                          <td className={lb.gRounds}>
                            {g.aborted ? <span className={lb.aborted}>{roundsText(g)}</span> : roundsText(g)}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              {board.recent_games.length > FIRST_GAMES && (
                <button
                  type="button"
                  className={`btn btn--ghost btn--small ${styles.more}`}
                  onClick={() => setAllGames((v) => !v)}
                  aria-expanded={allGames}
                >
                  {allGames ? 'Réduire' : `Voir les ${board.recent_games.length} parties`}
                </button>
              )}
            </div>
          )}
        </div>
      )}

      {resettable && (
        <div className={`${styles.danger} ${lb.reset}`}>
          <p className={styles.dangerText}>
            Efface le tableau d&apos;honneur et les parties enregistrées (une copie est gardée sur le serveur). L&apos;historique
            d&apos;écoute n&apos;est pas touché.
            {resetDenied && <> {resetDenied}</>}
          </p>
          {confirm ? (
            <div
              className="row"
              role="group"
              aria-label="Confirmer la remise à zéro du classement"
              onKeyDown={(e) => {
                if (e.key === 'Escape' && !resetting) setConfirm(false);
              }}
            >
              {/* aria-disabled rather than disabled: a disabled button would lose keyboard focus. */}
              <button type="button" className="btn btn--danger" onClick={() => !resetting && reset()} aria-disabled={resetting}>
                {resetting ? 'Effacement…' : 'Oui, effacer le classement'}
              </button>
              <button
                ref={cancelBtn}
                type="button"
                className="btn btn--ghost"
                onClick={() => !resetting && setConfirm(false)}
                aria-disabled={resetting}
              >
                Annuler
              </button>
            </div>
          ) : (
            <button
              ref={resetBtn}
              type="button"
              className="btn btn--danger"
              onClick={() => setConfirm(true)}
              disabled={!!resetDenied}
              title={resetDenied ?? undefined}
            >
              Remettre le classement à zéro
            </button>
          )}
        </div>
      )}
    </section>
  );
}

export default memo(BlindLeaderboard);
