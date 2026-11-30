// Game launch: playlists to draw from, number and length of rounds, lobby, game nickname. The
// last chosen settings are kept in the browser.
import Link from 'next/link';
import { useCallback, useEffect, useId, useMemo, useState, type FormEvent } from 'react';

import SourceCrest, { sourceLabel } from '@/components/playlists/SourceCrest';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { plural } from '@/lib/format';
import type { PlaylistSummary } from '@/lib/types';
import styles from './BlindTest.module.css';
import {
  LIMITS,
  MAX_PLAYLISTS,
  NAME_MAX,
  clampSetting,
  fmtSecs,
  nameProblem,
  needsMetaUpdate,
  readPrefs,
  selectedCount,
  startBody,
  type LaunchPrefs,
  type SettingKey,
} from './model';

const PREFS_KEY = 'tsmb-blind-launch';

function loadPrefs(): LaunchPrefs {
  try {
    return readPrefs(localStorage.getItem(PREFS_KEY));
  } catch {
    return readPrefs(null);
  }
}

function savePrefs(p: LaunchPrefs) {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(p));
  } catch {
    /* storage unavailable */
  }
}

const FIELDS: { key: SettingKey; label: string; unit: string; help: (v: number) => string }[] = [
  { key: 'rounds', label: 'Manches', unit: '', help: () => `${LIMITS.rounds.min}\u00a0à\u00a0${LIMITS.rounds.max}` },
  { key: 'round_secs', label: 'Durée d’une manche', unit: 's', help: () => `${LIMITS.round_secs.min}\u00a0à\u00a0${LIMITS.round_secs.max}\u00a0s` },
  { key: 'reveal_secs', label: 'Révélation', unit: 's', help: () => `${LIMITS.reveal_secs.min}\u00a0à\u00a0${LIMITS.reveal_secs.max}\u00a0s` },
  {
    key: 'lobby_secs',
    label: 'Salle d’attente',
    unit: 's',
    help: (v) => (v > 0 ? `${fmtSecs(v)} pour rejoindre (0\u00a0à\u00a0${LIMITS.lobby_secs.max}\u00a0s)` : 'Départ immédiat'),
  },
];

interface Props {
  suggestedName: string;
  /** Why I cannot launch (outside the channel…), null if I can. */
  denied: string | null;
  onStarted: () => void;
  /** Back to the previous game's results. */
  onBack?: () => void;
}

export default function Launch({ suggestedName, denied, onStarted, onBack }: Props) {
  const { toast } = useBot();
  const id = useId();
  const [library, setLibrary] = useState<PlaylistSummary[] | null>(null);
  const [libError, setLibError] = useState<string | null>(null);
  const [prefs, setPrefs] = useState<LaunchPrefs>(() => readPrefs(null));
  // Values being typed (a field can be empty while typing).
  const [raw, setRaw] = useState<Record<SettingKey, string>>(() => rawOf(readPrefs(null)));
  const [name, setName] = useState(suggestedName);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadLibrary = useCallback(async () => {
    setLibError(null);
    try {
      const list = await api.playlists();
      setLibrary(list);
      // Saved playlists that no longer exist are dropped.
      setPrefs((p) => ({ ...p, playlists: p.playlists.filter((x) => list.some((l) => l.id === x)) }));
    } catch (e) {
      setLibError(e instanceof Error ? e.message : 'Erreur');
    }
  }, []);

  useEffect(() => {
    const p = loadPrefs();
    setPrefs(p);
    setRaw(rawOf(p));
    loadLibrary();
  }, [loadLibrary]);

  // The suggested nickname arrives with the bot's first view.
  useEffect(() => {
    setName((n) => n || suggestedName);
  }, [suggestedName]);

  const total = useMemo(() => (library ? selectedCount(library, prefs.playlists) : 0), [library, prefs.playlists]);
  const outdated = useMemo(() => (library ? needsMetaUpdate(library, prefs.playlists) : []), [library, prefs.playlists]);
  const full = prefs.playlists.length >= MAX_PLAYLISTS;

  function toggle(pid: string, on: boolean) {
    setPrefs((p) => {
      const ids = on ? [...p.playlists, pid].slice(0, MAX_PLAYLISTS) : p.playlists.filter((x) => x !== pid);
      return { ...p, playlists: ids };
    });
  }

  function commit(key: SettingKey) {
    const v = clampSetting(key, raw[key]);
    setPrefs((p) => ({ ...p, [key]: v }));
    setRaw((r) => ({ ...r, [key]: String(v) }));
  }

  const nobody = library !== null && library.length === 0;
  const reason = denied ?? (prefs.playlists.length === 0 ? 'Coche au moins une playlist.' : null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || reason) return;
    const problem = nameProblem(name);
    if (problem) {
      setError(problem);
      return;
    }
    const next: LaunchPrefs = { ...prefs };
    (Object.keys(LIMITS) as SettingKey[]).forEach((k) => (next[k] = clampSetting(k, raw[k])));
    setPrefs(next);
    setRaw(rawOf(next));
    savePrefs(next);
    setBusy(true);
    setError(null);
    try {
      const r = await api.blindStart(startBody(next, name));
      toast(r.message ?? 'Blind test lancé.');
      onStarted();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className={styles.launchGrid}>
      <section className={`card px-clous ${styles.launch}`} aria-labelledby={`${id}-t`}>
        <h2 className="card-title" id={`${id}-t`}>
          Lancer une partie
        </h2>
        <form onSubmit={submit} className={styles.launchForm} aria-busy={busy}>
          <fieldset className={styles.pickSet}>
            <legend className={styles.legend}>Playlists tirées au sort</legend>
            {libError ? (
              <p className="error" role="alert">
                Impossible de lire les playlists : {libError}{' '}
                <button type="button" className="link-btn" onClick={loadLibrary}>
                  Réessayer
                </button>
              </p>
            ) : library === null ? (
              <p className="muted" aria-busy="true">
                Lecture de la bibliothèque…
              </p>
            ) : nobody ? (
              <p className={styles.emptyLib}>
                La bibliothèque est vide : importe d’abord une playlist (YouTube, Spotify, Apple Music…).{' '}
                <Link href="/playlists">Aller aux playlists</Link>
              </p>
            ) : (
              <ul className={styles.pickList}>
                {library.map((p) => {
                  const on = prefs.playlists.includes(p.id);
                  return (
                    <li key={p.id}>
                      <label className={`${styles.pick} ${on ? styles.pickOn : ''}`}>
                        <input
                          type="checkbox"
                          className="px-check"
                          checked={on}
                          disabled={!on && full}
                          onChange={(e) => toggle(p.id, e.target.checked)}
                        />
                        <SourceCrest source={p.source} scale={1} className={styles.pickCrest} />
                        <span className={styles.pickName} title={p.name}>
                          {p.name}
                        </span>
                        <span className={styles.pickCount}>
                          {plural(p.count, 'titre', 'titres')}
                          <span className="visually-hidden"> · {sourceLabel(p.source)}</span>
                        </span>
                      </label>
                    </li>
                  );
                })}
              </ul>
            )}
            {library && library.length > 0 && (
              <p className={styles.pickTotal} aria-live="polite">
                {prefs.playlists.length === 0 ? (
                  'Aucune playlist cochée.'
                ) : (
                  <>
                    <strong>{plural(total, 'titre retenu', 'titres retenus')}</strong> dans {plural(prefs.playlists.length, 'playlist', 'playlists')}
                    {full && <> (maximum {MAX_PLAYLISTS})</>} ; les doublons sont retirés au tirage.
                  </>
                )}
              </p>
            )}
            {outdated.length > 0 && (
              <p className={styles.tip}>
                <span className="px-icon px-icon--etoile px-icon--s" aria-hidden="true" />{' '}
                {outdated.length === 1 ? `« ${outdated[0].name} » : importée` : `${outdated.map((p) => `« ${p.name} »`).join(', ')} : importées`}{' '}
                avant la version 1.8 : « Mettre à jour » dans <Link href="/playlists">Playlists</Link> améliore les réponses.
              </p>
            )}
          </fieldset>

          <div className={styles.settings}>
            {FIELDS.map((f) => {
              const l = LIMITS[f.key];
              return (
                <label key={f.key} className={`field ${styles.setting}`}>
                  <span>{f.label}</span>
                  <span className={styles.numWrap}>
                    <input
                      className={`input ${styles.numInput}`}
                      type="number"
                      inputMode="numeric"
                      min={l.min}
                      max={l.max}
                      step={1}
                      value={raw[f.key]}
                      onChange={(e) => setRaw((r) => ({ ...r, [f.key]: e.target.value }))}
                      onBlur={() => commit(f.key)}
                      aria-describedby={`${id}-${f.key}`}
                    />
                    {f.unit && <span className={styles.unit}>{f.unit}</span>}
                  </span>
                  <span id={`${id}-${f.key}`} className={styles.settingHelp}>
                    {f.help(clampSetting(f.key, raw[f.key]))}
                  </span>
                </label>
              );
            })}
          </div>

          <label className={`field ${styles.nameField}`}>
            <span>Ton pseudo de jeu</span>
            <input
              className="input"
              type="text"
              value={name}
              maxLength={NAME_MAX * 2}
              autoComplete="off"
              spellCheck={false}
              onChange={(e) => setName(e.target.value)}
              required
            />
          </label>

          <div className={styles.launchActions}>
            <button type="submit" className="btn btn--primary" disabled={busy || !!reason} title={reason ?? undefined}>
              <span className="px-icon px-icon--lecture" aria-hidden="true" />
              {busy ? 'Lancement…' : 'Lancer le blind test'}
            </button>
            {onBack && (
              <button type="button" className="btn btn--ghost" onClick={onBack}>
                Revoir le résultat
              </button>
            )}
            {reason && !error && <p className={styles.formHint}>{reason}</p>}
          </div>
          {error && (
            <p className={`error ${styles.formError}`} role="alert">
              {error}
            </p>
          )}
        </form>
      </section>

      <section className={`card card--parchemin ${styles.rules}`} aria-labelledby={`${id}-r`}>
        <h2 className="card-title" id={`${id}-r`}>
          Règles du jeu
        </h2>
        <ul className={styles.rulesList}>
          <li>Le bot joue un extrait dans son canal TeamSpeak ; la musique en cours reprendra après la partie.</li>
          <li>
            Tape le <strong>titre</strong>, l’<strong>artiste</strong>, ou les deux dans le même champ. Les featurings rapportent
            aussi des points.
          </li>
          <li>Le nom complet de l’artiste est exigé : « Pharrell Williams », pas « Pharrell ».</li>
          <li>Plus tu réponds vite, plus tu marques ; le premier à trouver gagne un bonus qui grandit avec le nombre de joueurs.</li>
          <li>Pour jouer, il faut être dans le canal du bot. Les parties jouées seul ne comptent pas au tableau d’honneur.</li>
        </ul>
      </section>
    </div>
  );
}

function rawOf(p: LaunchPrefs): Record<SettingKey, string> {
  return {
    rounds: String(p.rounds),
    round_secs: String(p.round_secs),
    reveal_secs: String(p.reveal_secs),
    lobby_secs: String(p.lobby_secs),
  };
}
