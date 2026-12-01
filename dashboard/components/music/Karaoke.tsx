// Synced lyrics in karaoke mode: the current line is highlighted, past lines are dimmed and the
// list scrolls smoothly to keep the current line in the middle.
// The position comes from the clock shared with the progress bar (bot position extrapolated
// locally, frozen while paused, resynced when the bot drifts away).
// If the user scrolls the list themselves (wheel, finger, keyboard, scrollbar), automatic
// following stops and a button lets them return to it.
// Each line is a button that moves playback to the start of the line ("go to"); the targeted
// line stays marked until playback reaches it. Without permission to control the music, during
// a blind test or in a track with no duration, lines stay plain text and a note under the slate
// says why (a tooltip does not show on a phone). As long as nobody has chosen a line in this
// browser yet, a tip says that lines are clickable.
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';

import { useLang } from '@/lib/i18n';
import type { PlayClock } from './clock';
import { Icon } from './icons';
import { messages } from './lyrics.messages';
import styles from './Lyrics.module.css';
import { useMotionPrefs } from './motion';
import { aimReached, clockText, currentLine, holds, lineAt, seekLabel, seekTarget, type Hold, type SyncedLine } from './seek';

export type { SyncedLine };
export { lineAt };

/** Keys that scroll an area with the keyboard. */
const SCROLL_KEYS = new Set(['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' ']);
/** Keys that move from one line to another when focus is on a line. */
const LINE_KEYS = new Set(['ArrowUp', 'ArrowDown', 'Home', 'End']);
/** Duration of an automatic scroll (ms). */
const GLIDE_MS = 420;
/** Storage for the "click a line" tip: seen once a line has been chosen. */
const TIP_KEY = 'tsmb-karaoke-astuce';

/** True if a line has already been chosen in this browser (storage unavailable: tip shown). */
function readTipSeen(): boolean {
  try {
    return localStorage.getItem(TIP_KEY) === '1';
  } catch {
    return false;
  }
}

/** Tip state shared between karaoke views mounted at the same time (panel and full screen):
 *  a line chosen in one hides the tip in both. */
let tipSeen: boolean | null = null;
const tipListeners = new Set<() => void>();

function subscribeTip(listener: () => void) {
  tipListeners.add(listener);
  return () => {
    tipListeners.delete(listener);
  };
}

function getTipSeen(): boolean {
  if (tipSeen === null) tipSeen = readTipSeen();
  return tipSeen;
}

/** Server-side render (static export): tip hidden until the browser storage is read. */
function getTipSeenServer(): boolean {
  return true;
}

function rememberTip() {
  tipSeen = true;
  try {
    localStorage.setItem(TIP_KEY, '1');
  } catch {
    // Storage refused (private browsing): the tip will come back on the next load.
  }
  tipListeners.forEach((l) => l());
}

/** Go to a karaoke line. */
export interface SeekControl {
  /** Why lines are not clickable (shown under the slate), or null. */
  denied: string | null;
  /** Track duration (bound of the position sent). */
  duration: number | null;
  /** The bot is waiting for audio at the new position. */
  seeking: boolean;
  /** Sends the position (s) to the bot; true if it was accepted. */
  go: (position: number) => Promise<boolean>;
}

/** Targeted line: request in progress (`sent` false), then accepted (`since`: time of acceptance)
 *  while waiting for playback to get there. */
interface Aim {
  i: number;
  sent: boolean;
  since: number;
}

/** Delay (ms) after which the targeted line may be released even if the clock has not been
 *  resynced since the bot accepted (unchanged position). */
const AIM_SETTLE_MS = 2000;

interface Props {
  lines: readonly SyncedLine[];
  clock: PlayClock;
  /** Accessible name of the area. */
  label: string;
  /** Full-screen view (readable from afar). */
  big?: boolean;
  /** Clickable lines to move within the track (absent: display only). */
  seek?: SeekControl;
}

export default function Karaoke({ lines, clock, label, big = false, seek }: Props) {
  const { rich, still } = useMotionPrefs();
  const { lang } = useLang();
  const t = messages[lang].karaoke;
  const [cur, setCur] = useState(() => lineAt(lines, clock.read()));
  const curRef = useRef(cur);
  const [aim, setAim] = useState<Aim | null>(null);
  const aimRef = useRef(aim);
  aimRef.current = aim;
  const seekingRef = useRef(!!seek?.seeking);
  seekingRef.current = !!seek?.seeking;
  /** Number of the latest request: only the most recent one's response counts. */
  const request = useRef(0);
  /** Line chosen by the latest accepted seek (`since`: time of acceptance): current line as
     *  soon as playback resumes, just before its start. */
  const hold = useRef<(Hold & { since: number }) | null>(null);
  /** Line that has focus (only one line is reachable with Tab, the arrows move to the others). */
  const [focused, setFocused] = useState<number | null>(null);
  const [follow, setFollow] = useState(true);
  const followRef = useRef(follow);
  followRef.current = follow;
  const scroller = useRef<HTMLDivElement>(null);
  const glide = useRef(0);
  const placed = useRef(false);
  // Width of the area's scrollbar: the strip behind the resume button stops before it, so that it
  // stays visible and usable.
  const [gutter, setGutter] = useState(0);
  const tip = !useSyncExternalStore(subscribeTip, getTipSeen, getTipSeenServer);
  const noteId = useId();

  // New lyrics (next track): automatic following restored, immediate repositioning, no targeted
  // line any more.
  useEffect(() => {
    placed.current = false;
    setFollow(true);
    request.current += 1;
    hold.current = null;
    setAim(null);
    setFocused(null);
  }, [lines]);

  // Current line: read from the clock on every frame (or four times per second without
  // animations); React is only involved when it changes.
  useEffect(() => {
    let raf = 0;
    let timer: ReturnType<typeof setInterval> | undefined;
    const tick = () => {
      const pos = clock.read();
      const h = hold.current;
      // The clock must first have received the state that follows the bot's acceptance: before that,
      // it still gives the old position.
      const settled = (since: number) => clock.at >= since || performance.now() - since > AIM_SETTLE_MS;
      if (h && settled(h.since) && !holds(lines, h, pos)) hold.current = null;
      const i = currentLine(lines, pos, hold.current);
      if (i !== curRef.current) {
        curRef.current = i;
        setCur(i);
      }
      const a = aimRef.current;
      if (a?.sent && settled(a.since) && aimReached(lines, a.i, i, pos, seekingRef.current)) {
        aimRef.current = null;
        setAim(null);
      }
    };
    tick();
    if (still) {
      timer = setInterval(tick, 250);
    } else {
      const loop = () => {
        tick();
        raf = requestAnimationFrame(loop);
      };
      raf = requestAnimationFrame(loop);
    }
    return () => {
      cancelAnimationFrame(raf);
      if (timer) clearInterval(timer);
    };
  }, [lines, clock, still]);

  /** Scrolls the area to `target`: smooth glide (in 4 px steps) or direct jump. */
  const scrollTo = useCallback((target: number, animate: boolean) => {
    const el = scroller.current;
    if (!el) return;
    cancelAnimationFrame(glide.current);
    glide.current = 0;
    const max = Math.max(0, el.scrollHeight - el.clientHeight);
    const to = Math.round(Math.min(max, Math.max(0, target)));
    const from = el.scrollTop;
    if (!animate || Math.abs(to - from) < 2) {
      el.scrollTop = to;
      return;
    }
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / GLIDE_MS);
      const e = 1 - (1 - t) ** 3;
      el.scrollTop = t < 1 ? Math.round((from + (to - from) * e) / 4) * 4 : to;
      glide.current = t < 1 ? requestAnimationFrame(step) : 0;
    };
    glide.current = requestAnimationFrame(step);
  }, []);

  /** Position that centres the current line (or the top of the list before the first line). */
  const centerOf = useCallback((i: number) => {
    const el = scroller.current;
    const row = i >= 0 ? el?.querySelector<HTMLElement>(`[data-i="${i}"]`) : null;
    if (!el) return 0;
    if (!row) return 0;
    return row.offsetTop + row.offsetHeight / 2 - el.clientHeight / 2;
  }, []);

  // Followed line: the targeted line while it is pending, otherwise the current line.
  const shown = aim ? aim.i : cur;
  const shownRef = useRef(shown);
  shownRef.current = shown;
  useLayoutEffect(() => {
    if (!follow) return;
    const animate = rich && placed.current;
    placed.current = true;
    scrollTo(centerOf(shown), animate);
  }, [shown, follow, rich, scrollTo, centerOf]);

  // Size change (full screen, phone rotation): immediate re-centring.
  useEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      if (followRef.current) scrollTo(centerOf(shownRef.current), false);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [scrollTo, centerOf]);

  // Manual scrolling: automatic following stops.
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const stop = () => {
      cancelAnimationFrame(glide.current);
      glide.current = 0;
      if (followRef.current) setFollow(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey || e.ctrlKey || e.metaKey || !SCROLL_KEYS.has(e.key)) return;
      // On a line, Space chooses it (without scrolling); other keys scroll or move from one line to
      // another.
      if (e.target === el || (e.key !== ' ' && e.target instanceof Node && el.contains(e.target))) stop();
    };
    // Press on the scrollbar: to the right of the content area (a click in the inner padding, which
    // only focuses the area, does not stop following).
    const onPointer = (e: PointerEvent) => {
      if (e.target === el && e.offsetX >= el.clientWidth) stop();
    };
    el.addEventListener('wheel', stop, { passive: true });
    el.addEventListener('touchmove', stop, { passive: true });
    el.addEventListener('keydown', onKey);
    el.addEventListener('pointerdown', onPointer);
    return () => {
      el.removeEventListener('wheel', stop);
      el.removeEventListener('touchmove', stop);
      el.removeEventListener('keydown', onKey);
      el.removeEventListener('pointerdown', onPointer);
      cancelAnimationFrame(glide.current);
    };
  }, []);

  useLayoutEffect(() => {
    const el = scroller.current;
    if (!follow && el) setGutter(Math.max(0, el.offsetWidth - el.clientWidth));
  }, [follow]);

  function resume() {
    setFollow(true);
    // The button disappears: focus goes back to the lyrics area.
    scroller.current?.focus({ preventScroll: true });
  }

  const canSeek = !!seek && !seek.denied;

  /** Moves playback to the start of line `i`; a new request replaces the previous one. */
  async function goTo(i: number) {
    if (!seek || seek.denied) return;
    const line = lines[i];
    if (!line) return;
    const n = ++request.current;
    hold.current = null;
    setAim({ i, sent: false, since: 0 });
    setFollow(true);
    const from = seekTarget(line[0], seek.duration);
    const ok = await seek.go(from);
    if (n !== request.current) return;
    const since = performance.now();
    if (ok) hold.current = { i, from, since };
    setAim(ok ? { i, sent: true, since } : null);
    if (ok && tip) {
      rememberTip();
    }
  }

  /** Arrows, Home and End on a line: focus on the neighbouring line (or the first, the last). */
  function onLineKey(e: ReactKeyboardEvent<HTMLButtonElement>, i: number) {
    if (!LINE_KEYS.has(e.key) || e.altKey || e.ctrlKey || e.metaKey) return;
    const to =
      e.key === 'ArrowUp' ? i - 1 : e.key === 'ArrowDown' ? i + 1 : e.key === 'Home' ? 0 : lines.length - 1;
    const btn = scroller.current?.querySelector<HTMLButtonElement>(`[data-i="${to}"] button`);
    if (!btn) return;
    e.preventDefault();
    btn.focus();
  }

  // Only one line in the tab order: the one that had focus, otherwise the followed line.
  const tabbable = focused ?? Math.max(0, shown);

  // Note under the slate: why lines are not clickable, or the tip as long as no line has been
  // chosen.
  const denied = seek?.denied ?? null;
  const note = denied ? 'denied' : canSeek && tip ? 'tip' : null;

  return (
    <>
      <div className={`${styles.board} ${big ? styles.boardBig : ''}`}>
        <div
          ref={scroller}
          className={styles.scroller}
          tabIndex={0}
          role="region"
          aria-label={label}
          aria-describedby={note ? noteId : undefined}
        >
          <ol
            className={styles.lines}
            onFocus={(e) => {
              const i = Number((e.target as HTMLElement).closest('li')?.dataset.i);
              if (Number.isInteger(i)) setFocused(i);
            }}
            onBlur={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setFocused(null);
            }}
          >
            {lines.map(([start, text], i) => {
              const empty = !text.trim();
              const kind = i === cur ? styles.now : i < cur ? styles.past : '';
              const content = empty ? (
                <span className={styles.notes}>
                  <Icon name="note" className={styles.note1} />
                  <Icon name="note" className={styles.note2} />
                  <Icon name="note" className={styles.note3} />
                  {!canSeek && <span className="visually-hidden">{t.instrumental}</span>}
                </span>
              ) : (
                text
              );
              const aimed = aim?.i === i;
              return (
                <li
                  key={i}
                  data-i={i}
                  className={`${styles.line} ${kind} ${canSeek ? styles.seekable : ''} ${aimed ? styles.aim : ''}`}
                  aria-current={i === cur ? 'true' : undefined}
                >
                  {canSeek ? (
                    <button
                      type="button"
                      className={styles.seek}
                      tabIndex={i === tabbable ? 0 : -1}
                      aria-label={seekLabel(lang, start, text)}
                      aria-busy={aimed || undefined}
                      title={t.goTo(clockText(start))}
                      onClick={() => goTo(i)}
                      onKeyDown={(e) => onLineKey(e, i)}
                    >
                      {content}
                    </button>
                  ) : (
                    content
                  )}
                </li>
              );
            })}
          </ol>
        </div>
        {!follow && (
          <div className={styles.resumeBar} style={{ right: gutter }}>
            <button type="button" className={`btn btn--small btn--primary ${styles.resume}`} onClick={resume}>
              <Icon name="lecture" size="s" />
              {t.backToLine}
            </button>
          </div>
        )}
      </div>
      {note && (
        <p id={noteId} className={`${styles.seekNote} ${big ? styles.seekNoteBig : ''}`}>
          {note === 'denied' ? (
            <>
              <span className={styles.seekNoteLabel}>{t.notClickable}</span> {denied}
            </>
          ) : (
            <>
              <Icon name="lecture" size="s" />
              <span className={styles.onPointer}>{t.tipPointer}</span>
              <span className={styles.onTouch}>{t.tipTouch}</span>
            </>
          )}
        </p>
      )}
    </>
  );
}
