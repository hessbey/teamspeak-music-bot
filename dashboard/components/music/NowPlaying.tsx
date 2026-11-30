// "En cours" card: pixel turntable (pixelated 3D), title, interpolated progress, player
// controls, repeat, volume and lyrics (karaoke when they are synced).
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';

import { safeHref } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { fmtDuration, plural } from '@/lib/format';
import { canSetVolume, disabledReason, seekReason } from '@/lib/perm';
import type { LoopMode, Snapshot } from '@/lib/types';
import { LYRICS_IN_GAME } from '@/components/access';
import { usePlayClock } from './clock';
import { ConfirmDialog } from './Dialog';
import { Icon, type IconName } from './icons';
import Lyrics, { type LyricsSeek } from './Lyrics';
import { useMotionPrefs } from './motion';
import styles from './NowPlaying.module.css';
import Platine from './Platine';
import Progress, { EmptyProgress } from './Progress';
import { splitTitle } from './title';
import Volume from './Volume';

const LOOPS: { mode: LoopMode; label: string; hint: string; icon: IconName }[] = [
  { mode: 'off', label: 'Aucune', hint: 'Pas de répétition', icon: 'sansBoucle' },
  { mode: 'track', label: 'Titre', hint: 'Répéter le titre en cours', icon: 'boucleUn' },
  { mode: 'queue', label: 'File', hint: "Répéter toute la file d'attente", icon: 'boucle' },
];

export default function NowPlaying({ state }: { state: Snapshot }) {
  const { act } = useBot();
  const { still, rich } = useMotionPrefs();
  const uid = useId();
  const lyricsId = `${uid}-paroles`;
  const [confirmStop, setConfirmStop] = useState(false);
  const [lyricsOpen, setLyricsOpen] = useState(false);
  const lyricsBtn = useRef<HTMLButtonElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  // The lyrics panel had focus when it disappeared along with the track.
  const lyricsFocusLost = useRef(false);
  const [busy, setBusy] = useState<string | null>(null);

  const cur = state.current;
  const playing = !!cur && !state.paused && state.connected;
  // Bot disconnected from the server: no more audio, the position is frozen as if paused. Same
  // while seeking within the track, until audio at the new position has arrived.
  const frozen = state.paused || !state.connected || !!state.seeking;
  const clock = usePlayClock(cur?.id ?? null, state.position, frozen, cur?.duration ?? null);

  // Repeat: immediate selection, then sent to the bot.
  const [loop, setLoop] = useState<LoopMode>(state.loop_mode);
  const loopPending = useRef(false);
  useEffect(() => {
    if (!loopPending.current) setLoop(state.loop_mode);
  }, [state.loop_mode]);

  // During a blind test, the bot refuses lyrics: the panel closes.
  const game = state.blindtest !== null;
  useEffect(() => {
    if (!cur || game) setLyricsOpen(false);
  }, [cur, game]);

  // No track any more: the lyrics panel (and its full-screen view) disappears, the "Paroles" button
  // is disabled. If focus was there, it moves to the card title rather than getting lost.
  useLayoutEffect(() => {
    if (!lyricsFocusLost.current) return;
    lyricsFocusLost.current = false;
    heading.current?.focus();
  });

  async function run(key: string, fn: () => Promise<unknown>) {
    setBusy(key);
    try {
      await fn();
    } finally {
      setBusy(null);
    }
  }

  // Permissions: the control stays visible, disabled, with the reason in a tooltip.
  const denied = disabledReason(state, 'control');
  const stopDenied = disabledReason(state, 'admin');
  const volumeDenied = canSetVolume(state) ? null : disabledReason(state, 'admin', { duringGame: true });

  // Go to a karaoke line: pause is kept (the bot seeks and waits for playback to resume).
  const seekDenied = seekReason(state);
  const seekGo = useCallback(
    (id: number, position: number) => act({ action: 'seek', id, position }, { quiet: true }),
    [act],
  );
  const seek = useMemo<LyricsSeek>(
    () => ({ denied: seekDenied, duration: cur?.duration ?? null, seeking: !!state.seeking, go: seekGo }),
    [seekDenied, cur?.duration, state.seeking, seekGo],
  );

  async function changeLoop(mode: LoopMode) {
    if (denied) return;
    setLoop(mode);
    loopPending.current = true;
    const ok = await act({ action: 'loop', mode }, { quiet: true });
    loopPending.current = false;
    if (!ok) setLoop(state.loop_mode);
  }

  // Game in progress: "Blind test — manche 3/10" is shown as one block (it is not "Artist - Title").
  const { artist, song } = game ? { artist: null, song: cur?.title ?? '' } : splitTitle(cur?.title ?? '');
  const href = safeHref(cur?.link);
  const status = !state.connected
    ? 'Hors ligne'
    : !cur
      ? 'Silence'
      : state.auto_paused
        ? 'Pause automatique'
        : state.paused
          ? 'En pause'
          : 'En lecture';
  const statusKind = !state.connected ? 'px-chip--danger' : playing ? 'px-chip--ok' : 'px-chip--muted';

  // "Ensuite": when repeating the track (or a queue reduced to the current track only), the
  // current track is what comes back.
  // During a game, the queue is set aside: nothing is announced.
  const repeatCurrent = !game && !!cur && (loop === 'track' || (loop === 'queue' && state.queue.length === 0));
  const next = game || state.queue_hidden ? undefined : repeatCurrent ? cur : state.queue[0];
  const showPlay = state.paused || !cur;
  // The track shown when the page loads arrives without animation; later ones, in steps.
  const titleKey = cur ? cur.id : 'rien';
  const firstTitle = useRef(titleKey);
  const titleEnter = rich && titleKey !== firstTitle.current;

  return (
    <section className={`card ${styles.card}`} aria-labelledby={`${uid}-titre`}>
      <div className={styles.grid}>
        <div className={styles.deck}>
          <Platine playing={playing} trackKey={cur ? String(cur.id) : null} />
        </div>

        <div className={styles.info}>
          <div className={styles.kickerRow}>
            <h2 ref={heading} id={`${uid}-titre`} className={`card-title ${styles.kicker}`} tabIndex={-1}>
              <span className={`${styles.eq} ${playing ? styles.eqOn : ''}`} aria-hidden="true">
                <i />
                <i />
                <i />
                <i />
              </span>
              En cours
            </h2>
            <span className={`px-chip ${statusKind} ${styles.status}`}>{status}</span>
          </div>

          <div className={styles.titleBox} aria-live="polite" aria-atomic="true">
            <div key={titleKey} className={`${styles.titleInner} ${titleEnter ? styles.enter : ''}`}>
              {cur ? (
                <>
                  {artist && <p className={styles.artist}>{artist}</p>}
                  <p className={styles.song} title={cur.title}>
                    {href ? (
                      <a href={href} target="_blank" rel="noopener noreferrer" className={styles.songLink}>
                        {song}
                        <span className="visually-hidden"> (ouvre un nouvel onglet)</span>
                      </a>
                    ) : (
                      song
                    )}
                  </p>
                  <p className={styles.requester}>
                    <Icon name="utilisateur" size="s" />
                    <span>
                      Demandé par <strong>{cur.requested_by}</strong>
                    </span>
                  </p>
                </>
              ) : (
                <>
                  <p className={styles.song}>La taverne est calme</p>
                  <p className={styles.requester}>Ajoute un titre pour lancer la musique.</p>
                </>
              )}
            </div>
          </div>

          {cur ? (
            <Progress clock={clock} duration={cur.duration} paused={frozen} smooth={!still} />
          ) : (
            <EmptyProgress />
          )}

          <div className={styles.controls}>
            <button
              type="button"
              className="btn btn--round"
              onClick={() => run('shuffle', () => act({ action: 'shuffle' }))}
              disabled={state.queue_len < 2 || busy === 'shuffle' || !!denied}
              aria-label="Mélanger la file d'attente"
              title={denied ?? "Mélanger la file d'attente"}
            >
              <Icon name="aleatoire" />
            </button>
            <button
              type="button"
              className="btn btn--round"
              onClick={() => setConfirmStop(true)}
              disabled={(!cur && state.queue_len === 0) || !!stopDenied}
              aria-label="Arrêter la lecture et vider la file"
              title={stopDenied ?? 'Arrêter'}
            >
              <Icon name="stop" />
            </button>
            <button
              type="button"
              className="btn btn--round btn--primary"
              onClick={() => run('play', () => act({ action: state.paused ? 'resume' : 'pause' }, { quiet: true }))}
              disabled={!cur || busy === 'play' || !!denied}
              aria-label={state.paused ? 'Reprendre la lecture' : 'Mettre en pause'}
              title={denied ?? (state.paused ? 'Reprendre' : 'Pause')}
            >
              <Icon name={showPlay ? 'lecture' : 'pause'} />
            </button>
            <button
              type="button"
              className="btn btn--round"
              onClick={() => run('skip', () => act({ action: 'skip' }))}
              disabled={!cur || busy === 'skip' || !!denied}
              aria-label="Titre suivant"
              title={denied ?? 'Suivant'}
            >
              <Icon name="suivant" />
            </button>
            <button
              type="button"
              ref={lyricsBtn}
              className={`btn ${styles.lyricsBtn} ${lyricsOpen ? styles.lyricsBtnOn : ''}`}
              onClick={() => setLyricsOpen((o) => !o)}
              disabled={!cur || game}
              title={game ? LYRICS_IN_GAME : undefined}
              aria-expanded={lyricsOpen}
              aria-controls={lyricsOpen ? lyricsId : undefined}
            >
              <Icon name="paroles" />
              Paroles
            </button>
          </div>

          <div className={styles.settings}>
            <div className={styles.loop} role="radiogroup" aria-labelledby={`${uid}-rep`}>
              <span id={`${uid}-rep`} className={styles.setLabel}>
                Répétition
              </span>
              <div className={styles.seg}>
                {LOOPS.map(({ mode, label, hint, icon }) => (
                  <label key={mode} className={`${styles.segItem} ${loop === mode ? styles.segOn : ''}`} title={denied ?? hint}>
                    <input
                      type="radio"
                      name={`${uid}-repetition`}
                      value={mode}
                      checked={loop === mode}
                      disabled={!!denied}
                      onChange={() => changeLoop(mode)}
                      className={styles.segInput}
                    />
                    <span className={styles.segText}>
                      <Icon name={icon} />
                      {label}
                    </span>
                  </label>
                ))}
              </div>
            </div>
            <Volume volume={state.volume} max={state.max_volume || 100} denied={volumeDenied} />
          </div>

          {next && (
            <p className={styles.nextUp}>
              <span className={styles.nextLabel}>Ensuite</span>
              <span className={styles.nextTitle} title={next.title}>
                {next.title}
              </span>
              {repeatCurrent && (
                <span className="px-chip px-chip--accent">
                  <Icon name="boucleUn" size="s" />
                  répété
                </span>
              )}
              {next.duration != null && <span className={styles.nextDur}>{fmtDuration(next.duration)}</span>}
            </p>
          )}
        </div>
      </div>

      {lyricsOpen && cur && !game && (
        <Lyrics
          trackId={cur.id}
          trackTitle={cur.title}
          id={lyricsId}
          clock={clock}
          paused={state.paused}
          seek={seek}
          onClose={() => {
            setLyricsOpen(false);
            // The close button disappears with the panel: focus returns to the "Paroles" button.
            lyricsBtn.current?.focus();
          }}
          onFocusLost={() => {
            lyricsFocusLost.current = true;
          }}
        />
      )}

      <ConfirmDialog
        open={confirmStop}
        title="Arrêter la musique ?"
        message={
          <p>
            La lecture s&apos;arrête
            {state.queue_len > 0 ? (
              <> et la file d&apos;attente ({plural(state.queue_len, 'titre', 'titres')}) est vidée</>
            ) : null}
            .
          </p>
        }
        confirmLabel="Arrêter"
        danger
        onConfirm={() => act({ action: 'stop' })}
        onClose={() => setConfirmStop(false)}
      />
    </section>
  );
}
