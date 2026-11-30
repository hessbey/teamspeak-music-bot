// "File d'attente" card: numbered list, reordering by drag and drop (framer-motion's Reorder,
// handle), with the keyboard (Space + arrows) or with the move up/down buttons.
// Stepped movements (staircase easing curves), with no spring or scaling.
//
// Performance: the bot sends up to 300 tracks, refreshed every second. The list only shows the
// first 50 ("Afficher 50 de plus" button), in a height-limited area, and it is only rendered
// again if the order or content of the tracks actually changes.
import { AnimatePresence, Reorder, motion, useDragControls } from 'framer-motion';
import {
  memo,
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type RefObject,
} from 'react';

import { api, safeHref } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { hiddenQueueText, QUEUE_SET_ASIDE } from '@/components/access';
import { fmtDuration, fmtHours, plural } from '@/lib/format';
import { disabledReason } from '@/lib/perm';
import type { Snapshot, TrackView } from '@/lib/types';
import { ConfirmDialog, PromptDialog } from './Dialog';
import { Icon } from './icons';
import { STEPS_3, STEPS_4, useMotionPrefs } from './motion';
import styles from './Queue.module.css';

/** Number of tracks shown at once. */
const PAGE = 50;
/** Beyond this number of rows, the list scrolls in its own area. */
const SCROLL_FROM = 8;
/** From this row on, rendering is deferred by the browser (content-visibility). */
const LAZY_FROM = 20;

const sameIds = (a: readonly number[], b: readonly number[]) =>
  a.length === b.length && a.every((v, i) => v === b[i]);

/** Moves `id` to index `to` (index counted in the list without it). */
function moveTo(list: readonly number[], id: number, to: number): number[] {
  const out = list.filter((x) => x !== id);
  out.splice(Math.max(0, Math.min(to, out.length)), 0, id);
  return out;
}

/** Keeps the local order (move in progress) while following the bot: departed tracks are
 *  removed, new ones inserted at their place in the bot's queue. */
function reconcile(prev: number[], ids: readonly number[]): number[] {
  const present = new Set(ids);
  const kept = prev.filter((id) => present.has(id));
  if (kept.length < ids.length) {
    const known = new Set(kept);
    ids.forEach((id, i) => {
      if (!known.has(id)) kept.splice(Math.min(i, kept.length), 0, id);
    });
  }
  return sameIds(kept, prev) ? prev : kept;
}

/** id → track map, kept as is (same reference) as long as no track changes. */
function useStableTracks(queue: TrackView[]): Map<number, TrackView> {
  const ref = useRef<Map<number, TrackView>>(new Map());
  return useMemo(() => {
    const prev = ref.current;
    let same = prev.size === queue.length;
    const next = new Map<number, TrackView>();
    for (const t of queue) {
      const p = prev.get(t.id);
      const keep =
        p &&
        p.title === t.title &&
        p.link === t.link &&
        p.duration === t.duration &&
        p.requested_by === t.requested_by
          ? p
          : t;
      if (keep !== p) same = false;
      next.set(t.id, keep);
    }
    if (same) return prev;
    ref.current = next;
    return next;
  }, [queue]);
}

const timeFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });
const dayFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long' });

export default function Queue({ state }: { state: Snapshot }) {
  const { act, toast } = useBot();
  const actRef = useRef(act);
  actRef.current = act;
  const { rich, still } = useMotionPrefs();
  const uid = useId();
  const queue = state.queue;
  const byId = useStableTracks(queue);
  const byIdRef = useRef(byId);
  byIdRef.current = byId;
  const totalRef = useRef(state.queue_len);
  totalRef.current = state.queue_len;

  // Local order: follows the bot, except during a move (otherwise the list would "jump").
  const [order, setOrderState] = useState<number[]>(() => queue.map((t) => t.id));
  const orderRef = useRef(order);
  const setOrder = useCallback((next: number[]) => {
    orderRef.current = next;
    setOrderState(next);
  }, []);
  /** Local order restricted to the tracks still in the bot's queue: all indices sent to the bot
     *  are computed on this list (the one displayed). */
  const live = useCallback(() => orderRef.current.filter((id) => byIdRef.current.has(id)), []);

  /** Order known to the bot (last state received, corrected by our own requests). */
  const botIds = useRef<number[]>(queue.map((t) => t.id));
  /** Drag in progress: track, offset between the pointer and the centre of the grabbed row,
     *  last vertical position of the pointer, scrolling area. */
  const dragging = useRef<{
    id: number;
    grabDy: number;
    clientY: number;
    scroller: HTMLElement | null;
    raf: number;
    scrolled: boolean;
  } | null>(null);
  const pending = useRef(0);
  /** Tracks removed here whose removal the bot has not confirmed yet: they are still in
     *  `botIds`, but no longer in the displayed list. */
  const removing = useRef(new Set<number>());
  const holdUntil = useRef(0);
  const chain = useRef<Promise<unknown>>(Promise.resolve());
  const kbMoved = useRef<number | null>(null);
  const kbTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const listRef = useRef<HTMLOListElement>(null);

  const [limit, setLimit] = useState(PAGE);
  const limitRef = useRef(limit);
  limitRef.current = limit;
  const [intro, setIntro] = useState(true);
  const [said, setSaid] = useState('');

  useEffect(() => {
    const ids = queue.map((t) => t.id);
    botIds.current = ids;
    if (dragging.current) return;
    const prev = orderRef.current;
    const busy = pending.current > 0 || kbMoved.current !== null || Date.now() < holdUntil.current;
    const next = busy ? reconcile(prev, ids) : ids;
    if (!sameIds(prev, next)) setOrder(next);
  }, [queue, setOrder]);

  useEffect(() => {
    const t = setTimeout(() => setIntro(false), 1200);
    return () => {
      clearTimeout(t);
      clearTimeout(kbTimer.current);
    };
  }, []);

  const announce = useCallback((msg: string) => {
    // A trailing no-break space forces an identical message to be read again.
    setSaid((prev) => (prev === msg ? `${msg} ` : msg));
  }, []);

  const announceMove = useCallback(
    (id: number, to: number) => {
      const t = byIdRef.current.get(id);
      if (!t) return;
      const total = Math.max(totalRef.current, orderRef.current.length);
      announce(`« ${t.title} » déplacé en position ${to + 1} sur ${total}.`);
    },
    [announce],
  );

  /** Requests to the bot, one after another (arrival order matters for the indices). */
  const enqueue = useCallback((job: () => Promise<boolean>) => {
    pending.current += 1;
    const run = chain.current.then(job, job);
    chain.current = run.finally(() => {
      pending.current -= 1;
    });
    return run;
  }, []);

  const send = useCallback(
    (id: number, to: number) =>
      enqueue(async () => {
        const ok = await actRef.current({ action: 'move', id, to }, { quiet: true });
        if (ok) botIds.current = moveTo(botIds.current, id, to);
        holdUntil.current = ok ? Date.now() + 400 : 0;
        return ok;
      }),
    [enqueue],
  );

  /** End of a keyboard grab: a single request, and only if the position really changed.
     *  With `force` (another action follows and computes its indices on the local order), the
     *  request goes out right away instead of waiting for pending requests to finish. */
  const flushKb = useCallback(
    (force = false) => {
      clearTimeout(kbTimer.current);
      const id = kbMoved.current;
      if (id === null) return;
      if (pending.current > 0 && !force) {
        kbTimer.current = setTimeout(() => flushKb(), 150);
        return;
      }
      kbMoved.current = null;
      const to = live().indexOf(id);
      if (to >= 0 && (pending.current > 0 || to !== botIds.current.indexOf(id))) send(id, to);
      else holdUntil.current = Date.now() + 400;
    },
    [live, send],
  );

  const onReorder = useCallback(
    (nextVisible: number[], moved: number) => {
      const cur = live();
      const next = [...nextVisible, ...cur.slice(nextVisible.length)];
      setOrder(next);
      if (dragging.current) return;
      // Keyboard move (Space then arrows): one grouped request once the row is dropped.
      if (kbMoved.current !== null && kbMoved.current !== moved) flushKb(true);
      kbMoved.current = moved;
      holdUntil.current = Date.now() + 2500;
      announceMove(moved, next.indexOf(moved));
      clearTimeout(kbTimer.current);
      kbTimer.current = setTimeout(() => flushKb(), 450);
    },
    [live, setOrder, flushKb, announceMove],
  );

  /** Position where row `id` would land if its centre were at `centerY` (screen coordinates):
     *  number of displayed rows whose middle is above it. */
  const dropIndex = useCallback((id: number, centerY: number) => {
    const rows = listRef.current?.querySelectorAll<HTMLElement>('li[data-qid]');
    if (!rows) return -1;
    let k = 0;
    rows.forEach((row) => {
      if (Number(row.dataset.qid) === id) return;
      const r = row.getBoundingClientRect();
      if (r.top + r.height / 2 < centerY) k += 1;
    });
    return k;
  }, []);

  /** During automatic scrolling, the pointer no longer moves and Reorder no longer reorders
     *  (it relies on the pointer's velocity): the position is recomputed from the visible position. */
  const followScroll = useCallback(() => {
    const d = dragging.current;
    if (!d || d.raf) return;
    d.scrolled = true;
    d.raf = requestAnimationFrame(() => {
      d.raf = 0;
      if (dragging.current !== d) return;
      const cur = live();
      const k = dropIndex(d.id, d.clientY - d.grabDy);
      if (k >= 0 && k !== cur.indexOf(d.id)) setOrder(moveTo(cur, d.id, k));
    });
  }, [live, dropIndex, setOrder]);

  const onDragStart = useCallback(
    (id: number, clientY: number) => {
      flushKb(true);
      const row = listRef.current?.querySelector<HTMLElement>(`[data-qid="${id}"]`);
      const r = row?.getBoundingClientRect();
      const scroller = listRef.current?.parentElement ?? null;
      scroller?.addEventListener('scroll', followScroll, { passive: true });
      dragging.current = {
        id,
        grabDy: r ? clientY - (r.top + r.height / 2) : 0,
        clientY,
        scroller,
        raf: 0,
        scrolled: false,
      };
    },
    [flushKb, followScroll],
  );
  const onDragMove = useCallback((clientY: number) => {
    if (dragging.current) dragging.current.clientY = clientY;
  }, []);
  const onDragEnd = useCallback(
    (id: number, clientY: number) => {
      const d = dragging.current;
      dragging.current = null;
      if (d) {
        d.scroller?.removeEventListener('scroll', followScroll);
        cancelAnimationFrame(d.raf);
      }
      // If the area scrolled during the drag, final position = where the row was dropped
      // (otherwise the order held by Reorder is authoritative).
      let cur = live();
      const k = d?.scrolled ? dropIndex(id, clientY - d.grabDy) : -1;
      if (k >= 0 && k !== cur.indexOf(id)) {
        cur = moveTo(cur, id, k);
        setOrder(cur);
      }
      // The bot's queue may have changed during the drag (track started playing, track added): the
      // position sent is computed on a list with exactly its members (minus removals still being
      // sent, processed by the bot before this move), and compared with the position the bot knows
      // (as for the keyboard), not with the starting position.
      const target = reconcile(cur, botIds.current.filter((x) => !removing.current.has(x)));
      if (target !== cur) setOrder(target);
      const to = target.indexOf(id);
      if (d && to >= 0 && (pending.current > 0 || to !== botIds.current.indexOf(id))) {
        holdUntil.current = Date.now() + 1500;
        send(id, to);
        announceMove(id, to);
      }
    },
    [live, send, announceMove, dropIndex, followScroll, setOrder],
  );

  const moveBy = useCallback(
    (id: number, delta: -1 | 1) => {
      flushKb(true);
      const cur = live();
      const i = cur.indexOf(id);
      const j = i + delta;
      if (i < 0 || j < 0 || j >= cur.length) return;
      setOrder(moveTo(cur, id, j));
      // Moving down the last displayed track: it stays visible.
      if (j >= limitRef.current) setLimit(j + 1);
      holdUntil.current = Date.now() + 1500;
      send(id, j);
      announceMove(id, j);
      // Keeps focus on the button used (or the other one if it becomes inactive).
      requestAnimationFrame(() => {
        const row = listRef.current?.querySelector<HTMLElement>(`[data-qid="${id}"]`);
        if (!row) return;
        const want = row.querySelector<HTMLButtonElement>(`[data-act="${delta < 0 ? 'up' : 'down'}"]`);
        const other = row.querySelector<HTMLButtonElement>(`[data-act="${delta < 0 ? 'down' : 'up'}"]`);
        (want && !want.disabled ? want : other)?.focus();
      });
    },
    [live, setOrder, send, flushKb, announceMove],
  );

  const remove = useCallback(
    (id: number) => {
      flushKb(true);
      const cur = live();
      const idx = cur.indexOf(id);
      const rest = cur.filter((x) => x !== id);
      const title = byIdRef.current.get(id)?.title;
      setOrder(rest);
      holdUntil.current = Date.now() + 1500;
      if (title) announce(`« ${title} » retiré de la file.`);
      // Focus on the next (or previous) row so as not to lose it.
      requestAnimationFrame(() => {
        const target = rest[Math.min(idx, rest.length - 1)];
        if (target == null) return;
        listRef.current?.querySelector<HTMLButtonElement>(`[data-qid="${target}"] [data-act="remove"]`)?.focus();
      });
      removing.current.add(id);
      enqueue(async () => {
        const ok = await actRef.current({ action: 'remove', id });
        removing.current.delete(id);
        if (ok) botIds.current = botIds.current.filter((x) => x !== id);
        else holdUntil.current = 0;
        return ok;
      });
    },
    [live, setOrder, enqueue, flushKb, announce],
  );

  const [confirmClear, setConfirmClear] = useState(false);
  const [saveOpen, setSaveOpen] = useState(false);

  async function saveAsPlaylist(name: string) {
    try {
      const r = await api.saveQueueAsPlaylist(name);
      toast(r.message ?? 'Playlist enregistrée.');
      return true;
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Erreur', true);
      return false;
    }
  }

  const values = useMemo(() => order.filter((id) => byId.has(id)), [order, byId]);
  const visible = useMemo(() => (values.length > limit ? values.slice(0, limit) : values), [values, limit]);
  const notShown = Math.max(0, state.queue_len - visible.length);
  const canShowMore = values.length > visible.length;
  const canShowLess = limit > PAGE && values.length > PAGE;

  const unknown = queue.filter((t) => t.duration == null).length;
  const beyond = Math.max(0, state.queue_len - queue.length);
  const remainingCurrent = state.current?.duration ? Math.max(0, state.current.duration - state.position) : 0;
  const endsAt =
    state.queue_len > 0 &&
    unknown === 0 &&
    beyond === 0 &&
    state.loop_mode === 'off' &&
    !state.paused &&
    state.connected &&
    (!state.current || state.current.duration != null)
      ? timeFmt.format(new Date(Date.now() + (remainingCurrent + state.queue_duration) * 1000))
      : null;
  const hasAny = state.queue_len > 0 || !!state.current;

  // Permissions: move and remove (control the music), clear (administrators), save (library,
  // outside a game: the queue is then set aside). Everything stays visible, disabled.
  const locked = disabledReason(state, 'control');
  const clearDenied = disabledReason(state, 'admin');
  const saveDenied = disabledReason(state, 'library') ?? (state.blindtest ? QUEUE_SET_ASIDE : null);
  const hidden = state.queue_hidden;

  return (
    <section className={`card ${styles.card}`} aria-labelledby={`${uid}-t`}>
      <div className={styles.head}>
        <h2 id={`${uid}-t`} className={`card-title ${styles.title}`}>
          File d&apos;attente
          {state.queue_len > 0 && (
            <>
              <span className={`px-chip px-chip--danger ${styles.count}`} aria-hidden="true">
                {state.queue_len.toLocaleString('fr-FR')}
              </span>
              <span className="visually-hidden"> ({plural(state.queue_len, 'titre', 'titres')})</span>
            </>
          )}
        </h2>
        <div className={styles.tools}>
          <button
            type="button"
            className="btn btn--small"
            onClick={() => setSaveOpen(true)}
            disabled={!hasAny || !!saveDenied}
            title={saveDenied ?? undefined}
          >
            <Icon name="coffre" />
            Enregistrer comme playlist
          </button>
          <button
            type="button"
            className="btn btn--small btn--danger"
            onClick={() => setConfirmClear(true)}
            disabled={state.queue_len === 0 || !!clearDenied}
            title={clearDenied ?? undefined}
          >
            <Icon name="poubelle" />
            Vider
          </button>
        </div>
      </div>

      {state.queue_len > 0 && !hidden && (
        <p className={styles.summary}>
          <Icon name="sablier" size="s" />
          <span>
            {plural(state.queue_len, 'titre', 'titres')} ·{' '}
            {state.queue_duration > 0 ? fmtHours(state.queue_duration) : 'durée inconnue'}
            {unknown > 0 && state.queue_duration > 0 && (
              <> (+ {plural(unknown, 'durée inconnue', 'durées inconnues')})</>
            )}
            {endsAt && <> · fin vers {endsAt}</>}
          </span>
        </p>
      )}

      <p id={`${uid}-aide`} className="visually-hidden">
        {locked
          ? `File en lecture seule : ${locked}`
          : 'Glisse la poignée pour déplacer un titre, ou sélectionne une ligne puis appuie sur Espace, déplace-la avec les flèches et appuie de nouveau sur Espace. Échap annule.'}
      </p>
      <p className="visually-hidden" role="status">
        {said}
      </p>

      {hidden ? (
        <div className={styles.empty}>
          <Icon name="sablier" size="l" className={styles.emptyIcon} />
          <p className={styles.emptyTitle}>{hiddenQueueText(state.queue_len)}</p>
          <p className="muted">Pendant le blind test, la file d&apos;attente est mise de côté et ses titres restent cachés.</p>
        </div>
      ) : visible.length === 0 ? (
        <div className={styles.empty}>
          <Icon name="note" size="l" className={styles.emptyIcon} />
          <p className={styles.emptyTitle}>La file d&apos;attente est vide.</p>
          <p className="muted">Ajoute un titre ou lance une de tes playlists : le ménestrel attend.</p>
        </div>
      ) : (
        <QueueList
          ids={visible}
          byId={byId}
          total={values.length}
          scroll={visible.length > SCROLL_FROM}
          describedBy={`${uid}-aide`}
          intro={intro}
          rich={rich}
          still={still}
          listRef={listRef}
          locked={locked}
          onReorder={onReorder}
          onDragStart={onDragStart}
          onDragMove={onDragMove}
          onDragEnd={onDragEnd}
          onMove={moveBy}
          onRemove={remove}
        />
      )}

      {!hidden && (notShown > 0 || canShowLess) && (
        <div className={styles.moreRow}>
          {notShown > 0 && <p className={styles.more}>… et {plural(notShown, 'autre titre', 'autres titres')}</p>}
          <div className={styles.moreBtns}>
            {canShowMore && (
              <button
                type="button"
                className="btn btn--small btn--ghost"
                onClick={() => setLimit((l) => l + PAGE)}
              >
                Afficher {Math.min(PAGE, values.length - visible.length)} de plus
              </button>
            )}
            {canShowLess && (
              <button type="button" className="btn btn--small btn--ghost" onClick={() => setLimit(PAGE)}>
                N&apos;afficher que les {PAGE} premiers
              </button>
            )}
          </div>
        </div>
      )}

      <ConfirmDialog
        open={confirmClear}
        title="Vider la file ?"
        message={
          <p>
            {plural(state.queue_len, 'titre sera retiré', 'titres seront retirés')} de la file d&apos;attente. Le titre
            en cours continue.
          </p>
        }
        confirmLabel="Vider la file"
        danger
        onConfirm={() => act({ action: 'clear' })}
        onClose={() => setConfirmClear(false)}
      />
      <PromptDialog
        open={saveOpen}
        title="Enregistrer comme playlist"
        message={<p>Le titre en cours et toute la file d&apos;attente seront gardés dans tes playlists.</p>}
        label="Nom de la playlist"
        initialValue={`File du ${dayFmt.format(new Date())}`}
        submitLabel="Enregistrer"
        onSubmit={saveAsPlaylist}
        onClose={() => setSaveOpen(false)}
      />
    </section>
  );
}

interface ListProps {
  ids: number[];
  byId: Map<number, TrackView>;
  /** Number of known tracks in the queue (displayed or not). */
  total: number;
  scroll: boolean;
  describedBy: string;
  intro: boolean;
  rich: boolean;
  still: boolean;
  listRef: RefObject<HTMLOListElement | null>;
  /** Why the queue is read-only (move, remove), or null. */
  locked: string | null;
  onReorder: (next: number[], moved: number) => void;
  onDragStart: (id: number, clientY: number) => void;
  onDragMove: (clientY: number) => void;
  onDragEnd: (id: number, clientY: number) => void;
  onMove: (id: number, delta: -1 | 1) => void;
  onRemove: (id: number) => void;
}

/** Reorderable list. Memoised: the state refresh every second does not touch it as long as the
 *  order and the tracks are unchanged. */
const QueueList = memo(function QueueList({
  ids,
  byId,
  total,
  scroll,
  describedBy,
  intro,
  rich,
  still,
  listRef,
  locked,
  onReorder,
  onDragStart,
  onDragMove,
  onDragEnd,
  onMove,
  onRemove,
}: ListProps) {
  return (
    // layoutScroll: framer-motion takes this area's scrolling into account (drag, animations).
    <motion.div layoutScroll className={`${styles.scroller} ${scroll ? styles.scrollOn : ''}`}>
      <Reorder.Group as="ol" role="list" axis="y" values={ids} onReorder={onReorder} className={styles.list} ref={listRef}>
        <AnimatePresence initial={rich}>
          {ids.map((id, index) => {
            const t = byId.get(id)!;
            return (
              <QueueItem
                key={id}
                id={id}
                title={t.title}
                link={t.link}
                duration={t.duration}
                requestedBy={t.requested_by}
                index={index}
                last={index === total - 1}
                lazy={index >= LAZY_FROM}
                describedBy={describedBy}
                delay={intro ? Math.min(index, 12) * 0.045 : 0}
                rich={rich}
                still={still}
                locked={locked}
                onDragStart={onDragStart}
                onDragMove={onDragMove}
                onDragEnd={onDragEnd}
                onMove={onMove}
                onRemove={onRemove}
              />
            );
          })}
        </AnimatePresence>
      </Reorder.Group>
    </motion.div>
  );
});

interface ItemProps {
  id: number;
  title: string;
  link: string | null;
  duration: number | null;
  requestedBy: string;
  index: number;
  last: boolean;
  lazy: boolean;
  describedBy: string;
  delay: number;
  rich: boolean;
  still: boolean;
  locked: string | null;
  onDragStart: (id: number, clientY: number) => void;
  onDragMove: (clientY: number) => void;
  onDragEnd: (id: number, clientY: number) => void;
  onMove: (id: number, delta: -1 | 1) => void;
  onRemove: (id: number) => void;
}

const QueueItem = memo(function QueueItem({
  id,
  title,
  link,
  duration,
  requestedBy,
  index,
  last,
  lazy,
  describedBy,
  delay,
  rich,
  still,
  locked,
  onDragStart,
  onDragMove,
  onDragEnd,
  onMove,
  onRemove,
}: ItemProps) {
  const controls = useDragControls();
  const [lifted, setLifted] = useState(false);
  // Grabbed with the keyboard (Space): same look as during a drag.
  const [grabbed, setGrabbed] = useState(false);
  const href = safeHref(link);

  // Permission lost during a keyboard grab: the row is put back down.
  useEffect(() => {
    if (locked) setGrabbed(false);
  }, [locked]);

  function onKeyDown(e: KeyboardEvent<HTMLLIElement>) {
    if (locked || e.target !== e.currentTarget || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === ' ' && !e.repeat) setGrabbed((g) => !g);
    else if (e.key === 'Escape') setGrabbed(false);
  }

  return (
    <Reorder.Item
      as="li"
      value={id}
      data-qid={id}
      dragListener={false}
      dragControls={controls}
      className={`${styles.item} ${lazy ? styles.lazy : ''} ${lifted || grabbed ? styles.lifted : ''}`}
      aria-describedby={describedBy}
      initial={rich ? { opacity: 0, y: 8 } : false}
      animate={{ opacity: 1, y: 0, transition: rich ? { duration: 0.24, delay, ease: STEPS_3 } : { duration: 0 } }}
      exit={
        rich
          ? { opacity: 0, x: 16, transition: { duration: 0.16, ease: STEPS_4 } }
          : { opacity: 0, transition: { duration: 0 } }
      }
      transition={still ? { duration: 0 } : { duration: 0.16, ease: STEPS_4 }}
      onKeyDown={onKeyDown}
      onBlur={() => setGrabbed(false)}
      onDragStart={(_, info) => {
        setLifted(true);
        onDragStart(id, info.point.y - window.scrollY);
      }}
      onDrag={(_, info) => onDragMove(info.point.y - window.scrollY)}
      onDragEnd={(_, info) => {
        setLifted(false);
        onDragEnd(id, info.point.y - window.scrollY);
      }}
    >
      <span className={styles.kbHint} aria-hidden="true">
        {locked ? null : grabbed ? (
          <>
            <kbd>↑</kbd>
            <kbd>↓</kbd> déplacer · <kbd>Espace</kbd> poser · <kbd>Échap</kbd> annuler
          </>
        ) : (
          <>
            <kbd>Espace</kbd> pour déplacer
          </>
        )}
      </span>
      <span
        className={`${styles.grip} ${locked ? styles.gripOff : ''}`}
        aria-hidden="true"
        title={locked ?? 'Glisser pour déplacer'}
        onPointerDown={(e) => {
          e.preventDefault();
          if (!locked) controls.start(e);
        }}
      >
        <Icon name="poignee" />
      </span>
      <span className={styles.num} aria-hidden="true">
        {index + 1}
      </span>
      <span className="visually-hidden">Position {index + 1} : </span>
      <div className={styles.main}>
        {href ? (
          <a
            className={styles.trackTitle}
            href={href}
            target="_blank"
            rel="noopener noreferrer"
            draggable={false}
            title={title}
          >
            {title}
            <span className="visually-hidden"> (ouvre un nouvel onglet)</span>
          </a>
        ) : (
          <span className={styles.trackTitle} title={title}>
            {title}
          </span>
        )}
      </div>
      <div className={styles.meta}>
        <span className={styles.dur} title={duration == null ? 'Durée inconnue' : undefined}>
          {duration == null ? '—:—' : fmtDuration(duration)}
        </span>
        <span className={styles.by} title={`Demandé par ${requestedBy}`}>
          <Icon name="utilisateur" size="s" />
          <span className={styles.byName}>
            <span className="visually-hidden">demandé par </span>
            {requestedBy}
          </span>
        </span>
      </div>
      <div className={styles.move}>
        <button
          type="button"
          className={`btn btn--ghost btn--icon btn--small ${styles.iconBtn}`}
          data-act="up"
          onClick={() => onMove(id, -1)}
          disabled={index === 0 || !!locked}
          aria-label={`Monter « ${title} »`}
          title={locked ?? 'Monter'}
        >
          <Icon name="haut" />
        </button>
        <button
          type="button"
          className={`btn btn--ghost btn--icon btn--small ${styles.iconBtn}`}
          data-act="down"
          onClick={() => onMove(id, 1)}
          disabled={last || !!locked}
          aria-label={`Descendre « ${title} »`}
          title={locked ?? 'Descendre'}
        >
          <Icon name="bas" />
        </button>
      </div>
      <button
        type="button"
        className={`btn btn--ghost btn--icon btn--small ${styles.iconBtn} ${styles.removeBtn}`}
        data-act="remove"
        onClick={() => onRemove(id)}
        disabled={!!locked}
        aria-label={`Retirer « ${title} » de la file`}
        title={locked ?? 'Retirer'}
      >
        <Icon name="croix" />
      </button>
    </Reorder.Item>
  );
});
