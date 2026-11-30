// Import panel: one or more playlist links (YouTube, Spotify, Apple Music, SoundCloud).

import { AnimatePresence, motion as m } from 'framer-motion';

import { useEffect, useMemo, useRef, useState, type FormEvent, type RefObject } from 'react';

import { stepsEase } from '@/components/fx/PageTransition';
import { api } from '@/lib/api';
import { useBot, type MotionLevel } from '@/lib/bot';
import { plural } from '@/lib/format';
import { importLinkLimit, lockedLinksNote, MAX_LINKS, playlistEditReason } from '@/lib/perm';
import type { ImportResult, PlaylistSummary } from '@/lib/types';
import { IconCheck, IconChevron, IconClose, IconPlus, IconScroll, IconSync, IconWarn } from './Icons';
import styles from './ImportPanel.module.css';
import SourceCrest, { sourceClass, sourceLabel } from './SourceCrest';
import Tavern from './Tavern';
import { errorText, fmtTotal, linkKey, parseLinks, upperFirst, type LinkLine } from './util';

const SOURCES = [
  { id: 'youtube', example: 'youtube.com/playlist?list=…' },
  { id: 'spotify', example: 'open.spotify.com/playlist/… ou /album/…' },
  { id: 'apple', example: 'music.apple.com/…/playlist/… ou /album/…' },
  { id: 'soundcloud', example: 'soundcloud.com/artiste/sets/…' },
];

const WAIT_LINES = [
  'Le barde déroule les parchemins…',
  'Un messager file au galop vers {src}…',
  'Les titres tombent un à un dans le tonneau…',
  'Recopie des titres dans le registre de la taverne…',
  'La liste est longue, encore un instant…',
];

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
function chipLabel(l: LinkLine, existing: PlaylistSummary | undefined): string {
  if (!l.source) return 'Pas un lien';
  if (l.duplicate) return 'Doublon';
  const name = sourceLabel(l.source);
  if (existing) return `${name} · déjà importée`;
  if (l.videoInList) return `${name} · playlist entière`;
  if (l.source === 'youtube' && l.single) return `${name} · vidéo seule`;
  if (l.single) return `${name} · titre seul`;
  return name;
}

export default function ImportPanel(props: Props) {
  const { motion, inputRef, library, collapsible, open, onToggle, onImported, onShow, onQueueSaved, denied } = props;
  const { toast, state } = useBot();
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
  const lockReason = (p: PlaylistSummary | undefined) => (p && state ? playlistEditReason(state, p) : null);
  const locked = valid.map((l) => byKey.get(l.key)).filter((p): p is PlaylistSummary => !!lockReason(p));
  const allLocked = valid.length > 0 && locked.length === valid.length;
  const lockedNote = lockedLinksNote(locked);
  const single = valid.length === 1;
  const singleExisting = single ? byKey.get(valid[0].key) : undefined;
  const singleLocked = lockReason(singleExisting);
  const full = motion === 'full';
  const animate = motion !== 'off';
  const collapsed = collapsible && !open;

  // Short summary for screen readers (the list of badges is not read again on every keystroke).
  const summary = useMemo(() => {
    if (lines.length === 0) return '';
    const parts = [plural(valid.length, 'lien valide', 'liens valides')];
    if (existingCount) parts.push(`dont ${existingCount} déjà ${existingCount > 1 ? 'importés' : 'importé'}`);
    if (dups) parts.push(plural(dups, 'doublon', 'doublons'));
    if (invalid.length) parts.push(plural(invalid.length, 'ligne ignorée', 'lignes ignorées'));
    return parts.join(', ') + '.';
  }, [lines.length, valid.length, existingCount, dups, invalid.length]);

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
    setStatus(`Import de ${plural(urls.length, 'lien', 'liens')} en cours. Cela peut prendre jusqu'à une demi-minute.`);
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
      if (created) parts.push(plural(created, 'playlist importée', 'playlists importées'));
      if (updated) parts.push(plural(updated, 'mise à jour', 'mises à jour'));
      if (partial) parts.push(plural(partial, 'liste incomplète', 'listes incomplètes'));
      if (failed.length) parts.push(plural(failed.length, 'échec', 'échecs'));
      toast(upperFirst(parts.join(', ') || 'aucun lien importé') + '.', created + updated === 0);
      setStatus('');
      setTimeout(() => resultsRef.current?.focus({ preventScroll: false }), 50);
    } catch (err) {
      setError(errorText('Import', err));
      setStatus('');
      setTimeout(() => inputRef.current?.focus(), 50);
    } finally {
      setBusy(false);
    }
  }

  const srcNames = Array.from(new Set(pending.map((u) => sourceLabel(parseLinks(u)[0]?.source ?? 'autre'))));
  const waitLine = WAIT_LINES[Math.floor(elapsed / 4) % WAIT_LINES.length].replace('{src}', srcNames.join(', ') || 'les villages voisins');

  return (
    <section
      className={`card ${styles.panel} ${collapsed ? styles.isCollapsed : ''} ${animate ? '' : styles.still}`}
      aria-labelledby="import-titre"
    >
      <div className={styles.head}>
        <h2 className="card-title" id="import-titre">
          Importer
        </h2>
        {collapsible && (
          <button
            type="button"
            className={`btn ${open ? 'btn--ghost' : 'btn--primary'} ${styles.toggle}`}
            aria-expanded={open}
            aria-controls="import-corps"
            onClick={() => onToggle(!open)}
          >
            {open ? 'Replier' : busy ? 'Import en cours…' : 'Ajouter'}
            <IconChevron className={styles.chevron} />
          </button>
        )}
      </div>
      {collapsed && (
        <p className={styles.collapsedLead}>
          <span className={styles.miniCrests} aria-hidden="true">
            {SOURCES.map((s) => (
              <SourceCrest key={s.id} source={s.id} scale={1} />
            ))}
          </span>
          Playlists et albums YouTube, Spotify, Apple Music, SoundCloud.
        </p>
      )}

      <span className="visually-hidden" role="status">
        {status}
      </span>

      <div id="import-corps" className={styles.body} hidden={collapsed}>
        <p className={styles.lead}>
          Colle un ou plusieurs liens de playlists ou d&apos;albums&nbsp;: le barde en recopie les titres dans sa bibliothèque.
        </p>

        <ul className={styles.sources} aria-label="Sources acceptées">
          {SOURCES.map((s) => (
            <li key={s.id} className={`${styles.source} ${sourceClass(s.id)}`} title={s.example}>
              <SourceCrest source={s.id} />
              <span>{sourceLabel(s.id)}</span>
            </li>
          ))}
        </ul>

        <div className={styles.formWrap}>
          <form onSubmit={submit} className={styles.form} aria-busy={busy}>
            {denied && (
              <div className={`${styles.notice} ${styles.denied}`}>
                <IconWarn className={styles.noticeIcon} />
                <div className={styles.noticeBody}>
                  <p>{denied} L&apos;import de playlists est désactivé.</p>
                </div>
              </div>
            )}
            <fieldset disabled={busy || !!denied} className={styles.fieldset} title={denied ?? undefined}>
              <label className="field">
                <span>Liens (un par ligne)</span>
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
                  {lines.length === 0 ? `Jusqu’à ${maxLinks} liens à la fois.` : summary}
                </p>
              </div>

              {lines.length > 0 && (
                <ul className={styles.chips} aria-label="Liens reconnus">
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
                        <span>{chipLabel(l, existing)}</span>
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
                    <p>
                      {inList.length > 1
                        ? `${inList.length} liens YouTube ouvrent une vidéo dans une playlist : ce sont les playlists entières qui seront importées.`
                        : 'Ce lien YouTube ouvre une vidéo dans une playlist : c’est toute la playlist qui sera importée.'}
                    </p>
                    <p>Pour une seule vidéo, retire «&nbsp;list=…&nbsp;» du lien.</p>
                  </div>
                </div>
              )}

              {tooMany && (
                <p className={`error ${styles.note}`} role="alert">
                  {maxLinks} liens au maximum par import&nbsp;: retire-en {valid.length - maxLinks}.
                </p>
              )}
              {lockedNote && !single && <p className={styles.note}>{lockedNote.note}</p>}
              {invalid.length > 0 && !tooMany && (
                <p className={styles.note}>
                  {invalid.length > 1
                    ? `${invalid.length} lignes ne sont pas des liens reconnus : elles resteront dans la zone après l’import.`
                    : 'Une ligne n’est pas un lien reconnu : elle restera dans la zone après l’import.'}
                </p>
              )}

              <label className="field">
                <span>
                  Nom <span className={styles.optional}>(facultatif)</span>
                </span>
                <input
                  className="input"
                  value={single && !singleExisting ? name : ''}
                  onChange={(e) => setName(e.target.value)}
                  maxLength={100}
                  disabled={!single || !!singleExisting}
                  placeholder={single ? (singleExisting ? 'Nom actuel conservé' : 'Nom d’origine si vide') : 'Pour un seul lien'}
                  aria-describedby="import-nom-aide"
                />
              </label>
              <p id="import-nom-aide" className={styles.hint}>
                {singleExisting && singleLocked
                  ? `Déjà dans la bibliothèque (« ${singleExisting.name} ») : seuls les administrateurs du bot${
                      singleExisting.added_by ? ` et ${singleExisting.added_by.name}, qui l’a ajoutée,` : ''
                    } peuvent la mettre à jour.`
                  : singleExisting
                  ? `Déjà dans la bibliothèque (« ${singleExisting.name} ») : l’import met ses titres à jour, son nom ne change pas.`
                  : single
                    ? 'Laisse vide pour garder le nom de la playlist d’origine.'
                    : 'Avec plusieurs liens, chaque playlist garde son nom d’origine.'}
              </p>

              <button
                type="submit"
                className={`btn btn--primary ${styles.submit}`}
                disabled={busy || valid.length === 0 || tooMany || allLocked}
                title={(allLocked && (singleLocked ?? lockedNote?.title)) || undefined}
              >
                <IconPlus />
                {valid.length > 1 ? `Importer ${valid.length} playlists` : singleExisting ? 'Mettre à jour' : 'Importer'}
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
                aria-label="Import en cours"
                initial={animate ? { opacity: 0, y: 8 } : false}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: stepsEase(3) }}
              >
                <Tavern kind="tonneau" animated={full} className={styles.scene} />
                <p className={styles.waitTitle}>Import en cours</p>
                <p className={styles.waitLine} aria-hidden="true">
                  {waitLine}
                </p>
                <p className={styles.waitMeta} aria-hidden="true">
                  <span>{plural(pending.length, 'lien', 'liens')}</span>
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
                  Résultat
                </h3>
                <button type="button" className="btn btn--ghost btn--small" onClick={() => setResults(null)}>
                  <IconClose /> Fermer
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
                      <span className={styles.resultState}>{r.ok ? (r.created ? 'Créée' : 'Mise à jour') : 'Échec'}</span>
                      {r.playlist ? (
                        <>
                          <span className={styles.resultName}>{r.playlist.name}</span>
                          <span className={styles.resultMeta}>
                            {plural(r.playlist.count, 'titre', 'titres')}
                            {fmtTotal(r.playlist.duration) && ` · ${fmtTotal(r.playlist.duration)}`}
                          </span>
                          {r.truncated && (
                            <span className={styles.resultWarn}>
                              {r.partial ? (
                                <>
                                  Liste incomplète&nbsp;: seule une partie des titres a pu être lue.
                                  {r.playlist.source === 'spotify' &&
                                    ' Spotify n’a pas laissé lire la suite cette fois : réessaie plus tard avec le bouton de resynchronisation de sa carte.'}
                                </>
                              ) : (
                                <>
                                  Limite de {r.playlist.count}&nbsp;titres par playlist atteinte&nbsp;: la suite de la liste
                                  n’a pas été importée.
                                </>
                              )}
                            </span>
                          )}
                          {!r.created && (
                            <span className={styles.resultNote}>
                              {sentName && sentName !== r.playlist.name
                                ? 'Déjà importée : seuls les titres ont été mis à jour, le nom choisi n’a pas été appliqué (renomme-la depuis sa carte).'
                                : 'Déjà importée : ses titres ont été rafraîchis.'}
                            </span>
                          )}
                        </>
                      ) : (
                        <span className={styles.resultError}>{upperFirst(r.error || 'import impossible.')}</span>
                      )}
                      <span className={styles.resultUrl}>{r.url}</span>
                    </span>
                    {r.playlist && (
                      <button
                        type="button"
                        className={`btn btn--ghost btn--small ${styles.resultBtn}`}
                        onClick={() => onShow(r.playlist!.id)}
                        aria-label={`Voir « ${r.playlist.name} » dans la bibliothèque`}
                      >
                        Voir
                      </button>
                    )}
                  </m.li>
                ))}
              </ul>
            </m.div>
          )}
        </AnimatePresence>

        <details className={styles.help}>
          <summary>Quels liens sont acceptés&nbsp;?</summary>
          <ul>
            {SOURCES.map((s) => (
              <li key={s.id}>
                <strong>{sourceLabel(s.id)}</strong> — <code>{s.example}</code>
              </li>
            ))}
          </ul>
          <p>
            <strong>YouTube&nbsp;:</strong> un lien copié pendant l&apos;écoute (<code>watch?v=…&amp;list=…</code> ou{' '}
            <code>youtu.be/…?list=…</code>) importe toute la playlist. Pour une seule vidéo, prends son lien sans{' '}
            <code>list=…</code>. Les mix automatiques (<code>list=RD…</code>) n&apos;importent que la vidéo.
          </p>
          <p>
            Le «&nbsp;https://&nbsp;» peut être omis pour ces sites, et les balises [URL] copiées depuis TeamSpeak sont retirées.
          </p>
          <p>
            Un lien déjà importé met simplement sa playlist à jour (ses titres&nbsp;; son nom ne change pas), si tu l&apos;as
            ajoutée ou si tu es administrateur. Un lien vers un seul
            titre crée une playlist d&apos;un titre. Les playlists privées ne sont pas lisibles.
          </p>
        </details>

        <QueueSaver queueLen={props.queueLen} hasCurrent={props.hasCurrent} denied={props.saveDenied} onSaved={onQueueSaved} />
      </div>
    </section>
  );
}

/** Sentence describing what the bot saves (src/bot/dashboard.rs, SaveQueue: current track + queue). */
function queueText(queueLen: number, hasCurrent: boolean): string {
  const rest =
    queueLen === 0 ? '' : queueLen === 1 ? 'le titre de la file' : `les ${queueLen.toLocaleString('fr-FR')} titres de la file`;
  if (hasCurrent && rest) return `Enregistre le titre en cours et ${rest} comme nouvelle playlist.`;
  if (hasCurrent) return 'Enregistre le titre en cours comme nouvelle playlist.';
  if (rest) return `Enregistre ${rest} comme nouvelle playlist.`;
  return 'Rien ne joue et la file est vide pour l’instant.';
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
      toast(r.message || 'File enregistrée.');
      setName('');
      onSaved();
    } catch (err) {
      toast(errorText(`Enregistrement de « ${n} »`, err), true);
    } finally {
      setBusy(false);
    }
  }

  // Stays displayed while a name is being typed, even if the queue empties in the meantime.
  if (count === 0 && !name && !busy) return null;

  return (
    <form className={styles.queue} onSubmit={save}>
      <p className={styles.queueTitle}>
        <IconScroll /> Garder la file d&apos;attente
      </p>
      <p className={styles.hint} id="file-aide">
        {denied ?? queueText(queueLen, hasCurrent)}
      </p>
      <div className={styles.queueRow}>
        <label className="visually-hidden" htmlFor="file-nom">
          Nom de la nouvelle playlist
        </label>
        <input
          id="file-nom"
          className="input"
          value={name}
          maxLength={100}
          onChange={(e) => setName(e.target.value)}
          placeholder="Nom de la playlist"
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
          {busy ? 'Enregistrement…' : 'Enregistrer'}
        </button>
      </div>
    </form>
  );
}
