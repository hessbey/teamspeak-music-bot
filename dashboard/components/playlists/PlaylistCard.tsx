// Card of a library playlist, as a wooden plank (night) or parchment (day).
// Front: source banner (pixel shield), info, actions.
// Back (a panel that settles on top, in steps): play mode, or delete confirmation.

import { motion as m } from 'framer-motion';
import { memo, useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import type { MotionLevel } from '@/lib/bot';
import { fmtDate, fmtNumber, useLang } from '@/lib/i18n';
import type { PlaylistSummary, PlayMode } from '@/lib/types';
import { IconCheck, IconClock, IconClose, IconExternal, IconList, IconPencil, IconPlay, IconSync, IconTrash } from './Icons';
import { playlistInGameText } from '@/components/access';
import { messages } from './messages';
import PlayOptions, { allowedMode } from './PlayOptions';
import styles from './PlaylistCard.module.css';
import SourceCrest, { sourceClass, sourceName } from './SourceCrest';
import { useTilt } from './useTilt';
import { stepsEase } from '@/components/fx/PageTransition';
import { fmtAgo, fmtTotal, sourceHref, updatesFromSource } from './util';

export type Fresh = 'created' | 'updated';

interface Props {
  p: PlaylistSummary;
  index: number;
  motion: MotionLevel;
  fresh?: Fresh;
  /** Temporary highlight (after "Show" in the import results). */
  flash: boolean;
  syncing: boolean;
  /** Mode offered by default (last mode used). */
  defaultMode: PlayMode;
  defaultShuffle: boolean;
  /** Reasons for refusals, or null: play (add, next), replace the queue, edit this playlist
     *  (rename, delete, update: administrators and the person who added it). */
  playDenied: string | null;
  replaceDenied: string | null;
  manageDenied: string | null;
  /** Playlist drawn by the current blind test: tracks unreadable, deletion refused. */
  inGame: boolean;
  onPlay: (p: PlaylistSummary, mode: PlayMode, shuffle: boolean) => Promise<boolean>;
  onSync: (p: PlaylistSummary) => void;
  onRename: (p: PlaylistSummary, name: string) => Promise<boolean>;
  onDelete: (p: PlaylistSummary) => Promise<boolean>;
  onOpen: (p: PlaylistSummary) => void;
}

type Face = 'front' | 'play' | 'delete';

function PlaylistCard(props: Props) {
  const { p, index, motion, fresh, syncing, defaultMode, defaultShuffle, playDenied, replaceDenied, manageDenied, inGame } = props;
  const { lang } = useLang();
  const t = messages[lang].card;
  const blocked = { replace: replaceDenied };
  // Delete and resync: also refused for a playlist used by the current game.
  const deleteDenied = manageDenied ?? (inGame ? playlistInGameText(lang) : null);
  const syncDenied = deleteDenied;
  const [face, setFace] = useState<Face>('front');
  const [back, setBack] = useState<'play' | 'delete'>('play');
  const [mode, setMode] = useState<PlayMode>(defaultMode);
  const [shuffle, setShuffle] = useState(defaultShuffle);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(p.name);
  const [busy, setBusy] = useState(false);
  const [pulse, setPulse] = useState(0);

  const backRef = useRef<HTMLElement>(null);
  const opener = useRef<HTMLButtonElement | null>(null);
  const renameBtn = useRef<HTMLButtonElement>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const wasTurned = useRef(false);

  const full = motion === 'full';
  const tilt = useTilt<HTMLDivElement>(full && face === 'front' && !editing && !syncing);
  const turned = face !== 'front';
  const nameId = `pl-${p.id}-nom`;

  // Opens the back: focus follows (first control), then returns to the originating button.
  useEffect(() => {
    if (turned) {
      wasTurned.current = true;
      const root = backRef.current;
      const first =
        root?.querySelector<HTMLElement>('input:checked') ??
        root?.querySelector<HTMLElement>(`.${styles.primaryAction}`) ??
        root?.querySelector<HTMLElement>('input, button');
      requestAnimationFrame(() => first?.focus({ preventScroll: true }));
    } else if (wasTurned.current) {
      wasTurned.current = false;
      const btn = opener.current;
      requestAnimationFrame(() => btn?.focus({ preventScroll: true }));
    }
  }, [turned]);

  useEffect(() => {
    if (editing) {
      nameInput.current?.focus();
      nameInput.current?.select();
    }
  }, [editing]);

  function openBack(which: 'play' | 'delete', btn: HTMLButtonElement) {
    opener.current = btn;
    if (which === 'play') {
      setMode(allowedMode(defaultMode, blocked));
      setShuffle(defaultShuffle);
    }
    setBack(which);
    setFace(which);
  }

  // During a request, the controls that trigger it stay focusable (aria-disabled rather than
  // disabled): a disabled element would lose keyboard focus, sent back to <body>, and Escape would
  // no longer reach the back. The handlers therefore ignore actions themselves while sending.
  // Permission removed while choosing: "Replace the queue" gives way to "Add to the end".
  useEffect(() => {
    if (replaceDenied && mode === 'replace') setMode('append');
  }, [replaceDenied, mode]);
  // Permission removed while choosing (game started, left the channel): the back closes, the
  // ongoing rename is abandoned.
  useEffect(() => {
    if (busy) return;
    if ((face === 'play' && playDenied) || (face === 'delete' && deleteDenied)) setFace('front');
  }, [face, busy, playDenied, deleteDenied]);
  useEffect(() => {
    if (manageDenied) setEditing(false);
  }, [manageDenied]);

  async function launch() {
    if (busy || playDenied || (mode === 'replace' && replaceDenied)) return;
    setBusy(true);
    const ok = await props.onPlay(p, mode, shuffle);
    setBusy(false);
    if (ok) {
      setFace('front');
      setPulse((n) => n + 1);
    }
  }

  async function confirmDelete() {
    if (busy || deleteDenied) return;
    setBusy(true);
    const ok = await props.onDelete(p);
    if (!ok) setBusy(false);
  }

  async function saveName(e: FormEvent) {
    e.preventDefault();
    if (busy) return;
    const name = draft.trim();
    if (!name || name === p.name) {
      setEditing(false);
      renameBtn.current?.focus();
      return;
    }
    setBusy(true);
    const ok = await props.onRename(p, name);
    setBusy(false);
    if (ok) {
      setEditing(false);
      setTimeout(() => renameBtn.current?.focus(), 0);
    }
  }

  function onBackKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && !busy) {
      e.stopPropagation();
      setFace('front');
    }
  }

  function cancelRename() {
    if (busy) return;
    setDraft(p.name);
    setEditing(false);
    setTimeout(() => renameBtn.current?.focus(), 0);
  }

  function onNameKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      cancelRename();
    }
  }

  function closeBack() {
    if (!busy) setFace('front');
  }

  const total = fmtTotal(lang, p.duration);
  const href = sourceHref(p.source_url);
  const label = sourceName(lang, p.source);

  // Entrance in four 4 px steps (cards arrive one after another), exit in three steps.
  const anim =
    motion === 'off'
      ? { initial: false as const }
      : full
        ? {
            layout: 'position' as const,
            initial: { opacity: 0, y: 16 },
            animate: { opacity: 1, y: 0 },
            exit: { opacity: 0, y: 8, transition: { duration: 0.18, ease: stepsEase(3) } },
            transition: { duration: 0.24, ease: stepsEase(4), delay: Math.min(index, 10) * 0.05 },
          }
        : {
            initial: { opacity: 0 },
            animate: { opacity: 1 },
            exit: { opacity: 0, transition: { duration: 0.15, ease: stepsEase(2) } },
            transition: { duration: 0.2, ease: stepsEase(3) },
          };

  const classes = [
    styles.cell,
    sourceClass(p.source),
    turned ? styles.turned : '',
    full ? styles.full : '',
    motion === 'off' ? styles.off : '',
    fresh ? styles.isFresh : '',
    props.flash ? styles.flash : '',
  ].join(' ');
  // Waiting for resync: spinning arrows, or a static hourglass if loops are off.
  const waitIcon = full ? <IconSync className={styles.spin} /> : <IconClock />;

  return (
    <m.article {...anim} id={`pl-${p.id}`} tabIndex={-1} className={classes} aria-labelledby={nameId}>
      <div className={styles.stage} onPointerMove={tilt.onPointerMove} onPointerLeave={tilt.onPointerLeave}>
        <div className={styles.tilt} ref={tilt.target}>
          <div className={styles.pile}>
            {/* ----- Front ----- */}
            <section className={styles.front} inert={turned}>
              <div className={styles.band}>
                <SourceCrest source={p.source} className={styles.crest} />
                <span className={styles.sourceName}>{label}</span>
                <span className={styles.bigCount} aria-hidden="true">
                  <span className={styles.bigNum}>{fmtNumber(lang, p.count)}</span>
                  <span className={styles.bigUnit}>{t.unit(p.count)}</span>
                </span>
              </div>

              <div className={styles.body}>
                {editing ? (
                  <form className={styles.rename} onSubmit={saveName}>
                    <label className="visually-hidden" htmlFor={`${nameId}-champ`}>
                      {t.newName}
                    </label>
                    <input
                      ref={nameInput}
                      id={`${nameId}-champ`}
                      className={`input ${styles.renameInput}`}
                      value={draft}
                      maxLength={100}
                      onChange={(e) => setDraft(e.target.value)}
                      onKeyDown={onNameKey}
                      readOnly={busy}
                      required
                    />
                    <button type="submit" className={`btn btn--primary btn--icon ${styles.iconBtn}`} aria-label={t.saveName} title={t.save} aria-disabled={busy}>
                      <IconCheck />
                    </button>
                    <button
                      type="button"
                      className={`btn btn--ghost btn--icon ${styles.iconBtn}`}
                      aria-label={t.cancelRename}
                      title={t.cancel}
                      aria-disabled={busy}
                      onClick={cancelRename}
                    >
                      <IconClose />
                    </button>
                  </form>
                ) : null}
                {fresh && <span className={styles.freshTag}>{fresh === 'created' ? t.created : t.updated}</span>}
                <h3 id={nameId} className={`${styles.name} ${editing ? 'visually-hidden' : ''}`} title={p.name}>
                  {p.name}
                </h3>

                <p className={styles.meta}>
                  <span>
                    <span className="visually-hidden">{t.tracksHidden(p.count)}</span>
                    {total ? t.length(total) : t.unknownDuration}
                  </span>
                  <span>
                    {t.updatedAgo}
                    <time dateTime={new Date(p.updated_at * 1000).toISOString()} title={fmtDate(lang, p.updated_at)}>
                      {fmtAgo(lang, p.updated_at)}
                    </time>
                  </span>
                  {p.added_by && (
                    <span className={styles.addedBy} title={t.addedBy(p.added_by.name)}>
                      {t.addedBy(p.added_by.name)}
                    </span>
                  )}
                  {(p.removed_count ?? 0) > 0 && <span>{t.removed(p.removed_count ?? 0)}</span>}
                </p>

                <div className={styles.actions}>
                  <button
                    type="button"
                    className={`btn btn--primary ${styles.mainBtn}`}
                    aria-label={t.playLabel(p.name)}
                    onClick={(e) => openBack('play', e.currentTarget)}
                    disabled={p.count === 0 || !!playDenied}
                    title={playDenied ?? undefined}
                  >
                    <IconPlay /> {t.play}
                  </button>
                  <button
                    type="button"
                    className={`btn ${styles.mainBtn}`}
                    aria-label={t.tracksLabel(p.name)}
                    onClick={() => props.onOpen(p)}
                    disabled={inGame}
                    title={inGame ? playlistInGameText(lang) : undefined}
                  >
                    <IconList /> {t.tracks}
                  </button>
                </div>

                <div className={styles.tools}>
                  {href ? (
                    <a
                      className={styles.sourceLink}
                      href={href}
                      target="_blank"
                      rel="noopener noreferrer"
                      title={p.source_url}
                      aria-label={t.openSource(p.name, label)}
                    >
                      <IconExternal /> <span>{t.source}</span>
                    </a>
                  ) : (
                    <span className={styles.sourceNote} title={p.source_url || undefined}>
                      {p.source_url ? t.notWeb : t.noSource}
                    </span>
                  )}
                  <span className={styles.toolBtns}>
                    {updatesFromSource(p) && (
                      <button
                        type="button"
                        className={`btn btn--ghost btn--icon ${styles.iconBtn}`}
                        aria-label={t.syncLabel(p.name, label)}
                        title={syncDenied ?? t.sync}
                        onClick={() => !syncing && !syncDenied && props.onSync(p)}
                        aria-disabled={syncing}
                        disabled={!!syncDenied}
                      >
                        {syncing ? waitIcon : <IconSync />}
                      </button>
                    )}
                    <button
                      ref={renameBtn}
                      type="button"
                      className={`btn btn--ghost btn--icon ${styles.iconBtn}`}
                      aria-label={t.renameLabel(p.name)}
                      title={manageDenied ?? t.rename}
                      onClick={() => {
                        setDraft(p.name);
                        setEditing(true);
                      }}
                      disabled={editing || !!manageDenied}
                    >
                      <IconPencil />
                    </button>
                    <button
                      type="button"
                      className={`btn btn--ghost btn--icon ${styles.iconBtn} ${styles.dangerBtn}`}
                      aria-label={t.deleteLabel(p.name)}
                      title={deleteDenied ?? t.delete}
                      onClick={(e) => openBack('delete', e.currentTarget)}
                      disabled={!!deleteDenied}
                    >
                      <IconTrash />
                    </button>
                  </span>
                </div>
              </div>

              {syncing && (
                <div className={styles.veil} role="status">
                  <span className={styles.veilBox}>
                    {waitIcon}
                    <span>{t.syncing}</span>
                  </span>
                </div>
              )}
            </section>

            {/* ----- Back ----- */}
            <section
              ref={backRef}
              className={`${styles.back} ${back === 'delete' ? styles.backDanger : ''}`}
              inert={!turned}
              aria-label={back === 'delete' ? t.deleteLabel(p.name) : t.playLabel(p.name)}
              onKeyDown={onBackKey}
            >
              {back === 'play' ? (
                <>
                  <div className={styles.backHead}>
                    <SourceCrest source={p.source} className={styles.backCrest} />
                    <div className={styles.backTitle}>
                      <span className={styles.kicker}>{t.play}</span>
                      <span className={styles.backName}>{p.name}</span>
                    </div>
                  </div>
                  <PlayOptions
                    name={`pl-${p.id}-mode`}
                    mode={mode}
                    shuffle={shuffle}
                    onMode={setMode}
                    onShuffle={setShuffle}
                    disabled={busy}
                    blocked={blocked}
                  />
                  <div className={styles.backActions}>
                    <button type="button" className="btn btn--ghost" onClick={closeBack} aria-disabled={busy}>
                      {t.cancel}
                    </button>
                    <button
                      type="button"
                      className={`btn btn--primary ${styles.primaryAction}`}
                      onClick={launch}
                      aria-disabled={busy}
                    >
                      <IconPlay /> {busy ? t.sending : t.start}
                    </button>
                  </div>
                </>
              ) : (
                <div className={styles.danger}>
                  <IconTrash className={`px-icon--l ${styles.dangerIcon}`} />
                  <h3 className={styles.dangerTitle}>{t.deleteTitle}</h3>
                  <p className={styles.dangerText}>
                    {t.deleteBefore}
                    <strong>{p.name}</strong>
                    {t.deleteAfter(p.count)}
                  </p>
                  <div className={styles.backActions}>
                    <button type="button" className={`btn btn--ghost ${styles.primaryAction}`} onClick={closeBack} aria-disabled={busy}>
                      {t.keep}
                    </button>
                    <button
                      type="button"
                      className="btn btn--danger"
                      onClick={confirmDelete}
                      aria-disabled={busy}
                    >
                      {busy ? t.deleting : t.delete}
                    </button>
                  </div>
                </div>
              )}
            </section>
          </div>
        </div>
        {pulse > 0 && (
          <span key={pulse} className={styles.pulse} aria-hidden="true">
            {t.onItsWay}
          </span>
        )}
      </div>
    </m.article>
  );
}

export default memo(PlaylistCard);
