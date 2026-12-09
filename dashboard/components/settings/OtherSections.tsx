// Sections independent of the main form: password, seasonal decorations, animations, danger zone.
import dynamic from 'next/dynamic';
import { Component, useRef, useState, type FormEvent, type ReactNode } from 'react';

import { passwordChangeReserved } from '@/components/access';
import { useWebgl } from '@/components/three/webgl';
import { api } from '@/lib/api';
import { useBot, type MotionLevel } from '@/lib/bot';
import { commonMessages, useLang, useT } from '@/lib/i18n';
import type { ConfigView, Me, StatsView } from '@/lib/types';
import { Field, Note, Toggle, Toggles } from './fields';
import { ChopeImage, Ico, IconCheck, IconEye, IconFlame, IconLock, IconWarn, type IconName } from './icons';
import { messages } from './messages';
import { richMessages } from './rich.messages';
import Section from './Section';
import st from './Settings.module.css';

// ---------- Dashboard password ----------

/** `allowed`: signed in with the administrator password. Otherwise the section is shown but
 *  disabled (the bot refuses the change from a TeamSpeak session). */
export function PasswordSection({ cfg, allowed }: { cfg: ConfigView; allowed: boolean }) {
  const { initialPassword, setInitialPassword } = useBot();
  const { lang } = useLang();
  const t = useT(messages).password;
  const rich = useT(richMessages);
  const common = useT(commonMessages);
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [tried, setTried] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState('');
  const len = [...next].length;

  const errCurrent = tried && !current ? t.errCurrent : '';
  const errNext = len > 256 ? t.errTooLong : tried && len === 0 ? t.errNew : '';
  const errConfirm = (tried || confirm.length >= len) && confirm && confirm !== next ? t.errMismatch : tried && !confirm ? t.errConfirm : '';

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!allowed) return;
    setTried(true);
    setDone('');
    if (!current || len === 0 || len > 256 || confirm !== next) return;
    setBusy(true);
    setError('');
    try {
      const r = await api.changePassword(current, next);
      // Message shown inside the section (no floating notification over the save bar).
      setDone(r.message || t.changed);
      setInitialPassword(false);
      setCurrent('');
      setNext('');
      setConfirm('');
      setTried(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : common.error);
    } finally {
      setBusy(false);
    }
  }

  if (cfg.dashboard.password_locked) {
    return (
      <Section id="securite" title={t.title} intro={t.introLocked}>
        <Note icon={<IconLock />}>
          <p>{rich.passwordLocked}</p>
          <p>{t.restart}</p>
        </Note>
      </Section>
    );
  }

  const stillInitial = allowed && initialPassword && !done;
  return (
    <Section id="securite" title={t.title} intro={t.intro}>
      {stillInitial && (
        <Note tone="warn" icon={<IconWarn />}>
          <p>{rich.initialPassword}</p>
        </Note>
      )}
      <span className="visually-hidden" role="status">
        {done}
      </span>
      {done && (
        <Note tone="ok" icon={<IconCheck />}>
          <p>{done}</p>
        </Note>
      )}
      {!allowed && (
        <Note icon={<IconLock />}>
          <p>{passwordChangeReserved(lang)}</p>
        </Note>
      )}
      <form className={st.pwForm} onSubmit={submit} noValidate aria-label={t.form}>
        <fieldset className={st.pwFieldset} disabled={!allowed}>
          {/* Account name for password managers: stored data, the same in every language. */}
          <input type="text" name="username" autoComplete="username" value="tableau-de-bord" readOnly hidden />
          <div className={st.pwGrid}>
            <Field label={t.current} state={{ error: errCurrent }}>
              {(a) => (
                <input
                  {...a}
                  className="input"
                  type={show ? 'text' : 'password'}
                  autoComplete="current-password"
                  value={current}
                  onChange={(e) => setCurrent(e.target.value)}
                />
              )}
            </Field>
            <Field label={t.next} state={{ error: errNext }}>
              {(a) => (
                <input
                  {...a}
                  className="input"
                  type={show ? 'text' : 'password'}
                  autoComplete="new-password"
                  value={next}
                  onChange={(e) => setNext(e.target.value)}
                />
              )}
            </Field>
            <Field label={t.confirm} state={{ error: errConfirm }}>
              {(a) => (
                <input
                  {...a}
                  className="input"
                  type={show ? 'text' : 'password'}
                  autoComplete="new-password"
                  value={confirm}
                  onChange={(e) => setConfirm(e.target.value)}
                />
              )}
            </Field>
          </div>
          <p className="small muted">{t.otherDevices}</p>
          {error && (
            <p className={`error ${st.formError}`} role="alert">
              <IconWarn /> {error}
            </p>
          )}
          <div className={st.pwActions}>
            <button type="button" className="btn btn--ghost btn--small" aria-pressed={show} onClick={() => setShow((v) => !v)}>
              <IconEye off={show} /> {show ? t.hide : t.show}
            </button>
            <button type="submit" className="btn btn--primary" disabled={busy}>
              {busy ? t.changing : t.change}
            </button>
          </div>
        </fieldset>
      </form>
    </Section>
  );
}

// ---------- Seasonal decorations ----------

/**
 * Christmas theme, the same for everyone: saved by the bot on click (no "Save" button),
 * it applies right away to every open page. Can be changed with the password sign-in and by
 * listed administrators; others see the switch greyed out, with the reason.
 */
export function SaisonSection({ me }: { me: Me }) {
  const { state, act } = useBot();
  const t = useT(messages).season;
  // Requested value, shown right away while waiting for the bot state to confirm it.
  const [wanted, setWanted] = useState<boolean | null>(null);
  const on = wanted ?? !!state?.noel;
  const allowed = me.can.settings;
  const reason = allowed ? null : me.admins_open ? t.reservedOpen : t.reserved;

  async function change(v: boolean) {
    if (!allowed || wanted !== null) return;
    setWanted(v);
    await act({ action: 'theme', noel: v });
    setWanted(null);
  }

  return (
    <Section id="saison" intro={t.intro}>
      <Toggles>
        <Toggle
          label={t.christmas}
          hint={t.christmasHint}
          checked={on}
          onChange={change}
          disabled={!allowed}
          inert={reason}
        />
      </Toggles>
    </Section>
  );
}

// ---------- Animations ----------

const MotionPreview = dynamic(() => import('./MotionPreview'), {
  ssr: false,
  loading: () => <ChopeImage className={st.stageStill} />,
});

/** If 3D rendering fails (module not loaded, scene error), the static image replaces the preview
 *  instead of bringing down the whole Settings page. WebGL missing or context lost: see MotionSection. */
class PreviewFallback extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    /* The static image is enough. */
  }
  render() {
    return this.state.failed ? <ChopeImage className={st.stageStill} /> : this.props.children;
  }
}

/** Animation levels, in the order shown (texts: messages.ts, `motion.levels`). */
const MOTIONS: { value: MotionLevel; icon: IconName }[] = [
  { value: 'full', icon: 'etoile' },
  { value: 'reduced', icon: 'etoile-creuse' },
  { value: 'off', icon: 'rond' },
];

export function MotionSection() {
  const { motion, setMotion } = useBot();
  const t = useT(messages).motion;
  const rich = useT(richMessages);
  const current = t.levels[motion] ?? t.levels.full;
  // Without WebGL, or if the browser takes away the preview's context, the static image replaces it.
  const webgl = useWebgl(motion !== 'off');
  const [lost, setLost] = useState(false);

  return (
    <Section id="animations" intro={t.intro}>
      <div className={st.motionWrap}>
        <div className={st.stageWrap}>
          <div className={st.stage} aria-hidden="true">
            {motion === 'off' || webgl !== true || lost ? (
              <ChopeImage className={st.stageStill} />
            ) : (
              <PreviewFallback>
                <MotionPreview lively={motion === 'full'} onFail={() => setLost(true)} />
              </PreviewFallback>
            )}
          </div>
          <p className={st.stageCaption}>
            <span className={st.stageTag}>{t.preview}</span>
            <span>{current.preview}</span>
          </p>
        </div>
        <div className={st.motionSide}>
          <fieldset className={st.motionSet}>
            <legend className="visually-hidden">{t.legend}</legend>
            {MOTIONS.map((m) => (
              <label key={m.value} className={`${st.motionCard} ${motion === m.value ? st.motionOn : ''}`}>
                <input
                  type="radio"
                  name="tsmb-animations"
                  value={m.value}
                  checked={motion === m.value}
                  onChange={() => setMotion(m.value)}
                  className={st.motionInput}
                />
                <span className={st.radioDot} aria-hidden="true" />
                <span className={st.motionText}>
                  <span className={st.motionTitle}>
                    {t.levels[m.value].title}
                    {m.value === 'full' && <span className={st.motionDefault}>{t.default}</span>}
                  </span>
                  <span className={st.motionDesc}>{t.levels[m.value].desc}</span>
                </span>
                <Ico name={m.icon} />
              </label>
            ))}
          </fieldset>
          <p className={st.motionNote}>
            {rich.motionNote(
              <span className={st.inlineIcon}>
                <Ico name="etoile" />
              </span>,
            )}
          </p>
        </div>
      </div>
    </Section>
  );
}

// ---------- Danger zone ----------

/** `onReset`: called once the statistics are reset. */
export function DangerZone({ onReset }: { onReset?: () => void }) {
  const t = useT(messages).danger;
  const rich = useT(richMessages);
  const common = useT(commonMessages);
  /** Word to type to confirm, in the viewer's language. */
  const WORD = t.word;
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const [text, setText] = useState('');
  const [done, setDone] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [stats, setStats] = useState<StatsView | null>(null);
  const [statsError, setStatsError] = useState(false);

  function open() {
    setText('');
    setError('');
    setDone('');
    setStats(null);
    setStatsError(false);
    dialog.current?.showModal();
    api
      .stats(3650)
      .then(setStats)
      .catch(() => setStatsError(true));
  }

  async function confirm(e: FormEvent) {
    e.preventDefault();
    if (text.trim().toUpperCase() !== WORD) return;
    setBusy(true);
    setError('');
    try {
      const r = await api.resetStats();
      setDone(r.message || t.done);
      onReset?.();
      dialog.current?.close();
      opener.current?.focus();
    } catch (err) {
      setError(err instanceof Error ? err.message : common.error);
    } finally {
      setBusy(false);
    }
  }

  const plays = stats?.all_time.plays ?? 0;
  return (
    <Section id="danger" tone="danger" intro={t.intro}>
      <div className={st.dangerRow}>
        <div className={st.dangerText}>
          <h3 className={st.dangerTitle}>{t.title}</h3>
          <p>{t.text}</p>
        </div>
        <button type="button" ref={opener} className={`btn btn--danger ${st.dangerBtn}`} onClick={open}>
          <IconFlame /> {t.button}
        </button>
      </div>
      <span className="visually-hidden" role="status">
        {done}
      </span>
      {done && (
        <Note tone="ok" icon={<IconCheck />}>
          <p>{done}</p>
        </Note>
      )}

      <dialog ref={dialog} className={st.dialog} aria-labelledby="raz-titre" aria-describedby="raz-texte">
        <form className={st.dialogBody} onSubmit={confirm} noValidate>
          <span className={st.dialogSeal} aria-hidden="true">
            <Ico name="flamme" size="l" />
          </span>
          <h2 id="raz-titre" className={st.dialogTitle}>
            {t.dialogTitle}
          </h2>
          <div id="raz-texte" className={st.dialogText}>
            <p>
              {statsError ? t.countFailed : !stats ? t.counting : plays === 0 ? t.none : rich.erasePlays(plays, stats.first_play)}
            </p>
            <p className="small muted">{rich.backup}</p>
          </div>
          <label className="field">
            <span>
              {t.confirm}
              <strong className={st.word}>{WORD}</strong>
            </span>
            <input
              className="input"
              value={text}
              onChange={(e) => setText(e.target.value)}
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
            />
          </label>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          <div className={st.dialogActions}>
            <button type="button" className="btn btn--ghost" onClick={() => dialog.current?.close()}>
              {t.cancel}
            </button>
            <button type="submit" className="btn btn--primary" disabled={busy || text.trim().toUpperCase() !== WORD}>
              {busy ? t.erasing : t.eraseAll}
            </button>
          </div>
        </form>
      </dialog>
    </Section>
  );
}
