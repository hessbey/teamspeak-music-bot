// Dialog (native modal dialog): detailed list of a playlist's tracks.

import { memo, useEffect, useMemo, useRef, useState } from 'react';

import { playlistInGameText } from '@/components/access';
import { api, hasCode, safeHref } from '@/lib/api';
import { fmtDuration } from '@/lib/format';
import { fmtDate, useLang } from '@/lib/i18n';
import type { Playlist, PlaylistSummary, PlayMode, RemovedTrack, SavedTrack } from '@/lib/types';
import { shownName } from '@/components/stats/locale';
import { IconClose, IconExternal, IconPlay, IconSearch, IconWarn } from './Icons';
import PlayOptions, { allowedMode } from './PlayOptions';
import SourceCrest, { sourceClass, sourceName } from './SourceCrest';
import { messages } from './tracks.messages';
import styles from './TracksDialog.module.css';
import { errorText, fmtTotal, fold, sourceHref, updatesFromSource } from './util';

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
  /** Why this person cannot edit the playlist (put removed tracks back), or null. */
  editDenied: string | null;
  onClose: () => void;
  /** The playlist changed (a removed track was put back): the library list is reloaded. */
  onChanged: () => void;
  /** Starts the playlist; returns the error message, if any. It is shown inside the dialog:
     *  toasts go under a modal dialog (the browser's top layer). */
  onPlay: (p: PlaylistSummary, mode: PlayMode, shuffle: boolean) => Promise<string | null>;
}

/** Rows of the list: only recomputed if the displayed tracks change
 *  (not on every refresh of the bot state). */
const TrackRows = memo(function TrackRows({ rows }: { rows: Row[] }) {
  const t = messages[useLang().lang];
  return (
    <ol className={styles.list}>
      {rows.map(({ t: track, n }) => {
        const link = safeHref(track.link) ?? ('Url' in track.source ? safeHref(track.source.Url) : undefined);
        return (
          <li key={n} className={styles.row}>
            <span className={styles.num}>{n}</span>
            <span className={styles.trackTitle}>{track.title}</span>
            <span className={styles.dur}>
              {track.duration != null ? (
                fmtDuration(track.duration)
              ) : (
                <>
                  <span aria-hidden="true">—</span>
                  <span className="visually-hidden">{t.unknownDuration}</span>
                </>
              )}
            </span>
            {link ? (
              <a className={styles.link} href={link} target="_blank" rel="noopener noreferrer" aria-label={t.openTrack(track.title)}>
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

/** Tracks taken out of the playlist, with a button to put each one back. */
function RemovedTracks({
  removed,
  fromSource,
  denied,
  busyKey,
  onRestore,
}: {
  removed: RemovedTrack[];
  /** The playlist is updated from a source: say that these tracks stay out of it. */
  fromSource: boolean;
  denied: string | null;
  busyKey: string | null;
  onRestore: (r: RemovedTrack) => void;
}) {
  const { lang } = useLang();
  const t = messages[lang];
  // Most recently removed first.
  const rows = useMemo(() => [...removed].reverse(), [removed]);
  return (
    <details className={styles.removed}>
      <summary className={styles.removedSummary}>{t.removedTitle(removed.length)}</summary>
      {fromSource && <p className={`small muted ${styles.removedHint}`}>{t.removedHint}</p>}
      <ul className={styles.list}>
        {rows.map((r) => {
          const date = fmtDate(lang, r.at);
          return (
            <li key={r.key} className={`${styles.row} ${styles.removedRow}`}>
              <span className={styles.removedText}>
                <span className={styles.trackTitle}>{r.track.title}</span>
                <span className={styles.removedMeta}>{r.by ? t.removedBy(shownName(lang, r.by), date) : t.removedOn(date)}</span>
              </span>
              <button
                type="button"
                className="btn btn--small"
                onClick={() => onRestore(r)}
                disabled={!!denied || busyKey !== null}
                aria-label={t.restoreLabel(r.track.title)}
                title={denied ?? t.restoreLabel(r.track.title)}
              >
                {busyKey === r.key ? t.sending : t.restore}
              </button>
            </li>
          );
        })}
      </ul>
    </details>
  );
}

function TracksDialog({
  summary,
  animate,
  defaultMode,
  defaultShuffle,
  playDenied,
  replaceDenied,
  editDenied,
  onClose,
  onChanged,
  onPlay,
}: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  /** The current gesture started on the backdrop (not inside the box). */
  const downOnBackdrop = useRef(false);
  const { lang } = useLang();
  const t = messages[lang];
  const [data, setData] = useState<Playlist | null>(null);
  /** Load failure: the playlist is used by the current blind test (`locked`), or the error,
   *  written out at render time in the viewer's language. */
  const [error, setError] = useState<{ locked: boolean; e: unknown } | null>(null);
  const [playError, setPlayError] = useState('');
  const [query, setQuery] = useState('');
  const [shown, setShown] = useState(PAGE);
  const [mode, setMode] = useState<PlayMode>(defaultMode);
  const [shuffle, setShuffle] = useState(defaultShuffle);
  const [busy, setBusy] = useState(false);
  const [closing, setClosing] = useState(false);
  /** Removed track being put back (its key), and the outcome shown under the list. */
  const [restoring, setRestoring] = useState<string | null>(null);
  const [restoreMsg, setRestoreMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const id = summary?.id ?? null;

  // Opening / closing of the native dialog. Focus goes to "Close" (not to the first link).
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
    setError(null);
    setPlayError('');
    setRestoreMsg(null);
    setRestoring(null);
    setQuery('');
    setShown(PAGE);
    setMode(allowedMode(defaultMode, { replace: replaceDenied }));
    setShuffle(defaultShuffle);
    api
      .playlist(id)
      .then((p) => alive && setData(p))
      // Playlist drawn by the current blind test: the bot does not show its tracks.
      .catch((e) => alive && setError({ locked: hasCode(e, 'locked'), e }));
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

  // Permission removed while the dialog is open: "Replace the queue" gives way to "Add to the end".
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

  // The answer is shown inside the dialog: toasts go under a modal dialog.
  async function restore(r: RemovedTrack) {
    if (!id || restoring || editDenied) return;
    setRestoring(r.key);
    setRestoreMsg(null);
    try {
      const res = await api.restoreTrack(id, r.key);
      setRestoreMsg({ ok: true, text: res.message ?? '' });
    } catch (e) {
      setRestoreMsg({ ok: false, text: errorText(t.restoreFailed, e) });
      setRestoring(null);
      return;
    }
    onChanged();
    // The list shown follows (a failed reload keeps the old one: the card count is right anyway).
    await api
      .playlist(id)
      .then(setData)
      .catch(() => {});
    setRestoring(null);
  }

  // "Play" stays focusable while sending (aria-disabled rather than disabled): disabled, it would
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
  const total = fmtTotal(lang, known);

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
              <span className={styles.kicker}>{sourceName(lang, src)}</span>
              <h2 id="titres-nom" className={styles.title} title={summary.name}>
                {summary.name}
              </h2>
              <p className={styles.meta}>
                {t.tracks(count)}
                {total && ` · ${total}`}
                {unknown > 0 && (total ? t.unknownExtra(unknown) : t.unknownOnly)}
                {t.importedOn(fmtDate(lang, summary.imported_at))}
              </p>
              {searched > 0 && (
                <p className={styles.note}>{t.searched(searched === data?.tracks.length, searched)}</p>
              )}
              {href && (
                <a className={styles.source} href={href} target="_blank" rel="noopener noreferrer">
                  <IconExternal /> {t.openSource}
                  <span className="visually-hidden">{t.newTab}</span>
                </a>
              )}
            </div>
            <button
              ref={closeRef}
              type="button"
              className={`btn btn--ghost btn--icon ${styles.close}`}
              onClick={requestClose}
              aria-label={t.close}
            >
              <IconClose />
            </button>
          </header>

          {(data?.tracks.length ?? 0) > 8 && (
            <div className={styles.search}>
              <IconSearch className={styles.searchIcon} />
              <label className="visually-hidden" htmlFor="titres-recherche">
                {t.searchLabel}
              </label>
              <input
                ref={searchRef}
                id="titres-recherche"
                type="search"
                className="input"
                placeholder={t.searchPlaceholder}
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
                  aria-label={t.clearSearch}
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
                {error.locked ? playlistInGameText(lang) : errorText(t.failed, error.e)}
              </p>
            ) : !data ? (
              <ol className={styles.list} aria-busy="true" aria-label={t.loading}>
                {Array.from({ length: Math.min(8, summary.count || 6) }, (_, i) => (
                  <li key={i} className={`${styles.row} ${styles.skeleton}`}>
                    <span className={styles.num}>{i + 1}</span>
                    <span className={styles.bone} style={{ width: `${55 + ((i * 37) % 35)}%` }} />
                  </li>
                ))}
              </ol>
            ) : filtered.length === 0 ? (
              <p className="empty">{query ? t.noMatch(query) : t.empty}</p>
            ) : (
              <>
                {query && (
                  <p className={styles.found} role="status">
                    {t.found(filtered.length)}
                  </p>
                )}
                <TrackRows rows={rows} />
                {filtered.length > shown && (
                  <button type="button" className={`btn btn--ghost ${styles.more}`} onClick={() => setShown((s) => s + PAGE)}>
                    {t.more(Math.min(PAGE, filtered.length - shown), filtered.length - shown)}
                  </button>
                )}
              </>
            )}
            {restoreMsg && (
              <p className={restoreMsg.ok ? `small ${styles.restored}` : styles.playError} role={restoreMsg.ok ? 'status' : 'alert'}>
                {!restoreMsg.ok && <IconWarn />} <span>{restoreMsg.text}</span>
              </p>
            )}
            {data && !query && (data.removed?.length ?? 0) > 0 && (
              <RemovedTracks
                removed={data.removed ?? []}
                fromSource={updatesFromSource(data)}
                denied={editDenied} busyKey={restoring} onRestore={restore} />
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
              <IconPlay /> {busy ? t.sending : playError ? t.retry : t.play}
            </button>
          </footer>
        </div>
      )}
    </dialog>
  );
}

export default memo(TracksDialog);
