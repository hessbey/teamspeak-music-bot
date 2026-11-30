// Sections independent of the main form: password, seasonal decorations, animations, danger zone.
import dynamic from 'next/dynamic';
import { Component, useRef, useState, type FormEvent, type ReactNode } from 'react';

import { PASSWORD_CHANGE_RESERVED } from '@/components/access';
import { useWebgl } from '@/components/three/webgl';
import { api } from '@/lib/api';
import { useBot, type MotionLevel } from '@/lib/bot';
import { fmtDate, plural } from '@/lib/format';
import type { ConfigView, Me, StatsView } from '@/lib/types';
import { Field, Note, Toggle, Toggles } from './fields';
import { ChopeImage, Ico, IconCheck, IconEye, IconFlame, IconLock, IconWarn, type IconName } from './icons';
import Section from './Section';
import st from './Settings.module.css';

// ---------- Dashboard password ----------

/** `allowed`: signed in with the administrator password. Otherwise the section is shown but
 *  disabled (the bot refuses the change from a TeamSpeak session). */
export function PasswordSection({ cfg, allowed }: { cfg: ConfigView; allowed: boolean }) {
  const { initialPassword, setInitialPassword } = useBot();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [tried, setTried] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState('');
  const len = [...next].length;

  const errCurrent = tried && !current ? 'Indique le mot de passe actuel.' : '';
  const errNext =
    len > 256
      ? 'Trop long (256 caractères au plus).'
      : tried && len === 0
        ? 'Choisis un nouveau mot de passe.'
        : '';
  const errConfirm = (tried || confirm.length >= len) && confirm && confirm !== next ? 'Les deux saisies ne correspondent pas.' : tried && !confirm ? 'Confirme le nouveau mot de passe.' : '';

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
      setDone(r.message || 'Mot de passe modifié.');
      setInitialPassword(false);
      setCurrent('');
      setNext('');
      setConfirm('');
      setTried(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    } finally {
      setBusy(false);
    }
  }

  if (cfg.dashboard.password_locked) {
    return (
      <Section id="securite" title="Mot de passe du tableau de bord" intro="Le mot de passe demandé pour ouvrir ce tableau de bord.">
        <Note icon={<IconLock />}>
          <p>
            Le mot de passe est imposé par <code>config.toml</code> (<code>dashboard.password</code>) ou par la variable
            d’environnement <code>DASHBOARD_PASSWORD</code> : il ne peut pas être changé d’ici.
          </p>
          <p>Modifie-le à cet endroit, puis redémarre le bot.</p>
        </Note>
      </Section>
    );
  }

  const stillInitial = allowed && initialPassword && !done;
  return (
    <Section id="securite" title="Mot de passe du tableau de bord" intro="Le mot de passe demandé pour ouvrir ce tableau de bord, sur tous tes appareils.">
      {stillInitial && (
        <Note tone="warn" icon={<IconWarn />}>
          <p>
            Tu utilises encore le <strong>mot de passe initial</strong> généré au premier lancement. Choisis le tien.
          </p>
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
          <p>{PASSWORD_CHANGE_RESERVED}</p>
        </Note>
      )}
      <form className={st.pwForm} onSubmit={submit} noValidate aria-label="Changer le mot de passe du tableau de bord">
        <fieldset className={st.pwFieldset} disabled={!allowed}>
          <input type="text" name="username" autoComplete="username" value="tableau-de-bord" readOnly hidden />
          <div className={st.pwGrid}>
            <Field label="Mot de passe actuel" state={{ error: errCurrent }}>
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
            <Field label="Nouveau mot de passe" state={{ error: errNext }}>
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
            <Field label="Confirmation" state={{ error: errConfirm }}>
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
          <p className="small muted">Les autres appareils connectés devront se reconnecter.</p>
          {error && (
            <p className={`error ${st.formError}`} role="alert">
              <IconWarn /> {error}
            </p>
          )}
          <div className={st.pwActions}>
            <button type="button" className="btn btn--ghost btn--small" aria-pressed={show} onClick={() => setShow((v) => !v)}>
              <IconEye off={show} /> {show ? 'Masquer les saisies' : 'Afficher les saisies'}
            </button>
            <button type="submit" className="btn btn--primary" disabled={busy}>
              {busy ? 'Changement…' : 'Changer le mot de passe'}
            </button>
          </div>
        </fieldset>
      </form>
    </Section>
  );
}

// ---------- Seasonal decorations ----------

/**
 * Christmas theme, the same for everyone: saved by the bot on click (no "Enregistrer" button),
 * it applies right away to every open page. Can be changed with the password sign-in and by
 * listed administrators; others see the switch greyed out, with the reason.
 */
export function SaisonSection({ me }: { me: Me }) {
  const { state, act } = useBot();
  // Requested value, shown right away while waiting for the bot state to confirm it.
  const [wanted, setWanted] = useState<boolean | null>(null);
  const on = wanted ?? !!state?.noel;
  const allowed = me.can.settings;
  const reason = allowed
    ? null
    : me.admins_open
      ? 'Réservé à la connexion par mot de passe administrateur et aux administrateurs listés dans Réglages › Chat et commandes.'
      : 'Réservé aux administrateurs du bot.';

  async function change(v: boolean) {
    if (!allowed || wanted !== null) return;
    setWanted(v);
    await act({ action: 'theme', noel: v });
    setWanted(null);
  }

  return (
    <Section id="saison" intro="Une touche de fête sur le tableau de bord, la même pour tout le monde. Le changement est immédiat.">
      <Toggles>
        <Toggle
          label="Thème de Noël"
          hint="Neige qui tombe, guirlande lumineuse, houx et couleurs de fête, pour tout le monde, page de connexion comprise."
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

const MOTIONS: { value: MotionLevel; icon: IconName; title: string; desc: string; preview: string }[] = [
  {
    value: 'full',
    icon: 'etoile',
    title: 'Complètes',
    desc: 'Décor en 3D pixelisée, transitions et petits effets en marches.',
    preview: 'la chope tourne, sautille et mousse.',
  },
  {
    value: 'reduced',
    icon: 'etoile-creuse',
    title: 'Réduites',
    desc: '3D allégée et mouvements discrets : plus doux pour les yeux et la batterie.',
    preview: 'la chope tourne lentement, sans plus.',
  },
  {
    value: 'off',
    icon: 'rond',
    title: 'Désactivées',
    desc: 'Aucune 3D ni effet animé : le plus sobre et le plus léger.',
    preview: 'une simple image fixe, sans 3D.',
  },
];

export function MotionSection() {
  const { motion, setMotion } = useBot();
  const current = MOTIONS.find((m) => m.value === motion) ?? MOTIONS[0];
  // Without WebGL, or if the browser takes away the preview's context, the static image replaces it.
  const webgl = useWebgl(motion !== 'off');
  const [lost, setLost] = useState(false);

  return (
    <Section id="animations" intro="Tout est activé de base : décor en 3D pixelisée, transitions et petits effets. Le changement est immédiat.">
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
            <span className={st.stageTag}>Aperçu</span>
            <span>{current.preview.charAt(0).toUpperCase() + current.preview.slice(1)}</span>
          </p>
        </div>
        <div className={st.motionSide}>
          <fieldset className={st.motionSet}>
            <legend className="visually-hidden">Niveau d’animations</legend>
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
                    {m.title}
                    {m.value === 'full' && <span className={st.motionDefault}>(de base)</span>}
                  </span>
                  <span className={st.motionDesc}>{m.desc}</span>
                </span>
                <Ico name={m.icon} />
              </label>
            ))}
          </fieldset>
          <p className={st.motionNote}>
            C’est ici, ou avec le bouton{' '}
            <span className={st.inlineIcon}>
              <Ico name="etoile" />
            </span>{' '}
            de l’en-tête, que tu peux les <strong>réduire</strong> ou les <strong>couper</strong>. Ce choix est propre à ce
            navigateur ; le réglage « réduire les animations » de ton appareil n’est pas pris en compte.
          </p>
        </div>
      </div>
    </Section>
  );
}

// ---------- Danger zone ----------

const WORD = 'EFFACER';

export function DangerZone() {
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
      setDone(r.message || 'Statistiques remises à zéro.');
      dialog.current?.close();
      opener.current?.focus();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Erreur');
    } finally {
      setBusy(false);
    }
  }

  const plays = stats?.all_time.plays ?? 0;
  return (
    <Section id="danger" tone="danger" intro="Actions sans retour possible : avance avec prudence.">
      <div className={st.dangerRow}>
        <div className={st.dangerText}>
          <h3 className={st.dangerTitle}>Remettre les statistiques à zéro</h3>
          <p>
            Efface tout l’historique d’écoute : titres les plus joués, auditeurs, sources et graphiques. Les playlists et les
            réglages ne sont pas touchés.
          </p>
        </div>
        <button type="button" ref={opener} className={`btn btn--danger ${st.dangerBtn}`} onClick={open}>
          <IconFlame /> Remettre à zéro…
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
            Effacer toutes les statistiques ?
          </h2>
          <div id="raz-texte" className={st.dialogText}>
            <p>
              {statsError
                ? 'Impossible de compter les écoutes enregistrées.'
                : !stats
                  ? 'Comptage des écoutes enregistrées…'
                  : plays === 0
                    ? 'Aucune écoute n’est enregistrée pour l’instant.'
                    : `${plural(plays, 'écoute enregistrée', 'écoutes enregistrées')}${stats.first_play ? ` depuis le ${fmtDate(stats.first_play)}` : ''} ${plays > 1 ? 'seront effacées' : 'sera effacée'}.`}
            </p>
            <p className="small muted">
              Une copie de secours (<code className={st.inlineCode}>history.jsonl.bak</code>) reste dans le dossier{' '}
              <code className={st.inlineCode}>data/</code> du bot jusqu’à la remise à zéro suivante.
            </p>
          </div>
          <label className="field">
            <span>
              Pour confirmer, écris <strong className={st.word}>{WORD}</strong>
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
              Annuler
            </button>
            <button type="submit" className="btn btn--primary" disabled={busy || text.trim().toUpperCase() !== WORD}>
              {busy ? 'Effacement…' : 'Tout effacer'}
            </button>
          </div>
        </form>
      </dialog>
    </Section>
  );
}
