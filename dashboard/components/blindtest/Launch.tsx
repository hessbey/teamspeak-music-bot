// Game launch: playlists to draw from, number and length of rounds, lobby, game nickname. The
// last chosen settings are kept in the browser.
import Link from 'next/link';
import { useCallback, useEffect, useId, useMemo, useRef, useState, type FormEvent } from 'react';

import SourceCrest, { sourceName } from '@/components/playlists/SourceCrest';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { commonMessages, useLang, useT, type Lang } from '@/lib/i18n';
import type { PlaylistSummary } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';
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

/** The launch settings, labelled in the language. */
function fields(lang: Lang): { key: SettingKey; label: string; unit: string; help: (v: number) => string }[] {
  const t = messages[lang].launch;
  return [
    { key: 'rounds', label: t.rounds, unit: '', help: () => t.range(LIMITS.rounds.min, LIMITS.rounds.max) },
    { key: 'round_secs', label: t.roundSecs, unit: 's', help: () => t.rangeSecs(LIMITS.round_secs.min, LIMITS.round_secs.max) },
    { key: 'reveal_secs', label: t.revealSecs, unit: 's', help: () => t.rangeSecs(LIMITS.reveal_secs.min, LIMITS.reveal_secs.max) },
    {
      key: 'lobby_secs',
      label: t.lobbySecs,
      unit: 's',
      help: (v) => (v > 0 ? t.lobbyHelp(fmtSecs(lang, v), LIMITS.lobby_secs.max) : t.immediate),
    },
  ];
}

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
  const { lang } = useLang();
  const t = useT(messages).launch;
  const common = useT(commonMessages);
  // Fallback text of the library loader (stable callback): the language at the time of the failure.
  const langRef = useRef(lang);
  useEffect(() => {
    langRef.current = lang;
  }, [lang]);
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
      setLibError(e instanceof Error ? e.message : commonMessages[langRef.current].error);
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
  const reason = denied ?? (prefs.playlists.length === 0 ? t.pickOne : null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || reason) return;
    const problem = nameProblem(lang, name);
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
      toast(r.message ?? t.started);
      onStarted();
    } catch (err) {
      setError(err instanceof Error ? err.message : common.error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className={styles.launchGrid}>
      <section className={`card px-clous ${styles.launch}`} aria-labelledby={`${id}-t`}>
        <h2 className="card-title" id={`${id}-t`}>
          {t.title}
        </h2>
        <form onSubmit={submit} className={styles.launchForm} aria-busy={busy}>
          <fieldset className={styles.pickSet}>
            <legend className={styles.legend}>{t.legend}</legend>
            {libError ? (
              <p className="error" role="alert">
                {t.libFailed(libError)}{' '}
                <button type="button" className="link-btn" onClick={loadLibrary}>
                  {t.retry}
                </button>
              </p>
            ) : library === null ? (
              <p className="muted" aria-busy="true">
                {t.libLoading}
              </p>
            ) : nobody ? (
              <p className={styles.emptyLib}>
                {t.libEmpty}{' '}
                <Link href="/playlists">{t.toPlaylists}</Link>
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
                          {t.tracks(p.count)}
                          <span className="visually-hidden"> · {sourceName(lang, p.source)}</span>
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
                  t.noneChecked
                ) : (
                  <>
                    <strong>{t.kept(total)}</strong>
                    {t.inPlaylists(prefs.playlists.length)}
                    {full && t.maximum(MAX_PLAYLISTS)}
                    {t.dupes}
                  </>
                )}
              </p>
            )}
            {outdated.length > 0 && (
              <p className={styles.tip}>
                <span className="px-icon px-icon--etoile px-icon--s" aria-hidden="true" />{' '}
                {t.outdated(outdated.map((p) => t.quote(p.name)).join(', '), outdated.length)}
                <Link href="/playlists">{t.outdatedLink}</Link>
                {t.outdatedAfter}
              </p>
            )}
          </fieldset>

          <div className={styles.settings}>
            {fields(lang).map((f) => {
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
            <span>{t.nickname}</span>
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
              {busy ? t.starting : t.start}
            </button>
            {onBack && (
              <button type="button" className="btn btn--ghost" onClick={onBack}>
                {t.back}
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
          {t.rulesTitle}
        </h2>
        <ul className={styles.rulesList}>
          <li>{t.rule1}</li>
          <li>
            {t.rule2.before}
            <strong>{t.rule2.title}</strong>
            {t.rule2.middle}
            <strong>{t.rule2.artist}</strong>
            {t.rule2.after}
          </li>
          <li>{t.rule3}</li>
          <li>{t.rule4}</li>
          <li>{t.rule5}</li>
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
