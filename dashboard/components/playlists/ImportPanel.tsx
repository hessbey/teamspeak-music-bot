// Import panel: one or more playlist links (YouTube, Spotify, Apple Music, SoundCloud).

import { AnimatePresence, motion as m } from 'framer-motion';

import { useEffect, useMemo, useRef, useState, type FormEvent, type RefObject } from 'react';

import { stepsEase } from '@/components/fx/PageTransition';
import { api } from '@/lib/api';
import { useBot, type MotionLevel } from '@/lib/bot';
import { useLang } from '@/lib/i18n';
import { importLinkLimit, lockedLinksNote, MAX_LINKS, playlistEditReason } from '@/lib/perm';
import type { ImportResult, PlaylistSummary } from '@/lib/types';
import { IconCheck, IconChevron, IconClose, IconPlus, IconScroll, IconSync, IconWarn } from './Icons';
import { messages, type ImportMessages } from './import.messages';
import styles from './ImportPanel.module.css';
import SourceCrest, { sourceClass, sourceName } from './SourceCrest';
import Tavern from './Tavern';
import { errorText, fmtTotal, linkKey, parseLinks, upperFirst, type LinkLine } from './util';

/** Accepted sources, in display order (example links: import.messages.ts, `examples`). */
const SOURCES = ['youtube', 'spotify', 'apple', 'soundcloud'] as const;

interface Props {
  motion: MotionLevel;
  inputRef: RefObject<HTMLTextAreaElement | null>;
  /** Current library (to recognise links already imported). */
  library: PlaylistSummary[] | null;
  queueLen: number;
  hasCurrent: boolean;
  /** Import refused, or null (open to any session). */
  denied: string | null;
  /** Saving the queue refused (queue set aside by a game), or null. */
  saveDenied: string | null;
  /** On a small screen, the panel can be collapsed behind a button. */
  collapsible: boolean;
  open: boolean;
  onToggle: (open: boolean) => void;
  onImported: (results: ImportResult[]) => void;
  onShow: (id: string) => void;
  onQueueSaved: () => void;
}

/** Label of the badge for an analysed link. */
function chipLabel(t: ImportMessages['chip'], name: string, l: LinkLine, existing: PlaylistSummary | undefined): string {
  if (!l.source) return t.notLink;
  if (l.duplicate) return t.duplicate;
  if (existing) return t.imported(name);
  if (l.videoInList) return t.wholePlaylist(name);
  if (l.source === 'youtube' && l.single) return t.singleVideo(name);
  if (l.single) return t.singleTrack(name);
  return name;
}

export default function ImportPanel(props: Props) {
  const { motion, inputRef, library, collapsible, open, onToggle, onImported, onShow, onQueueSaved, denied } = props;
  const { toast, state } = useBot();
  const { lang } = useLang();
  const t = messages[lang];
  const [text, setText] = useState('');
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState<string[]>([]);
  const [elapsed, setElapsed] = useState(0);
  const [results, setResults] = useState<ImportResult[] | null>(null);
  const [sentName, setSentName] = useState('');
  const [error, setError] = useState('');
  const [status, setStatus] = useState('');
  const resultsRef = useRef<HTMLDivElement>(null);
  const waitRef = useRef<HTMLDivElement>(null);

  const lines = useMemo(() => parseLinks(text), [text]);
  const byKey = useMemo(() => {
    const map = new Map<string, PlaylistSummary>();
    for (const p of library ?? []) if (p.source_url) map.set(linkKey(p.source_url), p);
    return map;
  }, [library]);

  const valid = lines.filter((l) => l.source && !l.duplicate);
  const invalid = lines.filter((l) => !l.source);
  const dups = lines.filter((l) => l.duplicate).length;
  const inList = valid.filter((l) => l.videoInList);
  const existingCount = valid.filter((l) => byKey.has(l.key)).length;
  // A member imports 5 links at a time; an administrator 20.
  const maxLinks = state ? importLinkLimit(state) : MAX_LINKS;
  const tooMany = valid.length > maxLinks;
  // Link already imported by someone else: updating it is up to its author and the administrators.
  const lockReason = (p: PlaylistSummary | undefined) => (p && state ? playlistEditReason(lang, state, p) : null);
  const locked = valid.map((l) => byKey.get(l.key)).filter((p): p is PlaylistSummary => !!lockReason(p));
  const allLocked = valid.length > 0 && locked.length === valid.length;
  const lockedNote = lockedLinksNote(lang, locked);
  const single = valid.length === 1;
  const singleExisting = single ? byKey.get(valid[0].key) : undefined;
  const singleLocked = lockReason(singleExisting);
  const full = motion === 'full';
  const animate = motion !== 'off';
  const collapsed = collapsible && !open;

  // Short summary for screen readers (the list of badges is not read again on every keystroke).
  const summary = useMemo(() => {
    if (lines.length === 0) return '';
    const a = t.analysis;
    const parts = [a.valid(valid.length)];
    if (existingCount) parts.push(a.existing(existingCount));
    if (dups) parts.push(a.duplicates(dups));
    if (invalid.length) parts.push(a.ignored(invalid.length));
    return parts.join(', ') + '.';
  }, [t, lines.length, valid.length, existingCount, dups, invalid.length]);

  useEffect(() => {
    if (!busy) return;
    const start = Date.now();
    setElapsed(0);
    const t = setInterval(() => setElapsed((Date.now() - start) / 1000), 250);
    return () => clearInterval(t);
  }, [busy]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || denied || valid.length === 0 || tooMany || allLocked) return;
    // A link already imported (even in another form: www, share parameters…) is sent as it is
    // stored, so that the bot updates the playlist instead of creating another one.
    const urls = valid.map((l) => byKey.get(l.key)?.source_url ?? l.url);
    const chosen = single && !singleExisting ? name.trim() : '';
    const ignored = invalid.map((l) => l.raw);
    setBusy(true);
    setPending(urls);
    setError('');
    setResults(null);
    setStatus(t.running(urls.length));
    requestAnimationFrame(() => {
      const w = waitRef.current;
      if (!w) return;
      w.focus({ preventScroll: true });
      // The form collapses: the barrel must stay in view (especially on a phone).
      const r = w.getBoundingClientRect();
      if (r.top < 80 || r.bottom > window.innerHeight) w.scrollIntoView({ block: 'center', behavior: animate ? 'smooth' : 'auto' });
    });
    try {
      const r = await api.importPlaylists(urls, chosen || undefined);
      setResults(r.results);
      setSentName(chosen);
      // Only what still needs fixing is kept in the text area: failures and unrecognised lines.
      const failed = r.results.filter((x) => !x.ok).map((x) => x.url);
      setText([...failed, ...ignored].join('\n'));
      setTimeout(() => inputRef.current?.scrollTo(0, 0), 0);
      if (failed.length === 0) setName('');
      onImported(r.results);
      const created = r.results.filter((x) => x.ok && x.created).length;
      const updated = r.results.filter((x) => x.ok && !x.created).length;
      const partial = r.results.filter((x) => x.ok && x.truncated).length;
      const parts = [];
      if (created) parts.push(t.done.created(created));
      if (updated) parts.push(t.done.updated(updated));
      if (partial) parts.push(t.done.partial(partial));
      if (failed.length) parts.push(t.done.failed(failed.length));
      toast(upperFirst(parts.join(', ') || t.done.nothing) + '.', created + updated === 0);
      setStatus('');
      setTimeout(() => resultsRef.current?.focus({ preventScroll: false }), 50);
    } catch (err) {
      setError(errorText(t.failed, err));
      setStatus('');
      setTimeout(() => inputRef.current?.focus(), 50);
    } finally {
      setBusy(false);
    }
  }

  const srcNames = Array.from(new Set(pending.map((u) => sourceName(lang, parseLinks(u)[0]?.source ?? 'autre'))));
  const waitLine = t.waitLines[Math.floor(elapsed / 4) % t.waitLines.length](srcNames.join(', ') || t.waitSomewhere);

  return (
    <section
      className={`card ${styles.panel} ${collapsed ? styles.isCollapsed : ''} ${animate ? '' : styles.still}`}
      aria-labelledby="import-titre"
    >
      <div className={styles.head}>
        <h2 className="card-title" id="import-titre">
          {t.title}
        </h2>
        {collapsible && (
          <button
            type="button"
            className={`btn ${open ? 'btn--ghost' : 'btn--primary'} ${styles.toggle}`}
            aria-expanded={open}
            aria-controls="import-corps"
            onClick={() => onToggle(!open)}
          >
            {open ? t.collapse : busy ? t.importing : t.add}
            <IconChevron className={styles.chevron} />
          </button>
        )}
      </div>
      {collapsed && (
        <p className={styles.collapsedLead}>
          <span className={styles.miniCrests} aria-hidden="true">
            {SOURCES.map((s) => (
              <SourceCrest key={s} source={s} scale={1} />
            ))}
          </span>
          {t.collapsedLead}
        </p>
      )}

      <span className="visually-hidden" role="status">
        {status}
      </span>

      <div id="import-corps" className={styles.body} hidden={collapsed}>
        <p className={styles.lead}>{t.lead}</p>

        <ul className={styles.sources} aria-label={t.sources}>
          {SOURCES.map((s) => (
            <li key={s} className={`${styles.source} ${sourceClass(s)}`} title={t.examples[s]}>
              <SourceCrest source={s} />
              <span>{sourceName(lang, s)}</span>
            </li>
          ))}
        </ul>

        <div className={styles.formWrap}>
          <form onSubmit={submit} className={styles.form} aria-busy={busy}>
            {denied && (
              <div className={`${styles.notice} ${styles.denied}`}>
                <IconWarn className={styles.noticeIcon} />
                <div className={styles.noticeBody}>
                  <p>
                    {denied} {t.disabled}
                  </p>
                </div>
              </div>
            )}
            <fieldset disabled={busy || !!denied} className={styles.fieldset} title={denied ?? undefined}>
              <label className="field">
                <span>{t.links}</span>
                <textarea
                  ref={inputRef}
                  className={`textarea ${styles.textarea}`}
                  rows={Math.min(10, Math.max(4, text.split('\n').length + 1))}
                  wrap="off"
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  placeholder={'https://open.spotify.com/album/…\nhttps://music.apple.com/…\nhttps://youtube.com/playlist?…'}
                  spellCheck={false}
                  autoCapitalize="off"
                  autoCorrect="off"
                  aria-describedby="import-analyse"
                />
              </label>

              <div className={styles.analysis}>
                {lines.length > 0 && (
                  <span className={`${styles.counter} ${tooMany ? styles.counterBad : ''}`} aria-hidden="true">
                    {valid.length} / {maxLinks}
                  </span>
                )}
                <p id="import-analyse" className={styles.summary} aria-live="polite">
                  {lines.length === 0 ? t.upTo(maxLinks) : summary}
                </p>
              </div>

              {lines.length > 0 && (
                <ul className={styles.chips} aria-label={t.recognized}>
                  {lines.slice(0, 24).map((l, i) => {
                    const existing = l.source && !l.duplicate ? byKey.get(l.key) : undefined;
                    return (
                      <li
                        key={`${l.line}-${l.raw}-${i}`}
                        className={[
                          styles.chip,
                          l.source ? sourceClass(l.source) : styles.chipBad,
                          l.duplicate ? styles.chipDup : '',
                          l.videoInList ? styles.chipWarn : '',
                        ].join(' ')}
                        title={l.url}
                      >
                        {l.source ? <SourceCrest source={l.source} scale={1} /> : <IconWarn className={styles.chipWarnIcon} />}
                        <span>{chipLabel(t.chip, l.source ? sourceName(lang, l.source) : '', l, existing)}</span>
                      </li>
                    );
                  })}
                  {lines.length > 24 && <li className={styles.chip}>+{lines.length - 24}</li>}
                </ul>
              )}

              {inList.length > 0 && (
                <div className={styles.notice}>
                  <IconWarn className={styles.noticeIcon} />
                  <div className={styles.noticeBody}>
                    <p>{t.videoInList(inList.length)}</p>
                    <p>{t.singleVideo}</p>
                  </div>
                </div>
              )}

              {tooMany && (
                <p className={`error ${styles.note}`} role="alert">
                  {t.tooMany(maxLinks, valid.length - maxLinks)}
                </p>
              )}
              {lockedNote && !single && <p className={styles.note}>{lockedNote.note}</p>}
              {invalid.length > 0 && !tooMany && (
                <p className={styles.note}>{t.invalid(invalid.length)}</p>
              )}

              <label className="field">
                <span>
                  {t.name} <span className={styles.optional}>{t.optional}</span>
                </span>
                <input
                  className="input"
                  value={single && !singleExisting ? name : ''}
                  onChange={(e) => setName(e.target.value)}
                  maxLength={100}
                  disabled={!single || !!singleExisting}
                  placeholder={single ? (singleExisting ? t.namePlaceholder.kept : t.namePlaceholder.original) : t.namePlaceholder.single}
                  aria-describedby="import-nom-aide"
                />
              </label>
              <p id="import-nom-aide" className={styles.hint}>
                {singleExisting && singleLocked
                  ? t.nameHint.locked(singleExisting.name, singleExisting.added_by?.name ?? null)
                  : singleExisting
                    ? t.nameHint.existing(singleExisting.name)
                    : single
                      ? t.nameHint.single
                      : t.nameHint.several}
              </p>

              <button
                type="submit"
                className={`btn btn--primary ${styles.submit}`}
                disabled={busy || valid.length === 0 || tooMany || allLocked}
                title={(allLocked && (singleLocked ?? lockedNote?.title)) || undefined}
              >
                <IconPlus />
                {valid.length > 1 ? t.submitMany(valid.length) : singleExisting ? t.update : t.submit}
              </button>
            </fieldset>
          </form>

          <AnimatePresence>
            {busy && (
              <m.div
                key="attente"
                ref={waitRef}
                tabIndex={-1}
                className={styles.wait}
                aria-label={t.wait}
                initial={animate ? { opacity: 0, y: 8 } : false}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: stepsEase(3) }}
              >
                <Tavern kind="tonneau" animated={full} className={styles.scene} />
                <p className={styles.waitTitle}>{t.wait}</p>
                <p className={styles.waitLine} aria-hidden="true">
                  {waitLine}
                </p>
                <p className={styles.waitMeta} aria-hidden="true">
                  <span>{t.linkCount(pending.length)}</span>
                  <span>·</span>
                  <span className={styles.timer}>{Math.floor(elapsed)} s</span>
                </p>
                <span className={styles.bar} aria-hidden="true" />
              </m.div>
            )}
          </AnimatePresence>
        </div>

        {error && (
          <div className={`banner ${styles.errorBanner}`} role="alert">
            <IconWarn /> <span>{error}</span>
          </div>
        )}

        <AnimatePresence>
          {results && (
            <m.div
              key="resultats"
              ref={resultsRef}
              tabIndex={-1}
              className={styles.results}
              initial={animate ? { opacity: 0, y: 8 } : false}
              animate={{ opacity: 1, y: 0 }}
              exit={animate ? { opacity: 0, transition: { duration: 0.12, ease: stepsEase(2) } } : undefined}
              transition={{ duration: 0.18, ease: stepsEase(3) }}
              role="region"
              aria-labelledby="import-resultats"
            >
              <div className={styles.resultsHead}>
                <h3 id="import-resultats" className={styles.resultsTitle}>
                  {t.result.title}
                </h3>
                <button type="button" className="btn btn--ghost btn--small" onClick={() => setResults(null)}>
                  <IconClose /> {t.result.close}
                </button>
              </div>
              <ul className={styles.resultList}>
                {results.map((r, i) => (
                  <m.li
                    key={`${r.url}-${i}`}
                    className={`${styles.result} ${r.ok ? (r.created ? styles.created : styles.updated) : styles.failed}`}
                    initial={animate ? { opacity: 0, x: -8 } : false}
                    animate={{ opacity: 1, x: 0 }}
                    transition={{ delay: animate ? 0.08 * i : 0, duration: 0.16, ease: stepsEase(2) }}
                  >
                    <span className={styles.resultIcon} aria-hidden="true">
                      {r.ok ? r.created ? <IconCheck /> : <IconSync /> : <IconClose />}
                    </span>
                    <span className={styles.resultBody}>
                      <span className={styles.resultState}>{r.ok ? (r.created ? t.result.created : t.result.updated) : t.result.failed}</span>
                      {r.playlist ? (
                        <>
                          <span className={styles.resultName}>{r.playlist.name}</span>
                          <span className={styles.resultMeta}>
                            {t.result.tracks(r.playlist.count)}
                            {fmtTotal(lang, r.playlist.duration) && ` · ${fmtTotal(lang, r.playlist.duration)}`}
                          </span>
                          {r.truncated && (
                            <span className={styles.resultWarn}>
                              {r.partial ? (
                                <>
                                  {t.result.partial}
                                  {r.playlist.source === 'spotify' && t.result.partialSpotify}
                                </>
                              ) : (
                                t.result.limit(r.playlist.count)
                              )}
                            </span>
                          )}
                          {!r.created && (
                            <span className={styles.resultNote}>
                              {sentName && sentName !== r.playlist.name ? t.result.renameIgnored : t.result.refreshed}
                            </span>
                          )}
                        </>
                      ) : (
                        <span className={styles.resultError}>{upperFirst(r.error || t.result.error)}</span>
                      )}
                      <span className={styles.resultUrl}>{r.url}</span>
                    </span>
                    {r.playlist && (
                      <button
                        type="button"
                        className={`btn btn--ghost btn--small ${styles.resultBtn}`}
                        onClick={() => onShow(r.playlist!.id)}
                        aria-label={t.result.showLabel(r.playlist.name)}
                      >
                        {t.result.show}
                      </button>
                    )}
                  </m.li>
                ))}
              </ul>
            </m.div>
          )}
        </AnimatePresence>

        <details className={styles.help}>
          <summary>{t.help.summary}</summary>
          <ul>
            {SOURCES.map((s) => (
              <li key={s}>
                <strong>{sourceName(lang, s)}</strong> — <code>{t.examples[s]}</code>
              </li>
            ))}
          </ul>
          <p>
            <strong>{t.help.youtube}</strong>
            {t.help.yt1}
            <code>watch?v=…&amp;list=…</code>
            {t.help.or}
            <code>youtu.be/…?list=…</code>
            {t.help.yt2}
            <code>list=…</code>
            {t.help.yt3}
            <code>list=RD…</code>
            {t.help.yt4}
          </p>
          <p>{t.help.https}</p>
          <p>{t.help.update}</p>
        </details>

        <QueueSaver queueLen={props.queueLen} hasCurrent={props.hasCurrent} denied={props.saveDenied} onSaved={onQueueSaved} />
      </div>
    </section>
  );
}

/** Saves the current track and the queue as a new playlist. */
function QueueSaver({
  queueLen,
  hasCurrent,
  denied,
  onSaved,
}: {
  queueLen: number;
  hasCurrent: boolean;
  denied: string | null;
  onSaved: () => void;
}) {
  const { toast } = useBot();
  const t = messages[useLang().lang].saver;
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const count = queueLen + (hasCurrent ? 1 : 0);

  // The field and the button stay focusable while sending and once the field is cleared (readOnly,
  // aria-disabled): disabled, they would send keyboard focus back to <body>.
  const ready = !busy && !denied && !!name.trim();

  async function save(e: FormEvent) {
    e.preventDefault();
    const n = name.trim();
    if (busy || denied || !n) return;
    setBusy(true);
    try {
      const r = await api.saveQueueAsPlaylist(n);
      toast(r.message || t.saved);
      setName('');
      onSaved();
    } catch (err) {
      toast(errorText(t.failed(n), err), true);
    } finally {
      setBusy(false);
    }
  }

  // Stays displayed while a name is being typed, even if the queue empties in the meantime.
  if (count === 0 && !name && !busy) return null;

  return (
    <form className={styles.queue} onSubmit={save}>
      <p className={styles.queueTitle}>
        <IconScroll /> {t.title}
      </p>
      <p className={styles.hint} id="file-aide">
        {denied ?? t.text(queueLen, hasCurrent)}
      </p>
      <div className={styles.queueRow}>
        <label className="visually-hidden" htmlFor="file-nom">
          {t.nameLabel}
        </label>
        <input
          id="file-nom"
          className="input"
          value={name}
          maxLength={100}
          onChange={(e) => setName(e.target.value)}
          placeholder={t.placeholder}
          aria-describedby="file-aide"
          readOnly={busy}
          disabled={!!denied}
          required
        />
        <button
          type="submit"
          className="btn"
          disabled={!!denied}
          title={denied ?? undefined}
          aria-disabled={!ready}
          onClick={(e) => {
            if (!ready) e.preventDefault();
          }}
        >
          {busy ? t.saving : t.save}
        </button>
      </div>
    </form>
  );
}
