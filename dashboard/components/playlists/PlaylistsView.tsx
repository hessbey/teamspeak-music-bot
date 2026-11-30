// Playlists page: playlist import and the bot's library.

import { AnimatePresence } from 'framer-motion';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { playlistInGame, QUEUE_SET_ASIDE } from '@/components/access';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { plural } from '@/lib/format';
import { disabledReason, playlistEditReason } from '@/lib/perm';
import type { ImportResult, PlaylistSummary, PlayMode } from '@/lib/types';
import EmptyLibrary from './EmptyLibrary';
import { IconClose, IconSearch, IconSync } from './Icons';
import ImportPanel from './ImportPanel';
import PlaylistCard, { type Fresh } from './PlaylistCard';
import styles from './PlaylistsView.module.css';
import SourceCrest, { sourceClass, sourceLabel } from './SourceCrest';
import TracksDialog from './TracksDialog';
import { errorText, fmtTotal, fold, SORT_LABELS, sortPlaylists, type SortKey } from './util';

const PREFS_KEY = 'tsmb-playlists';
const SOURCE_ORDER = ['youtube', 'spotify', 'apple', 'soundcloud', 'file', 'autre'];

interface Prefs {
  sort: SortKey;
  mode: PlayMode;
  shuffle: boolean;
}

function readPrefs(): Prefs {
  const d: Prefs = { sort: 'updated', mode: 'append', shuffle: false };
  try {
    const raw = JSON.parse(localStorage.getItem(PREFS_KEY) || '{}') as Partial<Prefs>;
    if (raw.sort && raw.sort in SORT_LABELS) d.sort = raw.sort;
    if (raw.mode === 'append' || raw.mode === 'next' || raw.mode === 'replace') d.mode = raw.mode;
    if (typeof raw.shuffle === 'boolean') d.shuffle = raw.shuffle;
  } catch {
    /* storage unavailable */
  }
  return d;
}

/** True below 1080 px (import and library stacked on top of each other). */
function useNarrow(): boolean {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia?.('(max-width: 1079.98px)');
    if (!mq) return;
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return narrow;
}

function writePrefs(p: Prefs) {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(p));
  } catch {
    /* storage unavailable */
  }
}

export default function PlaylistsView() {
  const { state, toast, refresh, motion } = useBot();
  const [list, setList] = useState<PlaylistSummary[] | null>(null);
  const [loadError, setLoadError] = useState('');
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<string>('all');
  const [prefs, setPrefs] = useState<Prefs>({ sort: 'updated', mode: 'append', shuffle: false });
  const [fresh, setFresh] = useState<Record<string, Fresh>>({});
  const [syncing, setSyncing] = useState<Record<string, boolean>>({});
  const [openId, setOpenId] = useState<string | null>(null);
  const [flashId, setFlashId] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(true);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const libTitleRef = useRef<HTMLHeadingElement>(null);
  const flashTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const flashFrame = useRef(0);
  const visibleRef = useRef<PlaylistSummary[]>([]);
  const autoCollapsed = useRef(false);
  const narrow = useNarrow();

  // Only the dashboard setting counts ("full" by default): the system preference does not matter.
  const animate = motion !== 'off';
  const full = motion === 'full';

  // Permissions: play (add, next), replace the queue, add to the library (everyone), edit a
  // playlist (administrators and the person who added it). Refused controls stay visible,
  // disabled, with the reason in a tooltip.
  const playDenied = state ? disabledReason(state, 'control') : null;
  const replaceDenied = state ? disabledReason(state, 'admin') : null;
  const addDenied = state ? disabledReason(state, 'library') : null;
  const saveDenied = addDenied ?? (state?.blindtest ? QUEUE_SET_ASIDE : null);
  const editDenied = (p: PlaylistSummary) => (state ? playlistEditReason(state, p) : null);
  const game = state?.blindtest ?? null;

  const load = useCallback(async () => {
    try {
      const l = await api.playlists();
      setList(l);
      setLoadError('');
    } catch (e) {
      setLoadError(errorText('Lecture de la bibliothèque', e));
    }
  }, []);

  useEffect(() => {
    setPrefs(readPrefs());
    load();
    return () => {
      clearTimeout(flashTimer.current);
      cancelAnimationFrame(flashFrame.current);
    };
  }, [load]);

  const updatePrefs = useCallback((patch: Partial<Prefs>) => {
    setPrefs((p) => {
      const n = { ...p, ...patch };
      writePrefs(n);
      return n;
    });
  }, []);

  // ----- Actions -----

  /** Starts a playlist; returns the error message, if any (shown by the caller). */
  const playNow = useCallback(
    async (p: PlaylistSummary, mode: PlayMode, shuffle: boolean): Promise<string | null> => {
      try {
        const r = await api.playPlaylist(p.id, mode, shuffle);
        toast(r.message || `« ${p.name} » envoyée au barde.`);
        updatePrefs({ mode, shuffle });
        refresh();
        return null;
      } catch (e) {
        return errorText(`Lecture de « ${p.name} »`, e);
      }
    },
    [toast, refresh, updatePrefs],
  );

  const onPlay = useCallback(
    async (p: PlaylistSummary, mode: PlayMode, shuffle: boolean) => {
      const err = await playNow(p, mode, shuffle);
      if (err) toast(err, true);
      return !err;
    },
    [playNow, toast],
  );

  const onSync = useCallback(
    async (p: PlaylistSummary) => {
      setSyncing((s) => ({ ...s, [p.id]: true }));
      try {
        const r = await api.syncPlaylist(p.id);
        toast(r.message || `« ${p.name} » mise à jour.`);
        await load();
      } catch (e) {
        toast(errorText(`Resynchronisation de « ${p.name} »`, e), true);
      } finally {
        setSyncing((s) => {
          const n = { ...s };
          delete n[p.id];
          return n;
        });
      }
    },
    [toast, load],
  );

  const onRename = useCallback(
    async (p: PlaylistSummary, name: string) => {
      try {
        const r = await api.renamePlaylist(p.id, name);
        toast(r.message || 'Playlist renommée.');
        setList((l) => l?.map((x) => (x.id === p.id ? { ...x, name } : x)) ?? l);
        load();
        return true;
      } catch (e) {
        toast(errorText(`Renommage de « ${p.name} »`, e), true);
        return false;
      }
    },
    [toast, load],
  );

  const onDelete = useCallback(
    async (p: PlaylistSummary) => {
      // The card (and its button) is about to disappear: keyboard position is kept on the neighbouring card.
      const vis = visibleRef.current;
      const i = vis.findIndex((x) => x.id === p.id);
      const nextId = i < 0 ? null : (vis[i + 1] ?? vis[i - 1])?.id ?? null;
      try {
        const r = await api.deletePlaylist(p.id);
        toast(r.message || `« ${p.name} » supprimée.`);
        setList((l) => l?.filter((x) => x.id !== p.id) ?? l);
        setTimeout(() => {
          const el = (nextId && document.getElementById(`pl-${nextId}`)) || libTitleRef.current;
          if (!el) return;
          el.focus({ preventScroll: true });
          el.scrollIntoView({ block: 'nearest', behavior: 'auto' });
        }, 30);
        return true;
      } catch (e) {
        toast(errorText(`Suppression de « ${p.name} »`, e), true);
        return false;
      }
    },
    [toast],
  );

  const gameRef = useRef(game);
  gameRef.current = game;
  const onOpen = useCallback((p: PlaylistSummary) => {
    if (!playlistInGame(gameRef.current, p.id)) setOpenId(p.id);
  }, []);
  const onCloseDialog = useCallback(() => setOpenId(null), []);

  const onImported = useCallback(
    (results: ImportResult[]) => {
      const marks: Record<string, Fresh> = {};
      for (const r of results) if (r.ok && r.playlist) marks[r.playlist.id] = r.created ? 'created' : 'updated';
      if (Object.keys(marks).length) {
        setFresh((f) => ({ ...f, ...marks }));
        setQuery('');
        setFilter('all');
      }
      load();
    },
    [load],
  );

  const onShow = useCallback(
    (id: string) => {
      setQuery('');
      setFilter('all');
      clearTimeout(flashTimer.current);
      cancelAnimationFrame(flashFrame.current);
      // One frame without the highlight before setting it again: the effect restarts from the
      // beginning, even on a card already highlighted by a previous click.
      setFlashId(null);
      flashFrame.current = requestAnimationFrame(() => {
        flashFrame.current = requestAnimationFrame(() => {
          setFlashId(id);
          flashTimer.current = setTimeout(() => setFlashId(null), 2200);
        });
      });
      // Gives the grid time to update (filters cleared).
      setTimeout(() => {
        const el = document.getElementById(`pl-${id}`);
        if (!el) return;
        el.scrollIntoView({ behavior: animate ? 'smooth' : 'auto', block: 'center' });
        el.focus({ preventScroll: true });
      }, 60);
    },
    [animate],
  );

  const startImport = useCallback(() => {
    setImportOpen(true);
    setTimeout(() => {
      const el = inputRef.current;
      if (!el) return;
      el.scrollIntoView({ behavior: animate ? 'smooth' : 'auto', block: 'center' });
      el.focus({ preventScroll: true });
    }, 0);
  }, [animate]);

  // ----- Filtering -----

  const sources = useMemo(() => {
    const c: Record<string, number> = {};
    for (const p of list ?? []) c[p.source] = (c[p.source] ?? 0) + 1;
    return SOURCE_ORDER.filter((s) => c[s]).map((s) => ({ id: s, n: c[s] }));
  }, [list]);

  const visible = useMemo(() => {
    const q = fold(query.trim());
    const l = (list ?? []).filter((p) => (filter === 'all' || p.source === filter) && (!q || fold(p.name).includes(q)));
    return sortPlaylists(l, prefs.sort);
  }, [list, query, filter, prefs.sort]);
  useEffect(() => {
    visibleRef.current = visible;
  }, [visible]);

  // Small screen: with a library already filled when the page opens, the import panel is
  // collapsed to show the playlists first. Decided only once. An empty library (at the start or
  // after deleting every playlist) shows the full panel: it is then marked open, so that the next
  // import does not collapse it over its results.
  const collapsible = narrow && !!list && list.length > 0;
  useEffect(() => {
    if (!list) return;
    if (list.length === 0) {
      autoCollapsed.current = true;
      setImportOpen(true);
    } else if (narrow && !autoCollapsed.current) {
      autoCollapsed.current = true;
      setImportOpen(false);
    }
  }, [list, narrow]);

  // A source filter that has become empty (after a deletion) is dropped.
  useEffect(() => {
    if (filter !== 'all' && list && !list.some((p) => p.source === filter)) setFilter('all');
  }, [list, filter]);

  const totals = useMemo(() => {
    const l = list ?? [];
    return { n: l.length, tracks: l.reduce((s, p) => s + p.count, 0), secs: l.reduce((s, p) => s + p.duration, 0) };
  }, [list]);

  const openSummary = (list ?? []).find((p) => p.id === openId) ?? null;
  const filtering = query.trim() !== '' || filter !== 'all';

  return (
    <div className={styles.root}>
      <div className={`page-head ${styles.head}`}>
        <div>
          <h1 className="page-title">Playlists</h1>
          <p className="page-sub">
            La bibliothèque {state?.bot_name ? `de ${state.bot_name}` : 'du barde'} : importe tes playlists, puis joue-les d&apos;un geste.
          </p>
        </div>
        {list && list.length > 0 && (
          <dl className={styles.totals}>
            <div>
              <dt>Playlists</dt>
              <dd>{totals.n.toLocaleString('fr-FR')}</dd>
            </div>
            <div>
              <dt>Titres</dt>
              <dd>{totals.tracks.toLocaleString('fr-FR')}</dd>
            </div>
            <div>
              <dt>Durée</dt>
              <dd>{fmtTotal(totals.secs) || '—'}</dd>
            </div>
          </dl>
        )}
      </div>

      <div className={styles.layout}>
        <div className={styles.side} id="importer">
          <ImportPanel
            motion={motion}
            inputRef={inputRef}
            library={list}
            queueLen={state?.queue_len ?? 0}
            hasCurrent={!!state?.current}
            denied={addDenied}
            saveDenied={saveDenied}
            collapsible={collapsible}
            open={importOpen}
            onToggle={setImportOpen}
            onImported={onImported}
            onShow={onShow}
            onQueueSaved={load}
          />
        </div>

        <section className={styles.library} aria-labelledby="biblio-titre">
          <div className={styles.libHead}>
            <h2 id="biblio-titre" className={styles.libTitle} ref={libTitleRef} tabIndex={-1}>
              Bibliothèque
            </h2>
            {list && list.length > 0 && (
              <p className={styles.libCount} aria-live="polite">
                {filtering ? `${visible.length} sur ${plural(list.length, 'playlist', 'playlists')}` : plural(list.length, 'playlist', 'playlists')}
              </p>
            )}
          </div>

          {list && list.length > 0 && (
            <div className={styles.toolbar}>
              <div className={styles.searchBox}>
                <IconSearch />
                <label className="visually-hidden" htmlFor="biblio-recherche">
                  Rechercher une playlist par nom
                </label>
                <input
                  id="biblio-recherche"
                  type="search"
                  className="input"
                  placeholder="Rechercher par nom…"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
                {query && (
                  <button
                    type="button"
                    className={styles.clear}
                    aria-label="Effacer la recherche"
                    onClick={() => {
                      setQuery('');
                      document.getElementById('biblio-recherche')?.focus();
                    }}
                  >
                    <IconClose />
                  </button>
                )}
              </div>
              <label className={styles.sortBox}>
                <span>Trier par</span>
                <select className="select" value={prefs.sort} onChange={(e) => updatePrefs({ sort: e.target.value as SortKey })}>
                  {(Object.keys(SORT_LABELS) as SortKey[]).map((k) => (
                    <option key={k} value={k}>
                      {SORT_LABELS[k]}
                    </option>
                  ))}
                </select>
              </label>
              {sources.length > 1 && (
                <div className={styles.filters} role="group" aria-label="Filtrer par source">
                  <button type="button" className={styles.filter} aria-pressed={filter === 'all'} onClick={() => setFilter('all')}>
                    Toutes <span className={styles.filterN}>{list.length}</span>
                  </button>
                  {sources.map((s) => (
                    <button
                      key={s.id}
                      type="button"
                      className={`${styles.filter} ${sourceClass(s.id)}`}
                      aria-pressed={filter === s.id}
                      onClick={() => setFilter(filter === s.id ? 'all' : s.id)}
                    >
                      <SourceCrest source={s.id} scale={1} className={styles.filterCrest} />
                      {sourceLabel(s.id)} <span className={styles.filterN}>{s.n}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {loadError && !list ? (
            <div className={`banner ${styles.loadError}`} role="alert">
              <span>{loadError}</span>
              <button type="button" className="btn btn--small" onClick={load}>
                <IconSync /> Réessayer
              </button>
            </div>
          ) : !list ? (
            <div className={styles.grid} aria-busy="true" aria-label="Chargement de la bibliothèque">
              {[0, 1, 2].map((i) => (
                <div key={i} className={styles.skeleton}>
                  <span className={styles.skBand} />
                  <span className={styles.skLine} />
                  <span className={`${styles.skLine} ${styles.skShort}`} />
                  <span className={styles.skBtns} />
                </div>
              ))}
            </div>
          ) : list.length === 0 ? (
            <EmptyLibrary animated={full} onStart={startImport} denied={addDenied} />
          ) : visible.length === 0 ? (
            <div className={styles.noResult}>
              <p className="empty">
                Aucune playlist ne correspond
                {query.trim() ? <> à « {query.trim()} »</> : null}
                {filter !== 'all' ? <> parmi les playlists {sourceLabel(filter)}</> : null}.
              </p>
              <button
                type="button"
                className="btn btn--ghost"
                onClick={() => {
                  setQuery('');
                  setFilter('all');
                }}
              >
                Effacer les filtres
              </button>
            </div>
          ) : (
            <div className={styles.grid}>
              <AnimatePresence initial={animate}>
                {visible.map((p, i) => (
                  <PlaylistCard
                    key={p.id}
                    p={p}
                    index={i}
                    motion={motion}
                    fresh={fresh[p.id]}
                    flash={flashId === p.id}
                    syncing={!!syncing[p.id]}
                    defaultMode={prefs.mode}
                    defaultShuffle={prefs.shuffle}
                    playDenied={playDenied}
                    replaceDenied={replaceDenied}
                    manageDenied={editDenied(p)}
                    inGame={playlistInGame(game, p.id)}
                    onPlay={onPlay}
                    onSync={onSync}
                    onRename={onRename}
                    onDelete={onDelete}
                    onOpen={onOpen}
                  />
                ))}
              </AnimatePresence>
            </div>
          )}
        </section>
      </div>

      <TracksDialog
        summary={openSummary}
        animate={animate}
        defaultMode={prefs.mode}
        defaultShuffle={prefs.shuffle}
        playDenied={playDenied}
        replaceDenied={replaceDenied}
        onClose={onCloseDialog}
        onPlay={playNow}
      />
    </div>
  );
}
