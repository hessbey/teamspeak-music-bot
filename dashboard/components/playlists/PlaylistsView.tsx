// Playlists page: playlist import and the bot's library.

import { AnimatePresence } from 'framer-motion';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { playlistInGame, queueSetAside } from '@/components/access';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { fmtNumber, useLang } from '@/lib/i18n';
import { disabledReason, playlistEditReason } from '@/lib/perm';
import type { ImportResult, PlaylistSummary, PlayMode } from '@/lib/types';
import EmptyLibrary from './EmptyLibrary';
import { IconClose, IconSearch, IconSync } from './Icons';
import ImportPanel from './ImportPanel';
import { messages } from './messages';
import PlaylistCard, { type Fresh } from './PlaylistCard';
import styles from './PlaylistsView.module.css';
import SourceCrest, { sourceClass, sourceName } from './SourceCrest';
import TracksDialog from './TracksDialog';
import { errorText, fmtTotal, fold, SORT_KEYS, sortPlaylists, type SortKey } from './util';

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
    if (raw.sort && SORT_KEYS.includes(raw.sort)) d.sort = raw.sort;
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
  const { lang } = useLang();
  const all = messages[lang];
  const t = all.view;
  /** Texts read by the callbacks below (kept stable across renders). */
  const tRef = useRef(t);
  tRef.current = t;
  const [list, setList] = useState<PlaylistSummary[] | null>(null);
  /** Load failure: the error itself, written out at render time in the viewer's language. */
  const [loadError, setLoadError] = useState<{ e: unknown } | null>(null);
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
  const playDenied = state ? disabledReason(lang, state, 'control') : null;
  const replaceDenied = state ? disabledReason(lang, state, 'admin') : null;
  const addDenied = state ? disabledReason(lang, state, 'library') : null;
  const saveDenied = addDenied ?? (state?.blindtest ? queueSetAside(lang) : null);
  const editDenied = (p: PlaylistSummary) => (state ? playlistEditReason(lang, state, p) : null);
  const game = state?.blindtest ?? null;

  const load = useCallback(async () => {
    try {
      const l = await api.playlists();
      setList(l);
      setLoadError(null);
    } catch (e) {
      setLoadError({ e });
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
        toast(r.message || tRef.current.sent(p.name));
        updatePrefs({ mode, shuffle });
        refresh();
        return null;
      } catch (e) {
        return errorText(tRef.current.errPlay(p.name), e);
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
        toast(r.message || tRef.current.synced(p.name));
        await load();
      } catch (e) {
        toast(errorText(tRef.current.errSync(p.name), e), true);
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
        toast(r.message || tRef.current.renamed);
        setList((l) => l?.map((x) => (x.id === p.id ? { ...x, name } : x)) ?? l);
        load();
        return true;
      } catch (e) {
        toast(errorText(tRef.current.errRename(p.name), e), true);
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
        toast(r.message || tRef.current.deleted(p.name));
        setList((l) => l?.filter((x) => x.id !== p.id) ?? l);
        setTimeout(() => {
          const el = (nextId && document.getElementById(`pl-${nextId}`)) || libTitleRef.current;
          if (!el) return;
          el.focus({ preventScroll: true });
          el.scrollIntoView({ block: 'nearest', behavior: 'auto' });
        }, 30);
        return true;
      } catch (e) {
        toast(errorText(tRef.current.errDelete(p.name), e), true);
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
    return sortPlaylists(lang, l, prefs.sort);
  }, [lang, list, query, filter, prefs.sort]);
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
          <h1 className="page-title">{t.title}</h1>
          <p className="page-sub">{t.sub(state?.bot_name || null)}</p>
        </div>
        {list && list.length > 0 && (
          <dl className={styles.totals}>
            <div>
              <dt>{t.totalPlaylists}</dt>
              <dd>{fmtNumber(lang, totals.n)}</dd>
            </div>
            <div>
              <dt>{t.totalTracks}</dt>
              <dd>{fmtNumber(lang, totals.tracks)}</dd>
            </div>
            <div>
              <dt>{t.totalDuration}</dt>
              <dd>{fmtTotal(lang, totals.secs) || '—'}</dd>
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
              {t.library}
            </h2>
            {list && list.length > 0 && (
              <p className={styles.libCount} aria-live="polite">
                {filtering ? t.countOf(visible.length, list.length) : t.count(list.length)}
              </p>
            )}
          </div>

          {list && list.length > 0 && (
            <div className={styles.toolbar}>
              <div className={styles.searchBox}>
                <IconSearch />
                <label className="visually-hidden" htmlFor="biblio-recherche">
                  {t.searchLabel}
                </label>
                <input
                  id="biblio-recherche"
                  type="search"
                  className="input"
                  placeholder={t.searchPlaceholder}
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
                {query && (
                  <button
                    type="button"
                    className={styles.clear}
                    aria-label={t.clearSearch}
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
                <span>{t.sortBy}</span>
                <select className="select" value={prefs.sort} onChange={(e) => updatePrefs({ sort: e.target.value as SortKey })}>
                  {SORT_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {all.sort[k]}
                    </option>
                  ))}
                </select>
              </label>
              {sources.length > 1 && (
                <div className={styles.filters} role="group" aria-label={t.filterBy}>
                  <button type="button" className={styles.filter} aria-pressed={filter === 'all'} onClick={() => setFilter('all')}>
                    {t.all} <span className={styles.filterN}>{list.length}</span>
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
                      {sourceName(lang, s.id)} <span className={styles.filterN}>{s.n}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {loadError && !list ? (
            <div className={`banner ${styles.loadError}`} role="alert">
              <span>{errorText(t.errLibrary, loadError.e)}</span>
              <button type="button" className="btn btn--small" onClick={load}>
                <IconSync /> {t.retry}
              </button>
            </div>
          ) : !list ? (
            <div className={styles.grid} aria-busy="true" aria-label={t.loading}>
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
              <p className="empty">{t.noMatch(query.trim() || null, filter !== 'all' ? sourceName(lang, filter) : null)}</p>
              <button
                type="button"
                className="btn btn--ghost"
                onClick={() => {
                  setQuery('');
                  setFilter('all');
                }}
              >
                {t.clearFilters}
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
        editDenied={openSummary ? editDenied(openSummary) : null}
        onClose={onCloseDialog}
        onChanged={load}
        onPlay={playNow}
      />
    </div>
  );
}
