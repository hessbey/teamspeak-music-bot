import {
  memo,
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type Ref,
} from 'react';

import { SelectDialog } from '@/components/music/Dialog';
import { safeHref } from '@/lib/api';
import { fmtDate, fmtNumber, useLang, useT, type Lang } from '@/lib/i18n';
import type { StatsView, UserStats } from '@/lib/types';
import { fmtListen, fmtPct, nb, pct } from './compute';
import { useMediaQuery } from './hooks';
import { dayAt, shownName } from './locale';
import {
  awardHonors,
  crestColor,
  honorsOf,
  initial,
  metricDef,
  metrics,
  nameMarker,
  ordinal,
  serverOrder,
  sharedNames,
  sortMembers,
  type Honor,
  type MetricKey,
} from './members';
import { messages } from './members.messages';
import ms from './Members.module.css';
import { sourceDef } from './sources';
import styles from './Stats.module.css';

const FIRST = 10;

/** "il y a 3 h", "12 nov. à 21:40" (fr); "3 h ago", "Nov 12 at 9:40 PM" (en). */
function seenText(lang: Lang, t: number, now: number): string {
  const m = messages[lang];
  const d = Math.max(0, now - t);
  if (d < 3600) return m.minutesAgo(Math.max(1, Math.floor(d / 60)));
  if (d < 86_400) return m.hoursAgo(Math.floor(d / 3600));
  return dayAt(lang, new Date(t * 1000));
}

function Crest({ name, big = false }: { name: string; big?: boolean }) {
  const { lang } = useLang();
  return (
    <span className={`${ms.crest} ${big ? ms.crestBig : ''}`} style={{ background: crestColor(name) }} aria-hidden="true">
      {initial(shownName(lang, name))}
    </span>
  );
}

/* ------------------------------------------------------------------ */
/* Honorary titles                                                     */
/* ------------------------------------------------------------------ */

function HonorPlaque({ honor, onOpen, delay }: { honor: Honor; onOpen: (h: Honor, from: HTMLElement) => void; delay: number }) {
  const { lang } = useLang();
  const t = useT(messages);
  const { def, winner, tied, runnerUp } = honor;
  const shown = def.show(winner);
  const names = [winner, ...tied].map((u) => shownName(lang, u.name));
  return (
    <li className={`${ms.plaque} ${styles.rise}`} style={{ animationDelay: `${delay}ms` }}>
      <h3 className={ms.plaqueTitle}>
        <span className={`px-icon px-icon--${def.icon}`} aria-hidden="true" />
        {def.title}
      </h3>
      <div className={ms.plaqueBody}>
        <div className={ms.plaqueWho}>
          <Crest name={winner.name} />
          <span className={ms.plaqueName}>
            {names.join(t.and)}
            {tied.length > 0 && <span className={ms.exaequo}>{t.tied}</span>}
          </span>
        </div>
        <p className={ms.plaqueValue}>
          <span className={ms.plaqueBig}>{shown.big}</span> <span className={ms.plaqueUnit}>{shown.unit}</span>
        </p>
        <p className={ms.plaquePhrase}>{def.phrase(winner)}</p>
        {runnerUp && <p className={ms.plaqueRunner}>{nb(t.ahead(shownName(lang, runnerUp.name), def.show(runnerUp).big))}</p>}
        <button type="button" className={`btn btn--small ${ms.plaqueBtn}`} onClick={(e) => onOpen(honor, e.currentTarget)}>
          {t.viewProfile}
          <span className="visually-hidden"> {t.viewProfileOf(shownName(lang, winner.name))}</span>
        </button>
      </div>
    </li>
  );
}

/* ------------------------------------------------------------------ */
/* Member card                                                         */
/* ------------------------------------------------------------------ */

interface FicheProps {
  user: UserStats;
  view: StatsView;
  rank: number;
  count: number;
  metric: MetricKey;
  honors: Honor[];
  hasListening: boolean;
  id: string;
  headingRef?: Ref<HTMLHeadingElement>;
  onEscape?: () => void;
  /** Administrators: "same person as…" (absent for the others: no button at all). */
  onMerge?: (u: UserStats) => void;
  /** Another member is shown under the same name. */
  namesake: boolean;
}

function Fiche({ user, view, rank, count, metric, honors, hasListening, id, headingRef, onEscape, onMerge, namesake }: FicheProps) {
  const { lang } = useLang();
  const t = useT(messages);
  const won = honorsOf(honors, user.id);
  const fav = user.favorite;
  const favHref = fav ? safeHref(fav.link) : undefined;
  const src = user.top_source ? sourceDef(lang, user.top_source) : null;
  const share = pct(user.listened_secs, view.period.heard_secs);
  const m = metricDef(lang, metric);
  const name = shownName(lang, user.name);
  const listen = (secs: number) => fmtListen(lang, secs);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape' && onEscape) {
      e.preventDefault();
      onEscape();
    }
  };
  return (
    <article id={id} className={ms.fiche} aria-labelledby={`${id}-t`} onKeyDown={onKey}>
      <header className={ms.ficheHead}>
        <Crest name={user.name} big />
        <div className={ms.ficheWho}>
          <h3 className={ms.ficheName} id={`${id}-t`} ref={headingRef} tabIndex={-1}>
            <span className="visually-hidden">{t.profileOf(name)}</span>
            {name}
          </h3>
          <p className={ms.ficheRank}>{nb(t.rankLine(ordinal(lang, rank), count, m.label.toLowerCase()))}</p>
          {user.aka.length > 0 && <p className={ms.ficheAka}>{t.aka(user.aka.map((n) => shownName(lang, n)).join(', '))}</p>}
          {(onMerge || namesake) && !user.linked && <p className={ms.ficheAka}>{t.nicknameOnlyHint}</p>}
        </div>
      </header>
      {won.length > 0 && (
        <ul className={ms.ficheHonors} aria-label={t.honorsLabel}>
          {won.map((h) => (
            <li key={h.key} className="px-chip px-chip--accent">
              <span className={`px-icon px-icon--${h.icon} px-icon--s`} aria-hidden="true" />
              {h.title}
            </li>
          ))}
        </ul>
      )}
      <dl className={ms.facts}>
        <div className={`${ms.fact} ${ms.factWide}`}>
          <dt>{t.metrics.listened_secs.label}</dt>
          <dd>
            {hasListening ? (
              <>
                <span className={ms.factBig}>{user.listened_secs > 0 ? listen(user.listened_secs) : t.zeroListening}</span>
                {user.listened_secs > 0 && view.period.heard_secs > 0 && (
                  <span className={ms.factSub}>{nb(t.shareOfTable(fmtPct(lang, share)))}</span>
                )}
              </>
            ) : (
              <span className={ms.factSub}>{t.notCounted}</span>
            )}
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>{t.metrics.tracks_heard.label}</dt>
          <dd>
            <span className={ms.factNum}>{hasListening ? fmtNumber(lang, user.tracks_heard) : '—'}</span>
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>{t.metrics.requested.label}</dt>
          <dd>
            <span className={ms.factNum}>{fmtNumber(lang, user.requested)}</span>
            {user.requested > 0 && <span className={ms.factSub}>{nb(t.ofMusic(listen(user.requested_secs)))}</span>}
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>{t.metrics.distinct_requested.label}</dt>
          <dd>
            <span className={ms.factNum}>{fmtNumber(lang, user.distinct_requested)}</span>
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>{t.metrics.skips.label}</dt>
          <dd>
            <span className={ms.factNum}>{fmtNumber(lang, user.skips)}</span>
          </dd>
        </div>
      </dl>
      <dl className={ms.details}>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--coeur px-icon--s" aria-hidden="true" /> {t.favorite}
          </dt>
          <dd>
            {fav ? (
              <>
                {favHref ? (
                  <a href={favHref} target="_blank" rel="noopener noreferrer" className={ms.favTitle}>
                    {fav.title}
                  </a>
                ) : (
                  <span className={ms.favTitle}>{fav.title}</span>
                )}{' '}
                <span className={ms.factSub}>{nb(t.requestedTimes(fav.plays))}</span>
              </>
            ) : (
              <span className={ms.factSub}>{t.requestedNothing}</span>
            )}
          </dd>
        </div>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--note px-icon--s" aria-hidden="true" /> {t.favoriteSource}
          </dt>
          <dd>
            {src ? (
              <span className={styles.srcTag}>
                <span className={styles.srcDot} style={{ background: src.color }} aria-hidden="true" />
                {src.label}
              </span>
            ) : (
              <span className={ms.factSub}>—</span>
            )}
          </dd>
        </div>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--porte px-icon--s" aria-hidden="true" /> {t.firstSeen}
          </dt>
          <dd>
            {user.first_seen ? <time dateTime={new Date(user.first_seen * 1000).toISOString()}>{fmtDate(lang, user.first_seen)}</time> : '—'}
          </dd>
        </div>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--horloge px-icon--s" aria-hidden="true" /> {t.lastSeen}
          </dt>
          <dd>
            {user.last_seen ? (
              <time dateTime={new Date(user.last_seen * 1000).toISOString()} title={fmtDate(lang, user.last_seen)}>
                {seenText(lang, user.last_seen, view.now)}
              </time>
            ) : (
              '—'
            )}
          </dd>
        </div>
      </dl>
      {onMerge && (
        <div className={ms.ficheAdmin}>
          <button type="button" className="btn btn--ghost btn--small" onClick={() => onMerge(user)}>
            <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
            {t.sameAs}
          </button>
        </div>
      )}
    </article>
  );
}

/* ------------------------------------------------------------------ */
/* Full section                                                        */
/* ------------------------------------------------------------------ */

interface Props {
  view: StatsView;
  animated: boolean;
  range: string;
  /** Administrators: merge `from` into the member `into` (`UserStats.id`). Resolves to true once
   *  done and the statistics reloaded. Absent for the others. */
  onMerge?: (from: UserStats, into: string) => Promise<boolean>;
}

function Members({ view, animated, range, onMerge }: Props) {
  const { lang } = useLang();
  const t = useT(messages);
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const users = view.users;
  const p = view.period;
  // Old history: nobody has listening time (only counted since the bot update).
  const hasListening = p.heard_secs > 0 || users.some((u) => u.listened_secs > 0);
  const [metric, setMetric] = useState<MetricKey>(hasListening ? 'listened_secs' : 'requested');
  const [selected, setSelected] = useState<string | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const [asTable, setAsTable] = useState(false);
  const wide = useMediaQuery('(min-width: 960px)');
  const ficheHeading = useRef<HTMLHeadingElement>(null);
  const listRef = useRef<HTMLOListElement>(null);
  const ficheBox = useRef<HTMLDivElement>(null);
  // Each focus request on the card increments this counter: rendering happens even when the
  // displayed member does not change (Enter again on the same plate or the same row).
  const [focusFiche, setFocusFiche] = useState(0);
  // "Voir la fiche" button of a plate that opened the card: Escape brings focus back there.
  const opener = useRef<HTMLElement | null>(null);
  // Member being merged into another one (dialog open).
  const [merging, setMerging] = useState<UserStats | null>(null);

  // New period: back to listening time if it exists, otherwise to requests.
  useEffect(() => {
    if (!hasListening && (metric === 'listened_secs' || metric === 'tracks_heard')) setMetric('requested');
  }, [hasListening, metric]);

  // List truncated by the server: only the members at the top of its ranking are known.
  const cutBy: MetricKey | null = view.users_truncated ? serverOrder(hasListening) : null;
  const honors = useMemo(() => awardHonors(lang, users, cutBy), [lang, users, cutBy]);
  const sorted = useMemo(() => sortMembers(users, metric), [users, metric]);
  const def = metricDef(lang, metric);
  const allMetrics = metrics(lang);
  const max = Math.max(1, ...sorted.map((u) => u[metric]));
  const shownList = all ? sorted : sorted.slice(0, FIRST);
  // Members shown under the same name are told apart: the older plays of a nickname are marked.
  const shared = useMemo(() => sharedNames(users), [users]);
  const marker = (u: UserStats) => {
    const m = nameMarker(lang, u, shared, !!onMerge);
    return m && <span className={ms.bare}> ({m})</span>;
  };

  // On a large screen the card always shows someone: the chosen member, otherwise the top of the leaderboard.
  const pinned = sorted.find((u) => u.id === selected) ?? null;
  const previewed = sorted.find((u) => u.id === preview) ?? null;
  const ficheUser = previewed ?? pinned ?? (wide ? (sorted[0] ?? null) : null);
  const ficheId = `${uid}-fiche`;

  useEffect(() => {
    if (focusFiche > 0) ficheHeading.current?.focus();
  }, [focusFiche]);

  const choose = useCallback(
    (id: string, viaKeyboard: boolean) => {
      setPreview(null);
      opener.current = null;
      setSelected((cur) => (!wide && cur === id ? null : id));
      // With the keyboard, on a large screen, focus is taken into the card (Escape to go back).
      if (viaKeyboard && wide) setFocusFiche((n) => n + 1);
    },
    [wide],
  );

  const backToRow = useCallback(() => {
    const from = opener.current;
    opener.current = null;
    if (from?.isConnected) {
      from.focus();
      return;
    }
    const id = ficheUser?.id;
    if (!id) return;
    const row = listRef.current?.querySelector<HTMLButtonElement>(`button[data-member="${CSS.escape(id)}"]`);
    row?.focus();
  }, [ficheUser]);

  const openHonor = (h: Honor, from: HTMLElement) => {
    opener.current = from;
    setMetric(h.def.metric);
    setAsTable(false);
    const idx = sortMembers(users, h.def.metric).findIndex((u) => u.id === h.winner.id);
    if (idx >= FIRST) setAll(true);
    setPreview(null);
    setSelected(h.winner.id);
    setFocusFiche((n) => n + 1);
  };

  // The other members, by name; those known by a nickname only are marked.
  const mergeOptions = useMemo(
    () =>
      merging
        ? users
            .filter((u) => u.id !== merging.id)
            .map((u) => ({ value: u.id, label: `${shownName(lang, u.name)}${u.linked ? '' : ` (${t.nicknameOnly})`}` }))
            .sort((a, b) => a.label.localeCompare(b.label, lang, { sensitivity: 'base' }))
        : [],
    [merging, users, lang, t.nicknameOnly],
  );

  const merge = async (into: string) => {
    if (!merging || !onMerge) return false;
    const ok = await onMerge(merging, into);
    if (ok) {
      // The merged member is gone: the card shows the one it now counts as.
      setPreview(null);
      setSelected(into);
      requestAnimationFrame(() => setFocusFiche((n) => n + 1));
    }
    return ok;
  };

  const rankOf = (u: UserStats) => sorted.indexOf(u);

  if (users.length === 0) {
    return (
      <section className={ms.section} aria-labelledby={`${uid}-t`}>
        <div className={ms.head}>
          <h2 className={ms.title} id={`${uid}-t`}>
            {t.title}
          </h2>
        </div>
        <div className={`card ${ms.emptyCard}`}>
          <span className="px-icon px-icon--porte px-icon--xl" aria-hidden="true" />
          <p className={ms.emptyText}>{p.plays === 0 ? t.emptyNoPlays : t.emptyDashboard}</p>
        </div>
      </section>
    );
  }

  const sortControl = (
    <fieldset className={ms.sort}>
      <legend className={ms.sortLegend}>{t.sortBy}</legend>
      <div className={ms.sortOpts}>
        {allMetrics.map((m) => {
          const off = !hasListening && (m.key === 'listened_secs' || m.key === 'tracks_heard');
          return (
            <label key={m.key} className={ms.sortOpt}>
              <input
                type="radio"
                name={`${uid}-tri`}
                value={m.key}
                checked={metric === m.key}
                disabled={off}
                onChange={() => setMetric(m.key)}
              />
              <span className={ms.sortText}>{m.label}</span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );

  const table = (
    <div className={`${styles.tableScroll} ${ms.tableWrap}`} tabIndex={0} role="region" aria-label={t.tableLabel}>
      <table className={`${styles.table} ${ms.table}`}>
        <caption className="visually-hidden">
          {t.tableCaption(def.label.toLowerCase())}
        </caption>
        <thead>
          <tr>
            <th scope="col" className={styles.num}>
              {t.rank}
            </th>
            <th scope="col">{t.member}</th>
            {allMetrics.map((m) => (
              <th key={m.key} scope="col" className={styles.num} aria-sort={metric === m.key ? 'descending' : undefined}>
                <button
                  type="button"
                  className={`${ms.thBtn} ${metric === m.key ? ms.thBtnOn : ''}`}
                  onClick={() => setMetric(m.key)}
                  disabled={!hasListening && (m.key === 'listened_secs' || m.key === 'tracks_heard')}
                >
                  {m.short}
                  {metric === m.key && <span className="px-icon px-icon--bas px-icon--s" aria-hidden="true" />}
                </button>
              </th>
            ))}
            <th scope="col">{t.favorite}</th>
            <th scope="col">{t.lastSeen}</th>
          </tr>
        </thead>
        <tbody>
          {sorted.map((u, i) => (
            <tr key={u.id}>
              <td className={styles.num}>{i + 1}</td>
              <th scope="row">
                {shownName(lang, u.name)}
                {marker(u)}
              </th>
              {allMetrics.map((m) => (
                <td key={m.key} className={styles.num}>
                  {(m.key === 'listened_secs' || m.key === 'tracks_heard') && !hasListening ? '—' : m.fmt(u[m.key])}
                </td>
              ))}
              <td className={ms.favCell} title={u.favorite?.title}>
                {u.favorite ? `${u.favorite.title} (×${u.favorite.plays})` : '—'}
              </td>
              <td className={ms.nowrap}>{u.last_seen ? seenText(lang, u.last_seen, view.now) : '—'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );

  const fiche = (u: UserStats, inline: boolean) => (
    <Fiche
      user={u}
      view={view}
      rank={rankOf(u)}
      count={sorted.length}
      metric={metric}
      honors={honors}
      hasListening={hasListening}
      id={inline ? `${ficheId}-${rankOf(u)}` : ficheId}
      headingRef={ficheHeading}
      onEscape={backToRow}
      onMerge={onMerge && users.length > 1 ? setMerging : undefined}
      namesake={shared.has(u.name)}
    />
  );

  return (
    <section className={ms.section} aria-labelledby={`${uid}-t`}>
      <div className={ms.head}>
        <h2 className={ms.title} id={`${uid}-t`}>
          {t.title}
        </h2>
        <p className={ms.sub}>{nb(t.sub(users.length, view.users_truncated, range ? `${range.charAt(0).toLowerCase()}${range.slice(1)}` : ''))}</p>
      </div>

      {!hasListening && (
        <p className={`banner ${ms.note}`} role="note">
          {t.noListeningNote}
        </p>
      )}

      {honors.length > 0 ? (
        <ul
          className={ms.honors}
          aria-label={t.honorsAria}
          // Three columns (two full rows for five or six titles), four for four titles.
          style={{ '--cols': honors.length === 4 ? 4 : 3 } as CSSProperties}
        >
          {honors.map((h, i) => (
            <HonorPlaque key={h.def.key} honor={h} onOpen={openHonor} delay={animated ? 60 * i : 0} />
          ))}
        </ul>
      ) : (
        <div className={`card ${ms.emptyCard}`}>
          <span className="px-icon px-icon--trophee px-icon--xl" aria-hidden="true" />
          <p className={ms.emptyText}>{cutBy ? t.honorsTooMany : t.honorsNotEnough}</p>
        </div>
      )}

      {/* As a table, every column needs the width: the card steps aside. */}
      <div className={`${ms.board} ${asTable ? ms.boardFull : ''}`}>
        <section className={`card ${ms.rankCard}`} aria-labelledby={`${uid}-rk`}>
          <div className={styles.cardHead}>
            <h3 className="card-title" id={`${uid}-rk`}>
              {t.leaderboard}
            </h3>
            <button
              type="button"
              className={`btn btn--ghost btn--small ${styles.toggle}`}
              aria-pressed={asTable}
              title={asTable ? t.backToBoard : t.showAllTable}
              onClick={() => setAsTable((v) => !v)}
            >
              <span className="px-icon px-icon--liste px-icon--s" aria-hidden="true" />
              {t.table}
            </button>
          </div>
          {sortControl}
          {asTable ? (
            table
          ) : (
            <>
              <ol ref={listRef} className={ms.list} aria-label={t.listLabel(def.label.toLowerCase())}>
                {shownList.map((u, i) => {
                  const on = ficheUser?.id === u.id;
                  const isPinned = pinned?.id === u.id || (!pinned && wide && i === 0);
                  const value = u[metric];
                  const empty = def.key === 'listened_secs' && !hasListening;
                  return (
                    <li key={u.id} className={ms.item}>
                      <button
                        type="button"
                        data-member={u.id}
                        className={`${ms.row} ${on ? ms.rowOn : ''} ${styles.rise}`}
                        style={animated ? { animationDelay: `${i * 30}ms` } : undefined}
                        aria-pressed={isPinned}
                        aria-controls={wide ? ficheId : undefined}
                        aria-expanded={wide ? undefined : pinned?.id === u.id}
                        onClick={(e: MouseEvent) => choose(u.id, e.detail === 0)}
                        onPointerEnter={(e) => wide && e.pointerType === 'mouse' && setPreview(u.id)}
                        onPointerLeave={(e) => e.pointerType === 'mouse' && setPreview(null)}
                        onFocus={() => wide && setPreview(u.id)}
                        onBlur={(e) => {
                          // Focus moves from the row to the card: this member is pinned, otherwise the card would go back
                          // to the pinned member (or the first one) and the targeted element would disappear.
                          const next = e.relatedTarget;
                          if (wide && next instanceof Node && ficheBox.current?.contains(next)) {
                            opener.current = null;
                            setSelected(u.id);
                          }
                          setPreview(null);
                        }}
                      >
                        <span className={`${ms.rank} ${i < 3 ? ms[`rank${i + 1}`] : ''}`}>
                          <span className="visually-hidden">{t.rankPrefix(ordinal(lang, i))}</span>
                          <span aria-hidden="true">{i + 1}</span>
                        </span>
                        <Crest name={u.name} />
                        <span className={ms.rowMain}>
                          <span className={ms.rowName}>
                            {shownName(lang, u.name)}
                            {marker(u)}
                          </span>
                          <span className={styles.bar} aria-hidden="true">
                            {value > 0 && (
                              <span
                                className={styles.barFill}
                                style={
                                  {
                                    '--ratio': (value / max).toFixed(4),
                                    '--fill': on ? 'var(--series-active)' : undefined,
                                    animationDelay: `${80 + i * 30}ms`,
                                  } as CSSProperties
                                }
                              />
                            )}
                          </span>
                        </span>
                        <span className={ms.rowValue}>
                          <span aria-hidden="true">{empty ? '—' : def.fmt(value)}</span>
                          <span className="visually-hidden">, {empty ? t.notCountedYet : def.spoken(value)}</span>
                        </span>
                      </button>
                      {!wide && pinned?.id === u.id && <div className={ms.inlineFiche}>{fiche(u, true)}</div>}
                    </li>
                  );
                })}
              </ol>
              {sorted.length > FIRST && (
                <button
                  type="button"
                  className={`btn btn--ghost btn--small ${styles.more}`}
                  onClick={() => setAll((v) => !v)}
                  aria-expanded={all}
                >
                  {all ? t.showLess : t.showAll(sorted.length)}
                </button>
              )}
            </>
          )}
          <p className={ms.foot}>
            {t.foot}{' '}
            {cutBy && nb(t.cutNote(users.length, metricDef(lang, cutBy).label.toLowerCase()))}
            {asTable ? t.hintTable : wide ? t.hintWide : t.hintNarrow}
          </p>
        </section>

        {wide && !asTable && ficheUser && (
          <div ref={ficheBox} className={`card ${ms.ficheCard}`}>
            {fiche(ficheUser, false)}
          </div>
        )}
      </div>
      {onMerge && (
        <SelectDialog
          open={!!merging}
          title={merging ? t.mergeTitle(shownName(lang, merging.name)) : ''}
          message={merging ? <p>{t.mergeText(shownName(lang, merging.name))}</p> : undefined}
          label={t.mergeLabel}
          options={mergeOptions}
          placeholder={t.mergePlaceholder}
          submitLabel={t.mergeSubmit}
          onSubmit={merge}
          onClose={() => setMerging(null)}
        />
      )}
    </section>
  );
}

export default memo(Members);
