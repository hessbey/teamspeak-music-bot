// Lyrics panel for the current track (GET /api/lyrics), reloaded when the track changes while the
// panel is open. Synced lyrics: karaoke (see Karaoke.tsx); otherwise plain text. The
// "Large view" button opens the lyrics in full screen, readable from afar.
// In the karaoke view (panel and full screen), clicking a line moves playback there.
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';

import { api } from '@/lib/api';
import { useLang } from '@/lib/i18n';
import type { Lyrics as LyricsData } from '@/lib/types';
import type { PlayClock } from './clock';
import { Icon } from './icons';
import Karaoke, { type SeekControl } from './Karaoke';
import { messages } from './lyrics.messages';
import styles from './Lyrics.module.css';
import { useMotionPrefs } from './motion';

/** Error: `changed` (the track changed while loading), or the bot's message (null: none). The
 *  text is chosen at render time, in the viewer's language. */
type Status =
  | { kind: 'loading' }
  | { kind: 'ok'; data: LyricsData }
  | { kind: 'error'; changed: boolean; message: string | null };

/** Lyrics already loaded. The key ties the id to the title: ids start again from zero when the
 *  bot restarts, so the id alone could point to another song. Only the latest tracks are kept (a
 *  tab can stay open for days). */
const cache = new Map<string, LyricsData>();
const MAX_CACHE = 30;

/** Marks the lyrics as most recently used and forgets the oldest ones beyond the limit (a Map
 *  keeps insertion order: its first key is the oldest). */
function remember(key: string, data: LyricsData) {
  cache.delete(key);
  if (cache.size >= MAX_CACHE) {
    const oldest = cache.keys().next();
    if (!oldest.done) cache.delete(oldest.value);
  }
  cache.set(key, data);
}

/** Go to a line: permissions and state of the current track, sending to the bot. */
export interface LyricsSeek {
  denied: string | null;
  duration: number | null;
  seeking: boolean;
  /** `trackId`: track the displayed lyrics belong to (refused by the bot if it has changed). */
  go: (trackId: number, position: number) => Promise<boolean>;
}

interface Props {
  trackId: number;
  trackTitle: string;
  id: string;
  clock: PlayClock;
  paused: boolean;
  /** Clickable karaoke lines (absent: display only). */
  seek?: LyricsSeek;
  onClose: () => void;
  /** Called when the panel unmounts while it contained focus (the track stopped): the parent
     *  moves focus to an element that stays on screen. */
  onFocusLost?: () => void;
}

export default function Lyrics({ trackId, trackTitle, id, clock, paused, seek, onClose, onFocusLost }: Props) {
  const { rich } = useMotionPrefs();
  const { lang } = useLang();
  const t = messages[lang].panel;
  const uid = useId();
  const key = `${trackId}:${trackTitle}`;
  const [status, setStatus] = useState<Status>(() => {
    const c = cache.get(key);
    return c ? { kind: 'ok', data: c } : { kind: 'loading' };
  });
  const [big, setBig] = useState(false);
  // The panel opens in steps; no new animation when the track changes.
  const [enter] = useState(rich);
  const panel = useRef<HTMLDivElement>(null);
  // The "Large view" button disappears while the next track's lyrics are loading (or if it has
  // none): when the full-screen view closes, focus then returns to the close button.
  const bigBtn = useRef<HTMLButtonElement>(null);
  const closeBtn = useRef<HTMLButtonElement>(null);
  const focusLost = useRef(onFocusLost);
  useEffect(() => {
    focusLost.current = onFocusLost;
  });
  // Cleanup of a layout effect: it runs before the nodes are removed from the document, so we can
  // still tell whether focus was in the panel (or in its full-screen view).
  useLayoutEffect(() => {
    const el = panel.current;
    return () => {
      if (el?.contains(document.activeElement)) focusLost.current?.();
    };
  }, []);

  useEffect(() => {
    let alive = true;
    let retry: ReturnType<typeof setTimeout> | undefined;
    const c = cache.get(key);
    if (c) {
      remember(key, c);
      setStatus({ kind: 'ok', data: c });
      return;
    }
    setStatus({ kind: 'loading' });
    let tries = 0;
    const load = () => {
      api
        .lyrics()
        .then((data) => {
          // The bot looks up the lyrics of the track it is playing at the time of the request, which
          // may already be the next one if the displayed state lags behind: they are stored under the
          // track given by the response and only shown if it is indeed this one. Otherwise the next
          // refresh changes the key and the effect finds them in the cache; failing that, another
          // attempt a little later.
          const got = `${data.track_id}:${data.track_title}`;
          remember(got, data);
          if (!alive) return;
          if (got === key) setStatus({ kind: 'ok', data });
          else if (++tries < 3) retry = setTimeout(load, 1500);
          else setStatus({ kind: 'error', changed: true, message: null });
        })
        .catch((e: unknown) => {
          if (alive) setStatus({ kind: 'error', changed: false, message: e instanceof Error ? e.message : null });
        });
    };
    load();
    return () => {
      alive = false;
      clearTimeout(retry);
    };
  }, [key]);

  const ok = status.kind === 'ok' ? status.data : null;
  const title = ok ? ok.title || trackTitle : trackTitle;
  const synced = ok?.synced && ok.synced.length > 0 ? ok.synced : null;
  const hasText = !!ok && (!!synced || !!ok.text);
  const errorText = status.kind !== 'error' ? '' : status.changed ? t.changed : (status.message ?? t.unavailable);

  // The displayed lyrics are those of track `ok.track_id` (checked by the cache key).
  const lyricsTrack = ok?.track_id ?? null;
  const seekGo = seek?.go;
  const karaokeSeek = useMemo<SeekControl | undefined>(
    () =>
      seek && seekGo && lyricsTrack !== null
        ? { denied: seek.denied, duration: seek.duration, seeking: seek.seeking, go: (pos) => seekGo(lyricsTrack, pos) }
        : undefined,
    [seek, seekGo, lyricsTrack],
  );

  const body = (large: boolean) =>
    synced ? (
      <Karaoke
        lines={synced}
        clock={clock}
        big={large}
        label={t.syncedOf(title)}
        seek={karaokeSeek}
      />
    ) : (
      <div
        className={`${styles.plain} ${large ? styles.plainBig : ''}`}
        tabIndex={0}
        role="region"
        aria-label={t.lyricsOf(title)}
      >
        {ok?.text}
      </div>
    );

  return (
    <div ref={panel} id={id} className={`${styles.panel} ${enter ? styles.enter : ''}`} aria-busy={status.kind === 'loading'}>
      <div className={styles.head}>
        <h3 id={`${uid}-t`} className={styles.kicker}>
          <Icon name="paroles" size="s" />
          {t.title}
          {synced && <span className="px-chip px-chip--accent">{t.karaoke}</span>}
        </h3>
        <div className={styles.tools}>
          {hasText && (
            <button ref={bigBtn} type="button" className="btn btn--small" onClick={() => setBig(true)}>
              <Icon name="agrandir" />
              {t.large}
            </button>
          )}
          <button
            ref={closeBtn}
            type="button"
            className="btn btn--small btn--ghost btn--icon"
            onClick={onClose}
            aria-label={t.hide}
            title={t.hide}
          >
            <Icon name="croix" />
          </button>
        </div>
      </div>

      {status.kind === 'loading' && (
        <p className={styles.note} role="status">
          <Icon name="sablier" className={styles.wait} /> {t.loading}
        </p>
      )}
      {status.kind === 'error' && (
        <p className={styles.note} role="status">
          {errorText}
        </p>
      )}
      {ok && (
        <>
          <p className={styles.songLine}>
            <strong>{title}</strong>
            {ok.artist && <span className={styles.artist}> · {ok.artist}</span>}
          </p>
          {hasText ? (
            body(false)
          ) : (
            <p className={styles.note}>{t.none}</p>
          )}
        </>
      )}

      {/* Always mounted, even without lyrics (next track loading, 404, instrumental): unmounting
                it while open would close the dialog and leave full screen without returning focus to
                the page; closing it is what moves focus to a panel button. */}
      <GrandFormat
        open={big}
        onClose={() => setBig(false)}
        returnFocus={() => bigBtn.current ?? closeBtn.current}
        title={title}
        artist={ok?.artist ?? ''}
        paused={paused}
      >
        {hasText ? (
          body(true)
        ) : (
          <p className={`${styles.note} ${styles.bigNote}`} role="status">
            {status.kind === 'loading' ? t.loading : status.kind === 'error' ? errorText : t.none}
          </p>
        )}
      </GrandFormat>
    </div>
  );
}

/** Full-screen lyrics: modal dialog covering the window (and able to go full screen). Full
 *  screen applies to the dialog content: browsers refuse it on a <dialog>. */
function GrandFormat({
  open,
  onClose,
  returnFocus,
  title,
  artist,
  paused,
  children,
}: {
  open: boolean;
  onClose: () => void;
  /** Element that takes focus back on close (the one that opened the dialog may be gone). */
  returnFocus: () => HTMLElement | null;
  title: string;
  artist: string;
  paused: boolean;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const uid = useId();
  const t = messages[useLang().lang].big;
  const closeRef = useRef(onClose);
  const returnRef = useRef(returnFocus);
  useEffect(() => {
    closeRef.current = onClose;
    returnRef.current = returnFocus;
  });
  const [canFull, setCanFull] = useState(false);
  const [full, setFull] = useState(false);
  // Last element of the dialog that had focus, and focus set by the dialog on the lyrics area
  // after that element disappeared.
  const lastFocus = useRef<Element | null>(null);
  const parked = useRef(false);

  useEffect(() => {
    setCanFull(!!document.fullscreenEnabled && typeof HTMLElement.prototype.requestFullscreen === 'function');
    const onChange = () => setFull(!!document.fullscreenElement && document.fullscreenElement === inner.current);
    document.addEventListener('fullscreenchange', onChange);
    return () => document.removeEventListener('fullscreenchange', onChange);
  }, []);

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) {
      parked.current = false;
      lastFocus.current = null;
      let live = true;
      const finish = () => {
        if (!live || !d.open) return;
        const active = document.activeElement;
        const hadFocus = !active || active === document.body || d.contains(active);
        d.close();
        if (hadFocus) returnRef.current()?.focus();
      };
      // In full screen, everything outside the dialog content refuses focus: the dialog only closes
      // (and returns focus) once full screen has been exited, which is asynchronous.
      if (document.fullscreenElement === inner.current) document.exitFullscreen().catch(() => undefined).then(finish);
      else finish();
      return () => {
        live = false;
      };
    }
  }, [open]);

  useEffect(() => {
    const d = ref.current;
    const box = inner.current;
    if (!d) return;
    const onCancel = (e: Event) => {
      e.preventDefault();
      closeRef.current();
    };
    const onFocusIn = (e: FocusEvent) => {
      lastFocus.current = e.target instanceof Element ? e.target : null;
    };
    d.addEventListener('cancel', onCancel);
    d.addEventListener('focusin', onFocusIn);
    return () => {
      d.removeEventListener('cancel', onCancel);
      d.removeEventListener('focusin', onFocusIn);
      if (box && document.fullscreenElement === box) document.exitFullscreen().catch(() => undefined);
    };
  }, []);

  // Track change while the dialog is open: the displayed lyrics are replaced (loading message,
  // then new lyrics). If the element that had focus disappears, focus stays in the dialog, on the
  // lyrics area, then moves to the new lyrics as soon as they arrive.
  useLayoutEffect(() => {
    const d = ref.current;
    const zone = bodyRef.current;
    if (!d?.open || !zone) return;
    const active = document.activeElement;
    const lost = !active || active === document.body;
    if (lost && lastFocus.current && !lastFocus.current.isConnected) {
      zone.focus({ preventScroll: true });
      parked.current = true;
    } else if (active !== zone) {
      parked.current = false;
    }
    if (parked.current && document.activeElement === zone) {
      const lyrics = zone.querySelector<HTMLElement>('[role="region"]');
      if (lyrics) {
        lyrics.focus({ preventScroll: true });
        parked.current = false;
      }
    }
  });

  function toggleFull() {
    const box = inner.current;
    if (!box) return;
    if (document.fullscreenElement === box) document.exitFullscreen().catch(() => undefined);
    else box.requestFullscreen().catch(() => undefined);
  }

  return (
    <dialog ref={ref} className={styles.bigDialog} aria-labelledby={`${uid}-t`}>
      <div ref={inner} className={styles.bigInner}>
        {/* The content stays displayed until the full-screen exit that precedes closing. */}
        {(open || full) && (
          <>
            <div className={styles.bigHead}>
              <div className={styles.bigTitles}>
                <h2 id={`${uid}-t`} className={styles.bigTitle}>
                  {title}
                </h2>
                <p className={styles.bigArtist}>
                  {artist}
                  {paused && <span className="px-chip px-chip--muted">{t.paused}</span>}
                </p>
              </div>
              <div className={styles.tools}>
                {canFull && (
                  <button type="button" className="btn" onClick={toggleFull}>
                    <Icon name={full ? 'reduire' : 'agrandir'} />
                    {full ? t.exitFull : t.full}
                  </button>
                )}
                <button type="button" className="btn btn--primary" onClick={onClose}>
                  <Icon name="croix" />
                  {t.close}
                </button>
              </div>
            </div>
            <div ref={bodyRef} className={styles.bigBody} tabIndex={-1}>
              {children}
            </div>
          </>
        )}
      </div>
    </dialog>
  );
}
