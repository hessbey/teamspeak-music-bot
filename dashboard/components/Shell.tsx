import dynamic from 'next/dynamic';
import Link from 'next/link';
import { useRouter } from 'next/router';
import { useCallback, useEffect, useId, useRef, useState, type ReactNode, type RefObject } from 'react';

import { useBot, type MotionLevel } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';
import { LangSwitch, useLang, useT } from '@/lib/i18n';
import type { Me } from '@/lib/types';
import { displayName, gameNotice, meLabel, roleBadge } from './access';
import AccessBanner from './AccessBanner';
import Identity from './Identity';
import Neige from './fx/Neige';
import PageTransition from './fx/PageTransition';
import Login from './Login';
import { messages } from './Shell.messages';
import { useFocusClearOfBars } from './ShellFocus';
import styles from './Shell.module.css';

// The 3D scene only exists in the browser (WebGL).
const Scene = dynamic(() => import('./three/Scene'), { ssr: false });

type NavKey = keyof (typeof messages)['en']['nav'];

// Pixel icons: .px-icon--* classes from styles/globals.css. `short`: label on small screens.
const NAV: { href: string; label: NavKey; icon: string; short?: NavKey }[] = [
  { href: '/', label: 'music', icon: 'note' },
  { href: '/video', label: 'video', icon: 'video' },
  { href: '/playlists', label: 'playlists', icon: 'liste' },
  { href: '/blindtest', label: 'blindtest', icon: 'enigme' },
  { href: '/stats', label: 'stats', icon: 'trophee', short: 'statsShort' },
  { href: '/settings', label: 'settings', icon: 'engrenage' },
];

const MOTION_NEXT: Record<MotionLevel, MotionLevel> = { full: 'reduced', reduced: 'off', off: 'full' };
/** Filled star (✦), hollow star (✧), circle (○). */
const MOTION_ICON: Record<MotionLevel, string> = { full: 'etoile', reduced: 'etoile-creuse', off: 'rond' };

/** Pages that act on the music: there the access banner reminds the person to join the bot's channel. */
const CHANNEL_PAGES = ['/', '/video', '/playlists', '/blindtest'];
/** Game page: the "Blind test in progress" banner is pointless there. */
const GAME_PAGE = '/blindtest';

export default function Shell({ children }: { children: ReactNode }) {
  const { auth, state, offline, logout, motion, setMotion, initialPassword, noel } = useBot();
  const { lang, ready } = useLang();
  const t = useT(messages);
  const router = useRouter();
  const headerRef = useRef<HTMLElement>(null);

  // Actual height of the sticky header (it changes with the width, the zoom and the bot name),
  // published in --header-h for everything that must sit or stop below it.
  const signedIn = auth === 'in';
  useEffect(() => {
    const header = headerRef.current;
    if (!signedIn || !header) return;
    const root = document.documentElement;
    const ro = new ResizeObserver(() => root.style.setProperty('--header-h', `${Math.ceil(header.getBoundingClientRect().height)}px`));
    ro.observe(header, { box: 'border-box' });
    return () => {
      ro.disconnect();
      root.style.removeProperty('--header-h');
    };
  }, [signedIn]);
  useFocusClearOfBars(signedIn);

  const playing = !!state?.current && !state.paused;

  // Popover of the signed-in person's badge, closed when the page changes.
  const [meOpen, setMeOpen] = useState(false);
  const meButton = useRef<HTMLButtonElement>(null);
  const mePanelId = useId();
  const closeMe = useCallback(() => setMeOpen(false), []);
  useEffect(() => {
    setMeOpen(false);
  }, [router.pathname]);

  if (!signedIn) {
    return (
      <>
        <Scene variant="login" motion={motion} playing={false} paused={false} trackKey={null} noel={noel} />
        {noel && <Neige motion={motion} />}
        {auth === 'checking' ? (
          <div className={styles.loading} aria-busy="true">
            <span className={styles.loadingCrest} aria-hidden="true" />
            {/* Text only once the language is known (no flash of another language). */}
            {ready && (
              <span>
                {t.loading}
                <span className="px-anim-clignote">…</span>
              </span>
            )}
          </div>
        ) : (
          <>
            <Login />
            <LangSwitch className={styles.langCorner} />
          </>
        )}
        <Toasts />
      </>
    );
  }

  return (
    <>
      <Scene
        variant="app"
        motion={motion}
        playing={playing}
        paused={!!state?.paused}
        trackKey={state?.current ? String(state.current.id) : null}
        noel={noel}
      />
      {/* Christmas theme: snow in front of the landscape, behind the pages. */}
      {noel && <Neige motion={motion} />}
      <header ref={headerRef} className={styles.header} data-sticky-overlay="top">
        <Link href="/" className={styles.brand} aria-label={t.home}>
          <span className={`${styles.crest} ${playing ? 'px-anim-sautille' : ''}`} aria-hidden="true" />
          <span className={styles.brandName}>{state?.bot_name || DEFAULT_BOT_NAME}</span>
        </Link>
        <nav className={styles.nav} aria-label={t.sections}>
          {NAV.map((n) => {
            const active = router.pathname === n.href;
            return (
              <Link key={n.href} href={n.href} className={`${styles.navLink} ${active ? styles.active : ''}`} aria-current={active ? 'page' : undefined}>
                <span aria-hidden="true" className={`px-icon px-icon--${n.icon}`} />
                {n.short ? (
                  <>
                    <span className={styles.navFull}>{t.nav[n.label]}</span>
                    <span className={styles.navShort} aria-hidden="true">
                      {t.nav[n.short]}
                    </span>
                  </>
                ) : (
                  <span>{t.nav[n.label]}</span>
                )}
              </Link>
            );
          })}
        </nav>
        <div className={styles.tools}>
          <span className={styles.status} title={state?.connected ? state.server_name : t.botNotConnected}>
            <span className={`${styles.lamp} ${state?.connected ? styles.on : styles.off}`} aria-hidden="true" />
            <span className={styles.statusText}>{state?.connected ? state.server_name || t.connected : t.disconnected}</span>
          </span>
          {state && <MePill me={state.me} open={meOpen} panelId={mePanelId} onToggle={() => setMeOpen((v) => !v)} buttonRef={meButton} />}
          <button
            type="button"
            className="btn btn--ghost btn--small btn--icon"
            onClick={() => setMotion(MOTION_NEXT[motion])}
            title={t.motion[motion]}
            aria-label={t.motion[motion]}
          >
            <span aria-hidden="true" className={`px-icon px-icon--${MOTION_ICON[motion]}`} />
          </button>
          <LangSwitch />
          <button type="button" className="btn btn--ghost btn--small" onClick={logout}>
            <span aria-hidden="true" className="px-icon px-icon--porte" />
            <span className={styles.logoutText}>{t.logout}</span>
          </button>
        </div>
      </header>
      {state && meOpen && <MePanel me={state.me} id={mePanelId} onClose={closeMe} buttonRef={meButton} />}

      <div className={styles.banners}>
        {offline && (
          <div className="banner" role="alert">
            {t.botNotResponding(offline)}
          </div>
        )}
        {state && <AccessBanner state={state} channelPage={CHANNEL_PAGES.includes(router.pathname)} />}
        {state && router.pathname !== GAME_PAGE && gameNotice(lang, state.blindtest) && (
          <div className="banner">
            {gameNotice(lang, state.blindtest)}
            <Link href={GAME_PAGE}>{t.joinGame}</Link>
          </div>
        )}
        {initialPassword && (
          <div className="banner">
            {t.initialPassword}
            <Link href="/settings#securite">{t.changeIt}</Link>
          </div>
        )}
        {state && !state.configured && (
          <div className="banner">
            {t.notConfigured}
            <Link href="/settings#serveur">{t.configureIt}</Link>
          </div>
        )}
        {state?.youtube_blocked && <div className="banner">{t.youtubeBlocked}</div>}
        {state?.auto_paused && <div className="banner">{t.autoPaused}</div>}
      </div>

      <main className="page">
        <PageTransition routeKey={router.pathname}>{children}</PageTransition>
      </main>
      <footer className={styles.footer}>
        <span className={`px-herbe ${styles.ground}`} aria-hidden="true" />
        <a className={styles.version} href="https://github.com/hessbey/teamspeak-music-bot" target="_blank" rel="noopener noreferrer" title={t.projectLink}>
          TeamSpeak Music Bot {state?.version}
          <span className="visually-hidden"> {t.projectLink}</span>
        </a>
      </footer>
      <Toasts />
    </>
  );
}

/** Badge of the signed-in person: TeamSpeak nickname (or "Administrator") and role. On a
 *  phone, the icon only; the name stays in the tooltip and for screen readers. A click opens
 *  the `MePanel` popover (role, permissions, TeamSpeak identifier to copy). */
function MePill({ me, open, panelId, onToggle, buttonRef }: { me: Me; open: boolean; panelId: string; onToggle: () => void; buttonRef: RefObject<HTMLButtonElement | null> }) {
  const { lang } = useLang();
  const badge = roleBadge(lang, me);
  const label = meLabel(lang, me);
  return (
    <button
      ref={buttonRef}
      type="button"
      className={`${styles.me} ${open ? styles.meOpen : ''}`}
      title={label}
      aria-expanded={open}
      aria-controls={open ? panelId : undefined}
      onClick={onToggle}
    >
      <span aria-hidden="true" className="px-icon px-icon--utilisateur" />
      <span className="visually-hidden">{label}</span>
      <span className={styles.meText} aria-hidden="true">
        <span className={styles.meName}>{displayName(lang, me)}</span>
        <span className={`px-chip px-chip--${badge.tone} ${styles.meRole}`}>{badge.label}</span>
      </span>
    </button>
  );
}

/** Badge popover, placed right after the header (outside its beam colours): closes with
 *  Escape, a click or focus elsewhere, or when the page changes. */
function MePanel({ me, id, onClose, buttonRef }: { me: Me; id: string; onClose: () => void; buttonRef: RefObject<HTMLButtonElement | null> }) {
  const { lang } = useLang();
  const t = useT(messages);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    panel.current?.focus({ preventScroll: true });
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      onClose();
      buttonRef.current?.focus({ preventScroll: true });
    };
    const outside = (t: EventTarget | null) => t instanceof Node && !panel.current?.contains(t) && !buttonRef.current?.contains(t);
    const onPointer = (e: PointerEvent) => {
      if (outside(e.target)) onClose();
    };
    const onFocus = (e: FocusEvent) => {
      if (outside(e.target)) onClose();
    };
    document.addEventListener('keydown', onKey);
    document.addEventListener('pointerdown', onPointer);
    document.addEventListener('focusin', onFocus);
    return () => {
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('pointerdown', onPointer);
      document.removeEventListener('focusin', onFocus);
    };
  }, [onClose, buttonRef]);
  return (
    <div ref={panel} id={id} className={`card ${styles.mePanel}`} role="dialog" aria-label={t.myConnection} tabIndex={-1}>
      <p className={styles.mePanelName}>{displayName(lang, me)}</p>
      <Identity me={me} />
    </div>
  );
}

function Toasts() {
  const { toasts } = useBot();
  return (
    <div className="toast-stack" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast ${t.error ? 'toast--error' : ''}`}>
          {t.text}
        </div>
      ))}
    </div>
  );
}
