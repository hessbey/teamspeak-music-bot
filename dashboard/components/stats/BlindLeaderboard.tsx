import Link from 'next/link';
import { memo, useEffect, useId, useMemo, useRef, useState } from 'react';

import { fmtNumber, useLang, useT } from '@/lib/i18n';
import type { Leaderboard } from '@/lib/types';
import lb from './BlindLeaderboard.module.css';
import { shownName } from './locale';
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
  soloNote,
  summary,
  whenText,
  winnerText,
} from './leaderboard';
import { messages } from './leaderboard.messages';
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
  const { lang } = useLang();
  const t = useT(messages).card;
  const num = (n: number) => fmtNumber(lang, n);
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
  const sub = board ? summary(lang, board) : '';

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
        {t.title}
      </h2>

      {error && (
        <div className={lb.error} role="alert">
          <span className="px-icon px-icon--croix px-icon--s" aria-hidden="true" />
          <span className={lb.errorText}>
            <strong>{t.loadFailed}</strong> {error}
            {board && t.stale}
          </span>
          <button type="button" className="btn btn--small" onClick={onRetry}>
            {t.retry}
          </button>
        </div>
      )}

      {!board ? (
        !error && (
          <p className={lb.loading} aria-busy="true">
            {t.loading}
            <span className={styles.dots}>…</span>
          </p>
        )
      ) : empty ? (
        <div className={lb.empty}>
          <span className={`px-icon px-icon--trophee px-icon--xl ${lb.emptyArt}`} aria-hidden="true" />
          <div className={lb.emptyBody}>
            <p className={lb.emptyText}>{emptyText(lang, board.days)}</p>
            <p className={lb.emptyHint}>
              {t.emptyHint}
              {soloNote(lang)}
            </p>
          </div>
          <Link href="/blindtest" className="btn btn--primary">
            {t.play}
          </Link>
        </div>
      ) : (
        <div className={`${lb.body} ${stale ? styles.stale : ''}`}>
          {sub && <p className={lb.sub}>{sub}</p>}

          {ranked.length > 0 ? (
            <>
              <div className={`${styles.tableFlow} ${lb.flow}`}>
                <table className={`${styles.table} ${lb.table}`}>
                  <caption className="visually-hidden">{t.caption}</caption>
                  <thead>
                    <tr>
                      <th scope="col" className={lb.colRank}>
                        {t.rank}
                      </th>
                      <th scope="col">{t.player}</th>
                      <th scope="col" className={styles.num}>
                        {t.points}
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.gamesCol}
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.wins}
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.podiums}
                      </th>
                      <th scope="col" className={styles.num}>
                        <abbr title={t.avgTitle}>{t.avg}</abbr>
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.titlesCol}
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.artistsCol}
                      </th>
                      <th scope="col" className={styles.num}>
                        <abbr title={t.featsTitle}>{t.featsCol}</abbr>
                      </th>
                      <th scope="col" className={styles.num}>
                        {t.best}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((r, i) => {
                      const e = r.entry;
                      const g = gamesCell(lang, e);
                      const medal = r.rank <= 3 ? MEDAL[r.rank - 1] : '';
                      return (
                        <tr key={e.id} className={`${lb.row} ${r.rank === 1 ? lb.first : ''} ${styles.rise}`} style={animated ? { animationDelay: `${i * 30}ms` } : undefined}>
                          <td className={lb.cellRank}>
                            <span className={`${styles.rankNum} ${medal}`}>
                              <span className="visually-hidden">{rankText(lang, r)}</span>
                              {r.rank === 1 ? (
                                <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" />
                              ) : (
                                <span aria-hidden="true">{r.rank}</span>
                              )}
                            </span>
                          </td>
                          <th scope="row" className={lb.cellName} title={lastPlayedText(lang, e, board.now) || undefined}>
                            {shownName(lang, e.name)}
                            {r.tied && <span className={lb.tied}>{t.tied}</span>}
                          </th>
                          <td className={`${styles.num} ${lb.cellPoints}`} data-label={t.points}>
                            {num(e.points)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.gamesCol}>
                            {g.total}
                            {g.solo && (
                              <span className={lb.solo} title={t.soloTitle}>
                                {g.solo}
                              </span>
                            )}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.wins}>
                            {num(e.wins)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.podiums}>
                            {num(e.podiums)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.avg}>
                            {fmtAvg(lang, e.avg_round, e.rounds)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.titlesCol}>
                            {num(e.titles)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.artistsCol}>
                            {num(e.artists)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.featsCol} title={foundSpoken(lang, e)}>
                            {num(e.feats)}
                          </td>
                          <td className={`${styles.num} ${lb.stat}`} data-label={t.best}>
                            {e.best_game > 0 ? fmtPts(lang, e.best_game) : '—'}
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
                  {allRows ? t.showLess : t.showPlayers(ranked.length)}
                </button>
              )}
            </>
          ) : (
            <p className="empty">{t.nobodyRanked}</p>
          )}
          <p className={lb.note}>
            <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
            {soloNote(lang)}
          </p>

          {board.recent_games.length > 0 && (
            <div className={lb.games}>
              <h3 className={lb.gamesTitle} id={`${uid}-g`}>
                {t.recent}
              </h3>
              <div className={`${styles.tableFlow} ${lb.gamesFlow}`}>
                <table className={`${styles.table} ${lb.gamesTable}`} aria-labelledby={`${uid}-g`}>
                  <thead>
                    <tr>
                      <th scope="col">{t.date}</th>
                      <th scope="col">{t.winner}</th>
                      <th scope="col">{t.playersCol}</th>
                      <th scope="col">{t.playlists}</th>
                      <th scope="col">{t.roundsCol}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {games.map((g, i) => {
                      const winner = winnerText(lang, g);
                      return (
                        <tr key={`${g.t}-${i}`} className={g.solo ? lb.soloGame : undefined}>
                          <td className={lb.gWhen}>
                            <time dateTime={new Date(g.t * 1000).toISOString()}>{whenText(lang, g.t, board.now)}</time>
                          </td>
                          <td className={lb.gWinner}>
                            {winner ? (
                              <span className={lb.winner}>
                                <span className="px-icon px-icon--couronne px-icon--s" aria-hidden="true" />
                                {winner}
                              </span>
                            ) : (
                              <span className={lb.muted}>{noWinnerText(lang, g)}</span>
                            )}
                          </td>
                          <td className={lb.gPlayers}>
                            {g.solo ? (
                              <span className="px-chip px-chip--muted" title={t.unranked}>
                                {playersText(lang, g)}
                              </span>
                            ) : (
                              playersText(lang, g)
                            )}
                          </td>
                          <td className={lb.gPlaylists} title={g.playlists.length > 2 ? g.playlists.join(', ') : undefined}>
                            {playlistsText(lang, g.playlists)}
                          </td>
                          <td className={lb.gRounds}>
                            {g.aborted ? <span className={lb.aborted}>{roundsText(lang, g)}</span> : roundsText(lang, g)}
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
                  {allGames ? t.showLess : t.showGames(board.recent_games.length)}
                </button>
              )}
            </div>
          )}
        </div>
      )}

      {resettable && (
        <div className={`${styles.danger} ${lb.reset}`}>
          <p className={styles.dangerText}>
            {t.resetText}
            {resetDenied && <> {resetDenied}</>}
          </p>
          {confirm ? (
            <div
              className="row"
              role="group"
              aria-label={t.resetConfirm}
              onKeyDown={(e) => {
                if (e.key === 'Escape' && !resetting) setConfirm(false);
              }}
            >
              {/* aria-disabled rather than disabled: a disabled button would lose keyboard focus. */}
              <button type="button" className="btn btn--danger" onClick={() => !resetting && reset()} aria-disabled={resetting}>
                {resetting ? t.clearing : t.resetYes}
              </button>
              <button
                ref={cancelBtn}
                type="button"
                className="btn btn--ghost"
                onClick={() => !resetting && setConfirm(false)}
                aria-disabled={resetting}
              >
                {t.cancel}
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
              {t.resetButton}
            </button>
          )}
        </div>
      )}
    </section>
  );
}

export default memo(BlindLeaderboard);
