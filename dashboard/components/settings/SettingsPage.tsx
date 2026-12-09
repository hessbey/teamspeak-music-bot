// Settings page: loads the configuration, manages the draft, saving and navigation.
import { useRouter } from 'next/router';
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';

import { keepSelfError, settingsNotice } from '@/components/access';
import Identity from '@/components/Identity';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { commonMessages, fmtDate, useLang, useT } from '@/lib/i18n';
import type { ConfigView, Me } from '@/lib/types';
import { AccessSection, AudioSection, ChatSection, IdleSection, ServerSection, SourcesSection, SpotifySection, type FormApi } from './ConfigSections';
import { applyDraft, clearDraft, draftOffer, saveDraft, type DraftOffer } from './draftStore';
import { Ico, IconUndo } from './icons';
import { messages } from './messages';
import {
  changedFields,
  ENV_VAR,
  fromConfig,
  SECTIONS,
  toEdit,
  validate,
  type Draft,
  type FieldKey,
  type SectionId,
  type SectionKey,
} from './model';
import { MembersSection } from './MembersSection';
import { DangerZone, MotionSection, PasswordSection, SaisonSection } from './OtherSections';
import SaveBar from './SaveBar';
import st from './Settings.module.css';
import Toc from './Toc';

const FORM_ID = 'reglages-formulaire';

export default function SettingsPage() {
  const { state } = useBot();
  // The bot's settings (server address, administrators…) can only be read with the password and
  // by listed administrators: for other sessions, no request is made, only their identity and
  // the (local) animation preference remain.
  if (!state) return null;
  if (!state.me.can.settings) return <ReservedSettings me={state.me} />;
  return <FullSettings me={state.me} />;
}

/** "Your connection" card: role, permissions and TeamSpeak identifier to copy. */
function IdentityCard({ me }: { me: Me }) {
  const t = useT(messages).page;
  return (
    <section className={`card ${st.identity}`} aria-labelledby="ta-connexion">
      <h2 id="ta-connexion" className={st.identityTitle}>
        {t.identity(me.kind === 'teamspeak' ? me.name : null)}
      </h2>
      <Identity me={me} />
    </section>
  );
}

/** Settings page without access to the bot's settings: explanation, identity and Animations section. */
function ReservedSettings({ me }: { me: Me }) {
  const { lang } = useLang();
  const t = useT(messages).page;
  const notice = settingsNotice(lang, me);
  return (
    <div className={st.root}>
      <div className={`page-head ${st.pageHead}`}>
        <div>
          <h1 className="page-title">{t.title}</h1>
          <p className="page-sub">{t.subReserved}</p>
        </div>
      </div>
      <div className={st.reserved}>
        <div className={`card ${st.reservedCard}`} role="note">
          <span className={st.reservedIcon} aria-hidden="true">
            <Ico name="cadenas" size="l" />
          </span>
          <div>
            <h2 className={st.reservedTitle}>{t.botSettings}</h2>
            {notice && (
              <>
                <p>{notice.text}</p>
                <p className="muted">{notice.detail}</p>
              </>
            )}
          </div>
        </div>
        <IdentityCard me={me} />
        <SaisonSection me={me} />
        <MotionSection />
      </div>
    </div>
  );
}

function FullSettings({ me }: { me: Me }) {
  const { motion, refresh } = useBot();
  const { lang } = useLang();
  const all = useT(messages);
  const t = all.page;
  const common = useT(commonMessages);
  const router = useRouter();
  const [cfg, setCfg] = useState<ConfigView | null>(null);
  const [base, setBase] = useState<Draft | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [serverError, setServerError] = useState<string | null>(null);
  const [active, setActive] = useState<SectionId>('serveur');
  const [offer, setOffer] = useState<DraftOffer | null>(null);
  // Statistics reset from the danger zone: the members section reads its lists again.
  const [statsVersion, setStatsVersion] = useState(0);

  const apply = useCallback((c: ConfigView) => {
    const d = fromConfig(c);
    setCfg(c);
    setBase(d);
    setDraft(d);
    return d;
  }, []);

  // Generic error text, read when a load fails: changing the language must not reload the
  // configuration (it would drop the draft).
  const errorText = useRef(common.error);
  errorText.current = common.error;

  const load = useCallback(async () => {
    setLoadError(null);
    try {
      const c = await api.config();
      const d = apply(c);
      // Changes left pending (sign-out, expired session, reload): offer to restore them.
      setOffer(draftOffer(d, c));
    } catch (e) {
      setLoadError(e instanceof Error ? e.message : errorText.current);
    }
  }, [apply]);

  useEffect(() => {
    load();
  }, [load]);

  const changed = useMemo(() => (draft && base ? changedFields(draft, base) : new Set<FieldKey>()), [draft, base]);
  const errors = useMemo(() => {
    const e = draft && cfg ? validate(lang, draft, cfg) : new Map<FieldKey, string>();
    // A field set by the environment cannot be edited here: it must not block saving.
    cfg?.locked.forEach((k) => e.delete(k));
    // An administrator signed in through TeamSpeak cannot remove themselves from the list (the bot refuses too).
    const self = draft ? keepSelfError(lang, draft.bot.admins, me) : null;
    if (self && !e.has('bot.admins')) e.set('bot.admins', self);
    return e;
  }, [draft, cfg, me, lang]);
  const dirty = changed.size > 0;

  const update = useCallback(<K extends SectionKey>(section: K, patch: Partial<Draft[K]>) => {
    setSaved(null);
    setServerError(null);
    setDraft((d) => (d ? { ...d, [section]: { ...d[section], ...patch } } : d));
  }, []);

  // Draft kept in the tab as long as there are changes left (except while a restore is being offered).
  useEffect(() => {
    if (!draft || offer) return;
    if (changed.size) saveDraft(draft, changed);
    else clearDraft();
  }, [draft, changed, offer]);

  const f: FormApi | null = useMemo(() => {
    if (!cfg || !draft) return null;
    return {
      cfg,
      d: draft,
      update,
      fs: (key: FieldKey) => ({
        modified: changed.has(key),
        error: errors.get(key),
        lockedBy: cfg.locked.includes(key) ? (ENV_VAR[key] ?? all.fields.envVar) : null,
      }),
      count: (section: SectionKey) => [...changed].filter((k) => k.startsWith(`${section}.`)).length,
    };
  }, [cfg, draft, update, changed, errors, all]);

  const [counts, errCounts] = useMemo(() => {
    const c: Partial<Record<SectionId, number>> = {};
    const e: Partial<Record<SectionId, number>> = {};
    for (const s of SECTIONS) {
      if (!s.draft) continue;
      c[s.id] = [...changed].filter((k) => k.startsWith(`${s.draft}.`)).length;
      e[s.id] = [...errors.keys()].filter((k) => k.startsWith(`${s.draft}.`)).length;
    }
    return [c, e];
  }, [changed, errors]);

  // ---------- Saving ----------

  const showErrors = useCallback(() => {
    const el = document.querySelector<HTMLElement>(`#${FORM_ID} [aria-invalid="true"]`);
    if (!el) return;
    el.scrollIntoView({ block: 'center', behavior: smooth(motion) ? 'smooth' : 'auto' });
    el.focus({ preventScroll: true });
  }, [motion]);

  async function submit(e?: FormEvent) {
    e?.preventDefault();
    if (!draft || saving) return;
    if (errors.size > 0) {
      showErrors();
      return;
    }
    if (!dirty) return;
    // The form is disabled while saving: focus will then go back to the current field (or to the
    // last modified field if "Save" was clicked, since that button disappears).
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const refocus = () =>
      requestAnimationFrame(() => {
        if (document.activeElement && document.activeElement !== document.body) return;
        const target = [before, lastField.current].find((el) => el?.isConnected && !el.matches(':disabled'));
        target?.focus({ preventScroll: true });
      });
    setSaving(true);
    setServerError(null);
    let message: string;
    try {
      const r = await api.saveConfig(toEdit(draft));
      message = r.message || t.saved;
    } catch (err) {
      setServerError(err instanceof Error ? err.message : common.error);
      setSaving(false);
      refocus();
      return;
    }
    try {
      apply(await api.config());
      setSaved(message);
    } catch {
      setServerError(t.savedNoReload);
    }
    setSaving(false);
    refocus();
    refresh();
  }

  const lastField = useRef<HTMLElement | null>(null);
  const submitRef = useRef(submit);
  submitRef.current = submit;

  function cancel() {
    if (base) setDraft(base);
    setServerError(null);
  }

  useEffect(() => {
    if (!saved) return;
    const t = setTimeout(() => setSaved(null), 2600);
    return () => clearTimeout(t);
  }, [saved]);

  // Ctrl+S / Cmd+S: save the settings, unless a dialog is open or focus is in another form
  // (password, reset): nothing is sent then.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.key.toLowerCase() !== 's') return;
      e.preventDefault();
      if (document.querySelector('dialog[open]')) return;
      const form = document.activeElement?.closest('form');
      if (form && form.id !== FORM_ID) return;
      submitRef.current();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // ---------- Safeguard: leaving with unsaved changes ----------

  const dirtyRef = useRef(false);
  dirtyRef.current = dirty;
  // Texts of the leave confirmation, read when asked (the effect below does not restart when the
  // language changes).
  const leaveText = useRef(t);
  leaveText.current = t;
  useEffect(() => {
    let confirmed = false;
    const ask = () => {
      if (confirmed || !dirtyRef.current) return true;
      confirmed = window.confirm(leaveText.current.leave);
      // Leaving accepted: the changes are discarded for good.
      if (confirmed) clearDraft();
      return confirmed;
    };

    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      if (!dirtyRef.current) return;
      e.preventDefault();
      e.returnValue = '';
    };
    // Internal links (menu, banners): ask before next/link starts the navigation.
    const onClick = (e: MouseEvent) => {
      if (!dirtyRef.current || confirmed || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      if (!a || a.target === '_blank' || a.origin !== window.location.origin) return;
      if (a.pathname === window.location.pathname) return;
      if (!ask()) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    // Programmatic navigation (router.push…): the only way to cancel is to throw an error.
    const onRouteStart = (url: string) => {
      if (url.split(/[?#]/)[0] === router.pathname) return;
      if (!ask()) {
        router.events.emit('routeChangeError');
        throw leaveText.current.navCancelled;
      }
    };
    const state = typeof window !== 'undefined' ? window.history.state : null;
    // Browser "back" button.
    router.beforePopState(({ as }) => {
      if (as.split(/[?#]/)[0] === router.pathname || ask()) return true;
      window.history.pushState(state, '', router.asPath);
      return false;
    });
    window.addEventListener('beforeunload', onBeforeUnload);
    window.addEventListener('click', onClick, true);
    router.events.on('routeChangeStart', onRouteStart);
    return () => {
      window.removeEventListener('beforeunload', onBeforeUnload);
      window.removeEventListener('click', onClick, true);
      router.events.off('routeChangeStart', onRouteStart);
      router.beforePopState(() => true);
    };
  }, [router]);

  // ---------- Table of contents: active section and anchors ----------

  useEffect(() => {
    if (!cfg) return;
    let raf = 0;
    const narrow = window.matchMedia('(max-width: 1023px)');
    const measure = () => {
      raf = 0;
      // A section becomes current a third of the way down the visible area: below the tab strip
      // stuck at the top on a phone (it hides the start of the page), the whole window otherwise.
      let top = 0;
      if (narrow.matches) {
        for (const bar of document.querySelectorAll<HTMLElement>('[data-sticky-overlay="top"]')) top = Math.max(top, bar.getBoundingClientRect().bottom);
      }
      const line = top + (window.innerHeight - top) * 0.32;
      let current: SectionId = SECTIONS[0].id;
      for (const s of SECTIONS) {
        const el = document.getElementById(s.id);
        if (el && el.getBoundingClientRect().top <= line) current = s.id;
      }
      if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 4) current = SECTIONS[SECTIONS.length - 1].id;
      setActive(current);
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(measure);
    };
    measure();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
      if (raf) cancelAnimationFrame(raf);
    };
  }, [cfg]);

  // Arriving on /settings#securite: the section only exists once the configuration is loaded.
  const loaded = !!cfg;
  useEffect(() => {
    if (!loaded) return;
    const id = window.location.hash.slice(1);
    const el = id && SECTIONS.some((s) => s.id === id) ? document.getElementById(id) : null;
    if (el) requestAnimationFrame(() => scrollToSection(el, false));
  }, [loaded]);

  const goTo = useCallback(
    (id: SectionId) => {
      const el = document.getElementById(id);
      if (!el) return;
      scrollToSection(el, smooth(motion));
      window.history.replaceState(window.history.state, '', `#${id}`);
      el.querySelector<HTMLElement>('h2')?.focus({ preventScroll: true });
      setActive(id);
    },
    [motion],
  );

  // ---------- Rendering ----------

  const barVisible = dirty || saving || !!saved || !!serverError;
  const restoreOffer = () => {
    if (!offer || !draft || !cfg) return;
    setDraft(applyDraft(draft, offer.stored, cfg));
    setSaved(null);
    setOffer(null);
  };
  const dropOffer = () => {
    clearDraft();
    setOffer(null);
  };
  return (
    <div className={st.root}>
      <div className={`page-head ${st.pageHead}`}>
        <div>
          <h1 className="page-title">{t.title}</h1>
          <p className="page-sub">{t.subFull}</p>
        </div>
      </div>

      {loadError ? (
        <div className={`card ${st.loadError}`} role="alert">
          <span className={st.loadErrorIcon} aria-hidden="true">
            <Ico name="attention" size="l" />
          </span>
          <div>
            <h2 className={st.loadErrorTitle}>{t.loadError}</h2>
            <p className="muted">{loadError}</p>
          </div>
          <button type="button" className="btn" onClick={load}>
            {t.retry}
          </button>
        </div>
      ) : !f || !cfg ? (
        <Skeleton />
      ) : (
        <div className={st.layout}>
          {/* Strip stuck below the header on a phone: keyboard focus does not stop underneath it. */}
          <aside className={st.side} data-sticky-overlay="top">
            <Toc active={active} counts={counts} errors={errCounts} onGo={goTo} total={changed.size} />
          </aside>
          <div className={st.main}>
            {offer && (
              <div className={st.restore} role="region" aria-label={t.restore.region}>
                <span className={st.restoreIcon} aria-hidden="true">
                  <IconUndo />
                </span>
                <div className={st.restoreText}>
                  <strong>{t.restore.found(offer.count)}</strong>{' '}
                  <span className="muted">
                    {t.restore.left(offer.count, fmtDate(lang, offer.stored.at / 1000, { hour: '2-digit', minute: '2-digit' }))}
                  </span>
                </div>
                <div className={st.restoreActions}>
                  <button type="button" className="btn btn--small btn--ghost" onClick={dropOffer}>
                    {t.restore.ignore}
                  </button>
                  <button type="button" className="btn btn--small btn--primary" onClick={restoreOffer}>
                    {t.restore.resume}
                  </button>
                </div>
              </div>
            )}
            <IdentityCard me={me} />
            <form
              id={FORM_ID}
              className={st.form}
              onSubmit={submit}
              onFocus={(e) => {
                if (e.target.matches('input, textarea, select')) lastField.current = e.target;
              }}
              noValidate
              aria-label={t.botSettings}
            >
              {/* Disabled while saving: nothing typed would be lost on reload. */}
              <fieldset className={st.fieldset} disabled={saving} aria-busy={saving || undefined}>
                <ServerSection f={f} />
                <ChatSection f={f} />
                <AudioSection f={f} />
                <IdleSection f={f} />
                <SourcesSection f={f} />
                <SpotifySection f={f} />
                <AccessSection f={f} />
              </fieldset>
            </form>
            <PasswordSection cfg={cfg} allowed={me.role === 'owner'} />
            <SaisonSection me={me} />
            <MotionSection />
            <MembersSection version={statsVersion} />
            <DangerZone onReset={() => setStatsVersion((v) => v + 1)} />
            <SaveBar
              visible={barVisible}
              changes={changed.size}
              errors={errors.size}
              saving={saving}
              saved={saved}
              serverError={serverError}
              formId={FORM_ID}
              onCancel={cancel}
              onShowErrors={showErrors}
            />
          </div>
        </div>
      )}
    </div>
  );
}

/** Scrolls to a section, based on its position in the layout (sections are still offset by
 *  their entrance animation right after loading). */
function scrollToSection(el: HTMLElement, smoothly: boolean) {
  let y = 0;
  for (let n: HTMLElement | null = el; n; n = n.offsetParent as HTMLElement | null) y += n.offsetTop;
  const margin = Number.parseFloat(getComputedStyle(el).scrollMarginTop) || 0;
  window.scrollTo({ top: Math.max(0, y - margin), behavior: smoothly ? 'smooth' : 'auto' });
}

/** Smooth scrolling only with full animations (the dashboard setting). */
function smooth(motion: string): boolean {
  return motion === 'full';
}

function Skeleton() {
  const t = useT(messages).page;
  return (
    <div className={st.layout} aria-busy="true" aria-label={t.loading}>
      <aside className={st.side}>
        <div className={`${st.toc} ${st.skeletonToc}`}>
          {SECTIONS.map((s) => (
            <span key={s.id} className={st.skLine} />
          ))}
        </div>
      </aside>
      <div className={st.main}>
        {[0, 1, 2].map((i) => (
          <div key={i} className={`card ${st.skCard}`}>
            <span className={st.skHead} />
            <span className={st.skLine} />
            <span className={st.skLine} />
            <span className={`${st.skLine} ${st.skShort}`} />
          </div>
        ))}
        <p className="visually-hidden">{t.loading}…</p>
      </div>
    </div>
  );
}
