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

import { safeHref } from '@/lib/api';
import { fmtDate, plural } from '@/lib/format';
import type { StatsView, UserStats } from '@/lib/types';
import { fmtListen, fmtPct, nb, pct } from './compute';
import { useMediaQuery } from './hooks';
import {
  awardHonors,
  crestColor,
  dePrefix,
  honorsOf,
  initial,
  METRICS,
  metricDef,
  ordinal,
  serverOrder,
  sortMembers,
  type Honor,
  type MetricKey,
} from './members';
import ms from './Members.module.css';
import { sourceDef } from './sources';
import styles from './Stats.module.css';

const FIRST = 10;

const dayFmt = new Intl.DateTimeFormat('fr-FR', {
  day: 'numeric',
  month: 'short',
});
const timeFmt = new Intl.DateTimeFormat('fr-FR', {
  hour: '2-digit',
  minute: '2-digit',
});

/** "il y a 3 h", "hier", "12 nov. à 21:40". */
function seenText(t: number, now: number): string {
  const d = Math.max(0, now - t);
  if (d < 3600) return `il y a ${Math.max(1, Math.floor(d / 60))} min`;
  if (d < 86_400) return `il y a ${Math.floor(d / 3600)} h`;
  const day = new Date(t * 1000);
  return `${dayFmt.format(day)} à ${timeFmt.format(day)}`;
}

function Crest({ name, big = false }: { name: string; big?: boolean }) {
  return (
    <span className={`${ms.crest} ${big ? ms.crestBig : ''}`} style={{ background: crestColor(name) }} aria-hidden="true">
      {initial(name)}
    </span>
  );
}

/* ------------------------------------------------------------------ */
/* Honorary titles                                                     */
/* ------------------------------------------------------------------ */

function HonorPlaque({ honor, onOpen, delay }: { honor: Honor; onOpen: (h: Honor, from: HTMLElement) => void; delay: number }) {
  const { def, winner, tied, runnerUp } = honor;
  const shown = def.show(winner);
  const names = [winner, ...tied].map((u) => u.name);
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
            {names.join(' et ')}
            {tied.length > 0 && <span className={ms.exaequo}> (ex æquo)</span>}
          </span>
        </div>
        <p className={ms.plaqueValue}>
          <span className={ms.plaqueBig}>{shown.big}</span> <span className={ms.plaqueUnit}>{shown.unit}</span>
        </p>
        <p className={ms.plaquePhrase}>{def.phrase(winner)}</p>
        {runnerUp && <p className={ms.plaqueRunner}>{nb(`Devant ${runnerUp.name} (${def.show(runnerUp).big})`)}</p>}
        <button type="button" className={`btn btn--small ${ms.plaqueBtn}`} onClick={(e) => onOpen(honor, e.currentTarget)}>
          Voir la fiche
          <span className="visually-hidden"> {`${dePrefix(winner.name)}${winner.name}`}</span>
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
}

function Fiche({ user, view, rank, count, metric, honors, hasListening, id, headingRef, onEscape }: FicheProps) {
  const won = honorsOf(honors, user.name);
  const fav = user.favorite;
  const favHref = fav ? safeHref(fav.link) : undefined;
  const src = user.top_source ? sourceDef(user.top_source) : null;
  const share = pct(user.listened_secs, view.period.heard_secs);
  const m = metricDef(metric);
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
            <span className="visually-hidden">{`Fiche ${dePrefix(user.name)}`}</span>
            {user.name}
          </h3>
          <p className={ms.ficheRank}>{nb(`${ordinal(rank)} sur ${count} · ${m.label.toLowerCase()}`)}</p>
        </div>
      </header>
      {won.length > 0 && (
        <ul className={ms.ficheHonors} aria-label="Titres honorifiques">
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
          <dt>Temps d&apos;écoute</dt>
          <dd>
            {hasListening ? (
              <>
                <span className={ms.factBig}>{user.listened_secs > 0 ? fmtListen(user.listened_secs) : '0 min'}</span>
                {user.listened_secs > 0 && view.period.heard_secs > 0 && (
                  <span className={ms.factSub}>{nb(`${fmtPct(share)} de l'écoute de la tablée`)}</span>
                )}
              </>
            ) : (
              <span className={ms.factSub}>Pas encore compté sur cette période</span>
            )}
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>Titres entendus</dt>
          <dd>
            <span className={ms.factNum}>{hasListening ? user.tracks_heard.toLocaleString('fr-FR') : '—'}</span>
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>Titres demandés</dt>
          <dd>
            <span className={ms.factNum}>{user.requested.toLocaleString('fr-FR')}</span>
            {user.requested > 0 && <span className={ms.factSub}>{nb(`${fmtListen(user.requested_secs)} de musique`)}</span>}
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>Titres différents</dt>
          <dd>
            <span className={ms.factNum}>{user.distinct_requested.toLocaleString('fr-FR')}</span>
          </dd>
        </div>
        <div className={ms.fact}>
          <dt>Titres passés</dt>
          <dd>
            <span className={ms.factNum}>{user.skips.toLocaleString('fr-FR')}</span>
          </dd>
        </div>
      </dl>
      <dl className={ms.details}>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--coeur px-icon--s" aria-hidden="true" /> Titre préféré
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
                <span className={ms.factSub}>{nb(`demandé ${plural(fav.plays, 'fois', 'fois')}`)}</span>
              </>
            ) : (
              <span className={ms.factSub}>N&apos;a rien demandé</span>
            )}
          </dd>
        </div>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--note px-icon--s" aria-hidden="true" /> Source préférée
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
            <span className="px-icon px-icon--porte px-icon--s" aria-hidden="true" /> Première venue
          </dt>
          <dd>
            {user.first_seen ? <time dateTime={new Date(user.first_seen * 1000).toISOString()}>{fmtDate(user.first_seen)}</time> : '—'}
          </dd>
        </div>
        <div className={ms.detail}>
          <dt>
            <span className="px-icon px-icon--horloge px-icon--s" aria-hidden="true" /> Dernière venue
          </dt>
          <dd>
            {user.last_seen ? (
              <time dateTime={new Date(user.last_seen * 1000).toISOString()} title={fmtDate(user.last_seen)}>
                {seenText(user.last_seen, view.now)}
              </time>
            ) : (
              '—'
            )}
          </dd>
        </div>
      </dl>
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
}

function Members({ view, animated, range }: Props) {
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

  // New period: back to listening time if it exists, otherwise to requests.
  useEffect(() => {
    if (!hasListening && (metric === 'listened_secs' || metric === 'tracks_heard')) setMetric('requested');
  }, [hasListening, metric]);

  // List truncated by the server: only the members at the top of its ranking are known.
  const cutBy: MetricKey | null = view.users_truncated ? serverOrder(hasListening) : null;
  const honors = useMemo(() => awardHonors(users, cutBy), [users, cutBy]);
  const sorted = useMemo(() => sortMembers(users, metric), [users, metric]);
  const def = metricDef(metric);
  const max = Math.max(1, ...sorted.map((u) => u[metric]));
  const shownList = all ? sorted : sorted.slice(0, FIRST);

  // On a large screen the card always shows someone: the chosen member, otherwise the top of the leaderboard.
  const pinned = sorted.find((u) => u.name === selected) ?? null;
  const previewed = sorted.find((u) => u.name === preview) ?? null;
  const ficheUser = previewed ?? pinned ?? (wide ? (sorted[0] ?? null) : null);
  const ficheId = `${uid}-fiche`;

  useEffect(() => {
    if (focusFiche > 0) ficheHeading.current?.focus();
  }, [focusFiche]);

  const choose = useCallback(
    (name: string, viaKeyboard: boolean) => {
      setPreview(null);
      opener.current = null;
      setSelected((cur) => (!wide && cur === name ? null : name));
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
    const name = ficheUser?.name;
    if (!name) return;
    const row = listRef.current?.querySelector<HTMLButtonElement>(`button[data-member="${CSS.escape(name)}"]`);
    row?.focus();
  }, [ficheUser]);

  const openHonor = (h: Honor, from: HTMLElement) => {
    opener.current = from;
    setMetric(h.def.metric);
    setAsTable(false);
    const idx = sortMembers(users, h.def.metric).findIndex((u) => u.name === h.winner.name);
    if (idx >= FIRST) setAll(true);
    setPreview(null);
    setSelected(h.winner.name);
    setFocusFiche((n) => n + 1);
  };

  const rankOf = (u: UserStats) => sorted.indexOf(u);

  if (users.length === 0) {
    return (
      <section className={ms.section} aria-labelledby={`${uid}-t`}>
        <div className={ms.head}>
          <h2 className={ms.title} id={`${uid}-t`}>
            Les membres
          </h2>
        </div>
        <div className={`card ${ms.emptyCard}`}>
          <span className="px-icon px-icon--porte px-icon--xl" aria-hidden="true" />
          <p className={ms.emptyText}>
            {p.plays === 0
              ? 'Personne n’a poussé la porte de la taverne sur cette période. Essaie une période plus longue.'
              : 'Aucun membre repéré : les titres de cette période ont été lancés depuis le tableau de bord, sans personne dans le canal du bot.'}
          </p>
        </div>
      </section>
    );
  }

  const sortControl = (
    <fieldset className={ms.sort}>
      <legend className={ms.sortLegend}>Classer par</legend>
      <div className={ms.sortOpts}>
        {METRICS.map((m) => {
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
    <div className={`${styles.tableScroll} ${ms.tableWrap}`} tabIndex={0} role="region" aria-label="Tableau des membres">
      <table className={`${styles.table} ${ms.table}`}>
        <caption className="visually-hidden">
          Membres de la période, classés par {def.label.toLowerCase()}. Les boutons des en-têtes changent le classement.
        </caption>
        <thead>
          <tr>
            <th scope="col" className={styles.num}>
              Rang
            </th>
            <th scope="col">Membre</th>
            {METRICS.map((m) => (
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
            <th scope="col">Titre préféré</th>
            <th scope="col">Dernière venue</th>
          </tr>
        </thead>
        <tbody>
          {sorted.map((u, i) => (
            <tr key={u.name}>
              <td className={styles.num}>{i + 1}</td>
              <th scope="row">{u.name}</th>
              {METRICS.map((m) => (
                <td key={m.key} className={styles.num}>
                  {(m.key === 'listened_secs' || m.key === 'tracks_heard') && !hasListening ? '—' : m.fmt(u[m.key])}
                </td>
              ))}
              <td className={ms.favCell} title={u.favorite?.title}>
                {u.favorite ? `${u.favorite.title} (×${u.favorite.plays})` : '—'}
              </td>
              <td className={ms.nowrap}>{u.last_seen ? seenText(u.last_seen, view.now) : '—'}</td>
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
    />
  );

  return (
    <section className={ms.section} aria-labelledby={`${uid}-t`}>
      <div className={ms.head}>
        <h2 className={ms.title} id={`${uid}-t`}>
          Les membres
        </h2>
        <p className={ms.sub}>
          {nb(
            `${view.users_truncated ? `Plus de ${users.length.toLocaleString('fr-FR')} habitués` : plural(users.length, 'habitué', 'habitués')} ${range ? `· ${range.charAt(0).toLowerCase()}${range.slice(1)}` : ''}. Qui écoute, qui demande, qui passe…`,
          )}
        </p>
      </div>

      {!hasListening && (
        <p className={`banner ${ms.note}`} role="note">
          Le temps d&apos;écoute de chacun est compté depuis la mise à jour du bot qui l&apos;a introduit : les écoutes plus anciennes
          n&apos;en ont pas. En attendant, le classement se fait sur les titres demandés.
        </p>
      )}

      {honors.length > 0 ? (
        <ul
          className={ms.honors}
          aria-label="Titres honorifiques de la période"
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
          <p className={ms.emptyText}>
            {cutBy
              ? 'Trop de monde sur cette période pour départager les titres honorifiques : essaie une période plus courte.'
              : 'Pas encore assez d’écoutes pour décerner des titres sur cette période : reviens après quelques soirées.'}
          </p>
        </div>
      )}

      {/* As a table, every column needs the width: the card steps aside. */}
      <div className={`${ms.board} ${asTable ? ms.boardFull : ''}`}>
        <section className={`card ${ms.rankCard}`} aria-labelledby={`${uid}-rk`}>
          <div className={styles.cardHead}>
            <h3 className="card-title" id={`${uid}-rk`}>
              Le classement
            </h3>
            <button
              type="button"
              className={`btn btn--ghost btn--small ${styles.toggle}`}
              aria-pressed={asTable}
              title={asTable ? 'Revenir au classement' : 'Voir tous les chiffres en tableau'}
              onClick={() => setAsTable((v) => !v)}
            >
              <span className="px-icon px-icon--liste px-icon--s" aria-hidden="true" />
              Tableau
            </button>
          </div>
          {sortControl}
          {asTable ? (
            table
          ) : (
            <>
              <ol ref={listRef} className={ms.list} aria-label={`Classement par ${def.label.toLowerCase()}`}>
                {shownList.map((u, i) => {
                  const on = ficheUser?.name === u.name;
                  const isPinned = pinned?.name === u.name || (!pinned && wide && i === 0);
                  const value = u[metric];
                  const empty = def.key === 'listened_secs' && !hasListening;
                  return (
                    <li key={u.name} className={ms.item}>
                      <button
                        type="button"
                        data-member={u.name}
                        className={`${ms.row} ${on ? ms.rowOn : ''} ${styles.rise}`}
                        style={animated ? { animationDelay: `${i * 30}ms` } : undefined}
                        aria-pressed={isPinned}
                        aria-controls={wide ? ficheId : undefined}
                        aria-expanded={wide ? undefined : pinned?.name === u.name}
                        onClick={(e: MouseEvent) => choose(u.name, e.detail === 0)}
                        onPointerEnter={(e) => wide && e.pointerType === 'mouse' && setPreview(u.name)}
                        onPointerLeave={(e) => e.pointerType === 'mouse' && setPreview(null)}
                        onFocus={() => wide && setPreview(u.name)}
                        onBlur={(e) => {
                          // Focus moves from the row to the card: this member is pinned, otherwise the card would go back
                          // to the pinned member (or the first one) and the targeted element would disappear.
                          const next = e.relatedTarget;
                          if (wide && next instanceof Node && ficheBox.current?.contains(next)) {
                            opener.current = null;
                            setSelected(u.name);
                          }
                          setPreview(null);
                        }}
                      >
                        <span className={`${ms.rank} ${i < 3 ? ms[`rank${i + 1}`] : ''}`}>
                          <span className="visually-hidden">{ordinal(i)} : </span>
                          <span aria-hidden="true">{i + 1}</span>
                        </span>
                        <Crest name={u.name} />
                        <span className={ms.rowMain}>
                          <span className={ms.rowName}>{u.name}</span>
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
                          <span className="visually-hidden">, {empty ? 'pas encore compté' : def.spoken(value)}</span>
                        </span>
                      </button>
                      {!wide && pinned?.name === u.name && <div className={ms.inlineFiche}>{fiche(u, true)}</div>}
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
                  {all ? 'Réduire' : `Voir les ${sorted.length} membres`}
                </button>
              )}
            </>
          )}
          <p className={ms.foot}>
            Temps d&apos;écoute : la musique réellement jouée (pauses exclues) pendant qu&apos;on est dans le canal du bot, le son non
            coupé, sans être marqué absent, et que le bot a le droit de parler ; le micro coupé compte. Mettre le bot en sourdine pour soi
            seul est aussi exclu quand le serveur autorise le bot à lire les informations de connexion ; seule la baisse du volume du bot
            dans son propre client reste invisible. Compté depuis la mise à jour qui l&apos;a introduit.{' '}
            {cutBy &&
              nb(
                `Seuls les ${users.length} premiers au classement par ${metricDef(cutBy).label.toLowerCase()} sont listés : les autres classements ne portent que sur eux, et les titres honorifiques qui se jouent sur une autre mesure ne sont pas décernés. `,
              )}
            {asTable
              ? 'Les en-têtes de colonne changent le classement.'
              : wide
                ? 'Survole ou choisis un membre pour voir sa fiche.'
                : 'Touche un membre pour ouvrir sa fiche.'}
          </p>
        </section>

        {wide && !asTable && ficheUser && (
          <div ref={ficheBox} className={`card ${ms.ficheCard}`}>
            {fiche(ficheUser, false)}
          </div>
        )}
      </div>
    </section>
  );
}

export default memo(Members);
