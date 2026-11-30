// Dialog (native modal dialog): detailed list of a playlist's tracks.

import { memo, useEffect, useMemo, useRef, useState } from 'react';

import { PLAYLIST_IN_GAME } from '@/components/access';
import { api, hasCode, safeHref } from '@/lib/api';
import { fmtDate, fmtDuration, plural } from '@/lib/format';
import type { Playlist, PlaylistSummary, PlayMode, SavedTrack } from '@/lib/types';
import { IconClose, IconExternal, IconPlay, IconSearch, IconWarn } from './Icons';
import PlayOptions, { allowedMode } from './PlayOptions';
import SourceCrest, { sourceClass, sourceLabel } from './SourceCrest';
import styles from './TracksDialog.module.css';
import { errorText, fmtTotal, fold, sourceHref } from './util';

const PAGE = 200;

interface Row {
  t: SavedTrack;
  n: number;
}

interface Props {
  /** Playlist to show (null: dialog closed). */
  summary: PlaylistSummary | null;
  animate: boolean;
  defaultMode: PlayMode;
  defaultShuffle: boolean;
  /** Reasons for refusals, or null: play (add, next), replace the queue. */
  playDenied: string | null;
  replaceDenied: string | null;
  onClose: () => void;
  /** Starts the playlist; returns the error message, if any. It is shown inside the dialog:
     *  toasts go under a modal dialog (the browser's top layer). */
  onPlay: (p: PlaylistSummary, mode: PlayMode, shuffle: boolean) => Promise<string | null>;
}

/** Rows of the list: only recomputed if the displayed tracks change
 *  (not on every refresh of the bot state). */
const TrackRows = memo(function TrackRows({ rows }: { rows: Row[] }) {
  return (
    <ol className={styles.list}>
      {rows.map(({ t, n }) => {
        const link = safeHref(t.link) ?? ('Url' in t.source ? safeHref(t.source.Url) : undefined);
        return (
          <li key={n} className={styles.row}>
            <span className={styles.num}>{n}</span>
            <span className={styles.trackTitle}>{t.title}</span>
            <span className={styles.dur}>
              {t.duration != null ? (
                fmtDuration(t.duration)
              ) : (
                <>
                  <span aria-hidden="true">—</span>
                  <span className="visually-hidden">durée inconnue</span>
                </>
              )}
            </span>
            {link ? (
              <a className={styles.link} href={link} target="_blank" rel="noopener noreferrer" aria-label={`Ouvrir « ${t.title} » (nouvel onglet)`}>
                <IconExternal />
              </a>
            ) : (
              <span className={styles.link} aria-hidden="true" />
            )}
          </li>
        );
      })}
    </ol>
  );
});

function TracksDialog({ summary, animate, defaultMode, defaultShuffle, playDenied, replaceDenied, onClose, onPlay }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  /** The current gesture started on the backdrop (not inside the box). */
  const downOnBackdrop = useRef(false);
  const [data, setData] = useState<Playlist | null>(null);
  const [error, setError] = useState('');
  const [playError, setPlayError] = useState('');
  const [query, setQuery] = useState('');
  const [shown, setShown] = useState(PAGE);
  const [mode, setMode] = useState<PlayMode>(defaultMode);
  const [shuffle, setShuffle] = useState(defaultShuffle);
  const [busy, setBusy] = useState(false);
  const [closing, setClosing] = useState(false);

  const id = summary?.id ?? null;

  // Opening / closing of the native dialog. Focus goes to "Fermer" (not to the first link).
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (id && !d.open) {
      d.showModal();
      setClosing(false);
      closeRef.current?.focus();
    }
    if (!id && d.open) d.close();
  }, [id]);

  // Loading the tracks.
  useEffect(() => {
    if (!id) return;
    let alive = true;
    setData(null);
    setError('');
    setPlayError('');
    setQuery('');
    setShown(PAGE);
    setMode(allowedMode(defaultMode, { replace: replaceDenied }));
    setShuffle(defaultShuffle);
    api
      .playlist(id)
      .then((p) => alive && setData(p))
      // Playlist drawn by the current blind test: the bot does not show its tracks.
      .catch((e) => alive && setError(hasCode(e, 'locked') ? PLAYLIST_IN_GAME : errorText('Lecture des titres', e)));
    return () => {
      alive = false;
    };
    // The default settings are only read on opening.
  }, [id]); // eslint-disable-line react-hooks/exhaustive-deps

  // On desktop, once the tracks are loaded, the search field takes focus
  // (unless the user has already moved it).
  useEffect(() => {
    if (!data || !searchRef.current) return;
    if (!window.matchMedia?.('(pointer: fine) and (min-width: 641px)').matches) return;
    if (document.activeElement === closeRef.current) searchRef.current.focus();
  }, [data]);

  // Permission removed while the dialog is open: "Remplacer la file" gives way to "Ajouter à la fin".
  useEffect(() => {
    if (replaceDenied && mode === 'replace') setMode('append');
  }, [replaceDenied, mode]);

  const filtered = useMemo<Row[]>(() => {
    if (!data) return [];
    const q = fold(query.trim());
    const all = data.tracks.map((t, i) => ({ t, n: i + 1 }));
    return q ? all.filter(({ t }) => fold(t.title).includes(q)) : all;
  }, [data, query]);
  const rows = useMemo(() => filtered.slice(0, shown), [filtered, shown]);

  const stats = useMemo(() => {
    if (!data) return null;
    let known = 0;
    let unknown = 0;
    let searched = 0;
    for (const t of data.tracks) {
      if (t.duration == null) unknown++;
      else known += t.duration;
      if ('Search' in t.source) searched++;
    }
    return { known, unknown, searched };
  }, [data]);
  const known = stats ? stats.known : summary?.duration ?? 0;
  const unknown = stats?.unknown ?? 0;
  const searched = stats?.searched ?? 0;

  function requestClose() {
    if (!animate) {
      onClose();
      return;
    }
    setClosing(true);
    setTimeout(onClose, 180);
  }

  // "Jouer" stays focusable while sending (aria-disabled rather than disabled): disabled, it would
  // send focus back to <body>, outside the modal dialog, and a failure would leave the keyboard lost.
  async function play() {
    if (!summary || busy || playDenied || (mode === 'replace' && replaceDenied)) return;
    setBusy(true);
    setPlayError('');
    const err = await onPlay(summary, mode, shuffle);
    setBusy(false);
    if (err) setPlayError(err);
    else requestClose();
  }

  const src = summary?.source ?? 'autre';
  const href = sourceHref(summary?.source_url);
  const count = data?.tracks.length ?? summary?.count ?? 0;

  return (
    <dialog
      ref={ref}
      className={`${styles.dialog} ${sourceClass(src)} ${animate ? styles.animate : ''} ${closing ? styles.closing : ''}`}
      aria-labelledby="titres-nom"
      onCancel={(e) => {
        e.preventDefault();
        requestClose();
      }}
      onClose={() => {
        // Closed by the browser (repeated Escape…): the state is synced.
        if (id) onClose();
      }}
      onPointerDown={(e) => {
        downOnBackdrop.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        // Click on the backdrop (outside the box). A drag started inside the box (text selection) and
        // released on the backdrop also lands here: it does not close the dialog.
        const fromBackdrop = downOnBackdrop.current;
        downOnBackdrop.current = false;
        if (fromBackdrop && e.target === e.currentTarget) requestClose();
      }}
    >
      {summary && (
        <div className={styles.box}>
          <header className={styles.head}>
            <SourceCrest source={src} scale={3} className={styles.crest} />
            <div className={styles.headText}>
              <span className={styles.kicker}>{sourceLabel(src)}</span>
              <h2 id="titres-nom" className={styles.title} title={summary.name}>
                {summary.name}
              </h2>
              <p className={styles.meta}>
                {plural(count, 'titre', 'titres')}
                {fmtTotal(known) && ` · ${fmtTotal(known)}`}
                {unknown > 0 &&
                  (fmtTotal(known) ? ` (+ ${plural(unknown, 'titre', 'titres')} de durée inconnue)` : ' · durée inconnue')}
                {' · importée le '}
                {fmtDate(summary.imported_at)}
              </p>
              {searched > 0 && (
                <p className={styles.note}>
                  {searched === data?.tracks.length ? 'Les titres' : plural(searched, 'titre', 'titres')} seront retrouvés par
                  recherche au moment de la lecture.
                </p>
              )}
              {href && (
                <a className={styles.source} href={href} target="_blank" rel="noopener noreferrer">
                  <IconExternal /> Ouvrir la source<span className="visually-hidden"> (nouvel onglet)</span>
                </a>
              )}
            </div>
            <button
              ref={closeRef}
              type="button"
              className={`btn btn--ghost btn--icon ${styles.close}`}
              onClick={requestClose}
              aria-label="Fermer la liste des titres"
            >
              <IconClose />
            </button>
          </header>

          {(data?.tracks.length ?? 0) > 8 && (
            <div className={styles.search}>
              <IconSearch className={styles.searchIcon} />
              <label className="visually-hidden" htmlFor="titres-recherche">
                Chercher un titre
              </label>
              <input
                ref={searchRef}
                id="titres-recherche"
                type="search"
                className="input"
                placeholder="Chercher un titre…"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setShown(PAGE);
                }}
              />
              {query && (
                <button
                  type="button"
                  className={styles.clear}
                  aria-label="Effacer la recherche"
                  onClick={() => {
                    setQuery('');
                    setShown(PAGE);
                    searchRef.current?.focus();
                  }}
                >
                  <IconClose />
                </button>
              )}
            </div>
          )}

          <div className={styles.listWrap}>
            {error ? (
              <p className="error" role="alert">
                {error}
              </p>
            ) : !data ? (
              <ol className={styles.list} aria-busy="true" aria-label="Chargement des titres">
                {Array.from({ length: Math.min(8, summary.count || 6) }, (_, i) => (
                  <li key={i} className={`${styles.row} ${styles.skeleton}`}>
                    <span className={styles.num}>{i + 1}</span>
                    <span className={styles.bone} style={{ width: `${55 + ((i * 37) % 35)}%` }} />
                  </li>
                ))}
              </ol>
            ) : filtered.length === 0 ? (
              <p className="empty">{query ? `Aucun titre ne contient « ${query} ».` : 'Cette playlist est vide.'}</p>
            ) : (
              <>
                {query && (
                  <p className={styles.found} role="status">
                    {plural(filtered.length, 'titre trouvé', 'titres trouvés')}
                  </p>
                )}
                <TrackRows rows={rows} />
                {filtered.length > shown && (
                  <button type="button" className={`btn btn--ghost ${styles.more}`} onClick={() => setShown((s) => s + PAGE)}>
                    Afficher {Math.min(PAGE, filtered.length - shown)} titres de plus ({filtered.length - shown} restants)
                  </button>
                )}
              </>
            )}
          </div>

          <footer className={styles.foot}>
            {playError && (
              <p className={styles.playError} role="alert">
                <IconWarn /> <span>{playError}</span>
              </p>
            )}
            {playDenied && !playError && <p className={`small muted ${styles.denied}`}>{playDenied}</p>}
            <PlayOptions
              name="titres-mode"
              inline
              mode={mode}
              shuffle={shuffle}
              onMode={(v) => {
                setMode(v);
                setPlayError('');
              }}
              onShuffle={setShuffle}
              disabled={busy}
              blocked={{ replace: replaceDenied }}
            />
            <button
              type="button"
              className={`btn btn--primary ${styles.play}`}
              onClick={play}
              disabled={summary.count === 0 || !!playDenied}
              aria-disabled={busy}
              title={playDenied ?? undefined}
            >
              <IconPlay /> {busy ? 'Envoi…' : playError ? 'Réessayer' : 'Jouer'}
            </button>
          </footer>
        </div>
      )}
    </dialog>
  );
}

export default memo(TracksDialog);
