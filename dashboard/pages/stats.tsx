import Head from 'next/head';
import Link from 'next/link';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import BlindLeaderboard from '@/components/stats/BlindLeaderboard';
import Chronicle from '@/components/stats/Chronicle';
import { buildHeat, buildSeries, fmtListen, nb, periodStart } from '@/components/stats/compute';
import DailyChart from '@/components/stats/DailyChart';
import Heatmap from '@/components/stats/Heatmap';
import KpiTiles from '@/components/stats/KpiTiles';
import { isEmpty as boardIsEmpty } from '@/components/stats/leaderboard';
import Members from '@/components/stats/Members';
import PeriodPicker, { PERIODS } from '@/components/stats/PeriodPicker';
import Podium from '@/components/stats/Podium';
import RankedBars from '@/components/stats/RankedBars';
import RecentTable from '@/components/stats/RecentTable';
import SourceSplit from '@/components/stats/SourceSplit';
import { shownName } from '@/components/stats/locale';
import { messages } from '@/components/stats/messages';
import styles from '@/components/stats/Stats.module.css';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';
import { commonMessages, fmtDate, fmtNumber, useLang, useT, type Lang } from '@/lib/i18n';
import { disabledReason, permMessages } from '@/lib/perm';
import type { Leaderboard, StatsView, UserStats } from '@/lib/types';

const DAYS_KEY = 'tsmb-stats-days';
const REFRESH_MS = 60_000;

function readDays(): number {
  try {
    const v = Number(localStorage.getItem(DAYS_KEY));
    if (PERIODS.some((p) => p.days === v)) return v;
  } catch {
    /* storage unavailable */
  }
  return 30;
}

const SHORT_DATE: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'long' };

function rangeText(lang: Lang, view: StatsView): string {
  const t = messages[lang].page;
  const start = periodStart(view) / 1000;
  if (view.days >= 3650) return view.first_play ? t.since(fmtDate(lang, view.first_play)) : '';
  const sameYear = new Date(start * 1000).getFullYear() === new Date(view.now * 1000).getFullYear();
  return t.range(sameYear ? fmtDate(lang, start, SHORT_DATE) : fmtDate(lang, start), fmtDate(lang, view.now));
}

export default function StatsPage() {
  const { toast, state, motion } = useBot();
  const { lang } = useLang();
  const t = useT(messages);
  const tp = t.page;
  const common = useT(commonMessages);
  // Fallback texts of the loaders (stable callbacks): the language at the time of the failure.
  const langRef = useRef(lang);
  useEffect(() => {
    langRef.current = lang;
  }, [lang]);
  // Only the bot's name is used here: a string, so memoized components do not re-render on every
  // state refresh (every second).
  const botName = state?.bot_name ?? '';
  // Reset: password session or listed admin (button visible, disabled otherwise).
  const resetDenied = state ? disabledReason(lang, state, 'settings') : null;
  // Merging members: same permission, and nothing at all is shown to the others.
  const canMerge = !!state?.me.can.settings;
  // Blind test leaderboard: same permission, and the bot refuses during a game.
  const boardResetDenied = resetDenied ?? (state?.blindtest ? permMessages[lang].blindTestRunning : null);
  // Only the dashboard setting matters ("full" by default for everyone).
  const animated = motion === 'full';
  const [days, setDays] = useState<number | null>(null);
  const [view, setView] = useState<StatsView | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [resetting, setResetting] = useState(false);
  const req = useRef(0);
  const [board, setBoard] = useState<Leaderboard | null>(null);
  const [boardLoading, setBoardLoading] = useState(false);
  const [boardError, setBoardError] = useState<string | null>(null);
  // Games have already been seen: the card stays in place even for a period without games.
  const [boardSeen, setBoardSeen] = useState(false);
  const boardReq = useRef(0);
  // Focus: « Annuler » when the confirmation opens, then back to « Remettre à zéro ».
  const resetBtn = useRef<HTMLButtonElement>(null);
  const cancelBtn = useRef<HTMLButtonElement>(null);
  const wasConfirming = useRef(false);
  useEffect(() => {
    if (confirmReset) cancelBtn.current?.focus();
    else if (wasConfirming.current) resetBtn.current?.focus();
    wasConfirming.current = confirmReset;
  }, [confirmReset]);

  useEffect(() => setDays(readDays()), []);

  const load = useCallback(async (d: number, quiet = false) => {
    const id = ++req.current;
    if (!quiet) setLoading(true);
    try {
      const v = await api.stats(d);
      if (id !== req.current) return;
      setView(v);
      setError(null);
    } catch (e) {
      if (id !== req.current) return;
      if (!quiet) setError(e instanceof Error ? e.message : messages[langRef.current].page.statsUnavailable);
    } finally {
      if (id === req.current) setLoading(false);
    }
  }, []);

  // Blind test hall of fame: loaded separately, its failure does not prevent showing the rest.
  const loadBoard = useCallback(async (d: number, quiet = false) => {
    const id = ++boardReq.current;
    if (!quiet) setBoardLoading(true);
    try {
      const b = await api.leaderboard(d);
      if (id !== boardReq.current) return;
      setBoard(b);
      setBoardError(null);
      if (!boardIsEmpty(b)) setBoardSeen(true);
    } catch (e) {
      if (id !== boardReq.current) return;
      if (!quiet) setBoardError(e instanceof Error ? e.message : messages[langRef.current].page.boardUnavailable);
    } finally {
      if (id === boardReq.current) setBoardLoading(false);
    }
  }, []);

  useEffect(() => {
    if (days === null) return;
    load(days);
    loadBoard(days);
    const t = setInterval(() => {
      if (document.hidden) return;
      load(days, true);
      loadBoard(days, true);
    }, REFRESH_MS);
    return () => clearInterval(t);
  }, [days, load, loadBoard]);

  const retryBoard = useCallback(() => {
    if (days !== null) loadBoard(days);
  }, [days, loadBoard]);

  const resetBoard = useCallback(async () => {
    try {
      const r = await api.resetLeaderboard();
      toast(r.message ?? tp.boardReset);
      if (days !== null) await loadBoard(days);
      return true;
    } catch (e) {
      toast(e instanceof Error ? e.message : common.error, true);
      return false;
    }
  }, [days, loadBoard, toast, tp.boardReset, common.error]);

  const choose = (d: number) => {
    setDays(d);
    try {
      localStorage.setItem(DAYS_KEY, String(d));
    } catch {
      /* storage unavailable */
    }
  };

  // "Same person as…": the statistics are reloaded before the dialog closes.
  const mergeMembers = useCallback(
    async (from: UserStats, into: string) => {
      try {
        const r = await api.mergeMembers(from.id, into);
        toast(r.message ?? tp.merged);
        if (days !== null) await load(days);
        return true;
      } catch (e) {
        toast(e instanceof Error ? e.message : common.error, true);
        return false;
      }
    },
    [days, load, toast, tp.merged, common.error],
  );

  const [undoing, setUndoing] = useState<string | null>(null);
  const unmerge = async (id: string) => {
    if (undoing) return;
    setUndoing(id);
    try {
      const r = await api.unmergeMember(id);
      toast(r.message ?? tp.unmerged);
      if (days !== null) await load(days);
      // The row is gone: focus goes to the card title, or to the next card if the list is empty.
      requestAnimationFrame(() => {
        if (document.activeElement === document.body || !document.activeElement?.isConnected) {
          document.querySelector<HTMLElement>('#merged-t, #reset-t')?.focus();
        }
      });
    } catch (e) {
      toast(e instanceof Error ? e.message : common.error, true);
    } finally {
      setUndoing(null);
    }
  };

  const series = useMemo(() => (view ? buildSeries(lang, view) : null), [lang, view]);
  const heat = useMemo(() => (view ? buildHeat(view) : null), [view]);

  const reset = async () => {
    setResetting(true);
    try {
      const r = await api.resetStats();
      toast(r.message ?? tp.statsReset);
      setConfirmReset(false);
      if (days !== null) await load(days);
      // After clearing, the page may switch to its empty state: the button no longer exists.
      requestAnimationFrame(() => {
        if (!resetBtn.current && document.activeElement === document.body) {
          document.querySelector<HTMLElement>('#stats-empty-t')?.focus();
        }
      });
    } catch (e) {
      toast(e instanceof Error ? e.message : common.error, true);
    } finally {
      setResetting(false);
    }
  };

  const nothingYet = !!view && view.all_time.plays === 0 && view.all_time.failures === 0 && view.recent.length === 0;
  // Blind test clips are not recorded in the listening history: games may exist while the
  // history is empty.
  const boardShown = !!board && (boardSeen || !boardIsEmpty(board));
  const boardStale = boardLoading || (!!boardError && !!board && days !== null && board.days !== days);
  const leaderboard = (
    <BlindLeaderboard
      board={board}
      error={boardError}
      stale={boardStale}
      animated={animated}
      resetDenied={boardResetDenied}
      onRetry={retryBoard}
      onReset={resetBoard}
    />
  );
  const total = view?.period.plays ?? 0;
  // Displayed data is stale: reload in progress, or a failure after the period changed.
  const stale = loading || (!!error && !!view && days !== null && view.days !== days);
  // The server only returns the 50,000 most recent detailed plays.
  const truncated = !!view && view.events.length < view.period.plays;

  const trackItems = useMemo(
    () =>
      view
        ? view.top_tracks.map((t, i) => ({
            key: `${i}-${t.title}`,
            name: t.title,
            link: t.link,
            plays: t.plays,
            secs: t.secs,
          }))
        : [],
    [view],
  );

  // Podium: the three most played tracks, with their play count and listening time.
  const podium = useMemo(
    () =>
      view
        ? view.top_tracks.slice(0, 3).map((t) => ({
            title: t.title,
            plays: t.plays,
            caption: nb(messages[lang].common.playCount(t.plays)),
            detail: fmtListen(lang, t.secs),
            link: t.link,
          }))
        : [],
    [lang, view],
  );

  return (
    <div className={`${styles.root} ${animated ? '' : styles.still}`}>
      <Head>
        <title>{`${tp.title} · ${botName || DEFAULT_BOT_NAME}`}</title>
      </Head>
      <div className={`page-head ${styles.head}`}>
        <div>
          <h1 className="page-title">{tp.title}</h1>
          <p className="page-sub">{tp.sub}</p>
        </div>
      </div>

      <div className={styles.filters}>
        {days !== null && (!nothingYet || boardShown) && <PeriodPicker value={days} onChange={choose} />}
        {view && !nothingYet && <span className={styles.since}>{rangeText(lang, view)}</span>}
        {loading && view && (
          <span className={styles.refreshing} role="status">
            {tp.updating}
            <span className={styles.dots}>…</span>
          </span>
        )}
      </div>

      {error && (
        <div className={styles.errorBanner} role="alert">
          <span className={`px-icon px-icon--croix ${styles.errorIcon}`} aria-hidden="true" />
          <span className={styles.errorText}>
            <strong>{tp.loadFailed}</strong> {error}
            {view && view.days !== days && tp.previousPeriod}
          </span>
          <button type="button" className="btn btn--small" onClick={() => days !== null && load(days)}>
            {t.common.retry}
          </button>
        </div>
      )}

      {!view || !series || !heat ? (
        !error && (
          <div className={`card ${styles.loadingBox}`} aria-busy="true">
            <span className={`px-icon px-icon--note px-icon--l px-anim-sautille ${styles.loadingIcon}`} aria-hidden="true" />
            <span>
              {tp.loading}
              <span className={styles.dots}>…</span>
            </span>
          </div>
        )
      ) : nothingYet ? (
        <section className={`card ${styles.emptyCard} ${styles.rise}`} aria-labelledby="stats-empty-t">
          <span className={`px-icon px-icon--note px-icon--xl ${styles.emptyArt}`} aria-hidden="true" />
          <h2 className={styles.emptyTitle} id="stats-empty-t" tabIndex={-1}>
            {tp.emptyTitle}
          </h2>
          <p className={styles.emptyText}>
            {tp.emptyBefore}
            <code>!play</code>
            {tp.emptyAfter}
          </p>
          <Link href="/" className="btn btn--primary">
            {tp.emptyAction}
          </Link>
        </section>
      ) : (
        <div className={`${styles.body} ${stale ? styles.stale : ''}`} aria-busy={loading}>
          <KpiTiles view={view} series={series} animated={animated} />
          {truncated && (
            <p className={styles.capNote}>{tp.capNote(fmtNumber(lang, view.events.length))}</p>
          )}

          <Members view={view} animated={animated} range={rangeText(lang, view)} onMerge={canMerge ? mergeMembers : undefined} />

          {leaderboard}

          <div className={styles.grid}>
            <Podium
              entries={podium}
              heading={tp.podiumHeading}
              listLabel={tp.podiumList}
              motion={motion}
              hovered={hover}
              onHover={setHover}
              className={`${styles.span7} ${styles.stretch} ${styles.rise}`}
            />
            <RankedBars
              title={tp.topTitle}
              sub={view.top_tracks.length ? tp.topSub(total) : undefined}
              items={trackItems}
              total={total}
              animated={animated}
              highlight={hover}
              onHighlight={setHover}
              limit={8}
              className={`${styles.span5} ${styles.rise}`}
            />
            <DailyChart series={series} animated={animated} className={`${styles.span12} ${styles.rise}`} />
            <Heatmap heat={heat} animated={animated} className={`${styles.span8} ${styles.stretch} ${styles.rise}`} />
            <SourceSplit sources={view.sources} animated={animated} className={`${styles.span4} ${styles.stretch} ${styles.rise}`} />
            <Chronicle view={view} series={series} heat={heat} botName={botName} className={`${styles.span12} ${styles.rise}`} />

            <section className={`card ${styles.chartCard} ${styles.span12} ${styles.rise}`} aria-labelledby="recent-t">
              <h2 className="card-title" id="recent-t">
                {tp.recentTitle}
              </h2>
              <p className={styles.cardSub}>{tp.recentSub(view.recent.length)}</p>
              {view.recent.length ? <RecentTable view={view} /> : <p className="empty">{tp.recentNone}</p>}
            </section>

            {canMerge && !!view.merges?.length && (
              <section className={`card ${styles.span12}`} aria-labelledby="merged-t">
                <h2 className="card-title" id="merged-t" tabIndex={-1}>
                  {tp.mergedTitle}
                </h2>
                <p className={styles.cardSub}>{tp.mergedSub}</p>
                <ul className={styles.merged}>
                  {view.merges.map((m) => {
                    // A nickname's older plays are marked: the same name can be both a person and their older plays.
                    // Said of the merge's side, not of the member now: those plays may follow an identity since.
                    const name = (n: string, linked: boolean) => (linked ? shownName(lang, n) : tp.bare(shownName(lang, n)));
                    const [from, into] = [name(m.from, m.from_linked), name(m.into, m.into_linked)];
                    return (
                      <li key={m.id} className={styles.mergedRow}>
                        <span className={styles.mergedText}>
                          {tp.mergedRow(from, into)}
                          <span className={styles.mergedDate}>
                            {tp.mergedShown(shownName(lang, m.shown))} · {tp.mergedOn(fmtDate(lang, m.t))}
                          </span>
                        </span>
                        <button
                          type="button"
                          className="btn btn--ghost btn--small"
                          onClick={() => unmerge(m.id)}
                          aria-disabled={!!undoing}
                        >
                          {undoing === m.id ? tp.undoing : tp.undo}
                          <span className="visually-hidden"> {tp.undoOf(from, into)}</span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </section>
            )}

            <section className={`card ${styles.span12}`} aria-labelledby="reset-t">
              <h2 className="card-title" id="reset-t" tabIndex={-1}>
                {tp.resetTitle}
              </h2>
              <div className={styles.danger}>
                <p className={styles.dangerText}>
                  {tp.resetText}
                  {resetDenied && <> {resetDenied}</>}
                </p>
                {confirmReset ? (
                  <div
                    className="row"
                    role="group"
                    aria-label={tp.resetConfirm}
                    onKeyDown={(e) => {
                      if (e.key === 'Escape' && !resetting) setConfirmReset(false);
                    }}
                  >
                    {/* aria-disabled rather than disabled: a disabled button would lose keyboard focus. */}
                    <button type="button" className="btn btn--danger" onClick={() => !resetting && reset()} aria-disabled={resetting}>
                      {resetting ? t.common.clearing : tp.resetYes}
                    </button>
                    <button
                      ref={cancelBtn}
                      type="button"
                      className="btn btn--ghost"
                      onClick={() => !resetting && setConfirmReset(false)}
                      aria-disabled={resetting}
                    >
                      {t.common.cancel}
                    </button>
                  </div>
                ) : (
                  <button
                    ref={resetBtn}
                    type="button"
                    className="btn btn--danger"
                    onClick={() => setConfirmReset(true)}
                    disabled={!!resetDenied}
                    title={resetDenied ?? undefined}
                  >
                    {tp.resetButton}
                  </button>
                )}
              </div>
            </section>
          </div>
        </div>
      )}

      {/* Empty history: the hall of fame stays visible if there have already been games. */}
      {nothingYet && boardShown && leaderboard}
    </div>
  );
}
