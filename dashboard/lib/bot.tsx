// Global dashboard state: session, bot state (refreshed every second), notifications and the
// animation preference.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';

import { api, ApiError, hasCode, UNAUTHORIZED_EVENT, type Action } from './api';
import { commonMessages, isLang, useLang } from './i18n';
import type { Snapshot, VerifyBody } from './types';

export type AuthState = 'checking' | 'out' | 'in';
export type MotionLevel = 'full' | 'reduced' | 'off';

export interface Toast {
  id: number;
  text: string;
  error: boolean;
}

interface BotContext {
  auth: AuthState;
  state: Snapshot | null;
  /** Last refresh error (bot unreachable…). */
  offline: string | null;
  /** Why the session was closed (left the TeamSpeak server, expired…), shown on the login page;
   *  null after a login or a deliberate logout. */
  authMessage: string | null;
  /** Login with the admin password. */
  login: (password: string) => Promise<void>;
  /** Login with a code received in TeamSpeak. */
  loginTs: (body: VerifyBody) => Promise<void>;
  logout: () => Promise<void>;
  refresh: () => Promise<void>;
  /** Sends an action to the player; shows the resulting message or error. */
  act: (a: Action, opts?: { quiet?: boolean }) => Promise<boolean>;
  toasts: Toast[];
  toast: (text: string, error?: boolean) => void;
  /** Animations: "full" (everything), "reduced" (lighter 3D), "off" (no 3D). */
  motion: MotionLevel;
  setMotion: (m: MotionLevel) => void;
  /** Christmas theme, shared by everyone (a bot setting, followed live). */
  noel: boolean;
  /** The initial password has not been changed yet (updated by the Settings page; only known to
   *  a password session). */
  initialPassword: boolean;
  setInitialPassword: (v: boolean) => void;
}

const Ctx = createContext<BotContext | null>(null);

const MOTION_KEY = 'tsmb-motion';
/** Last known theme, so the old decor is not shown while waiting for the first state on reload. */
const SAISON_KEY = 'tsmb-saison';
/** Login screen: the Christmas theme is re-read at this interval (no bot state without a session). */
const SAISON_PUBLIC_MS = 30_000;

function readSaison(): boolean {
  try {
    return localStorage.getItem(SAISON_KEY) === 'noel';
  } catch {
    return false;
  }
}

/**
 * Animation level: "full" for everyone by default. Only the user's explicit choice (header button,
 * Settings › Animations), kept in localStorage, changes it; the system "reduce motion" preference
 * is not taken into account.
 */
function readMotion(): MotionLevel {
  try {
    const v = localStorage.getItem(MOTION_KEY);
    if (v === 'full' || v === 'reduced' || v === 'off') return v;
  } catch {
    /* storage unavailable */
  }
  return 'full';
}

export function BotProvider({ children }: { children: ReactNode }) {
  const { lang, setBotLang } = useLang();
  /** Viewer language, read by the callbacks below (generic error texts). */
  const langRef = useRef(lang);
  langRef.current = lang;
  const [auth, setAuth] = useState<AuthState>('checking');
  const [state, setState] = useState<Snapshot | null>(null);
  const [offline, setOffline] = useState<string | null>(null);
  const [authMessage, setAuthMessage] = useState<string | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [motion, setMotionState] = useState<MotionLevel>('full');
  const [initialPassword, setInitialPassword] = useState(false);
  const toastId = useRef(0);
  /** Sequence number of the last state request sent, of the latest one applied, and the session
   *  generation (bumped on logout): a response older than the one already shown, or sent before a
   *  logout, is ignored. */
  const seq = useRef(0);
  const applied = useRef(0);
  const gen = useRef(0);
  /** Current session state (read outside of rendering: UNAUTHORIZED_EVENT listener, responses
   *  arriving after a logout). */
  const authRef = useRef<AuthState>('checking');
  authRef.current = auth;

  const toast = useCallback((text: string, error = false) => {
    const id = ++toastId.current;
    setToasts((t) => [...t.slice(-3), { id, text, error }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), error ? 6500 : 3200);
  }, []);

  const refresh = useCallback(async () => {
    const my = ++seq.current;
    const g = gen.current;
    const stale = () => g !== gen.current || my < applied.current;
    try {
      const s = await api.state();
      if (stale()) return;
      applied.current = my;
      setState(s);
      setOffline(null);
      setAuth('in');
    } catch (e) {
      // TeamSpeak session closed by the bot (user left the server…), including while the page
      // was closed: the bot keeps the reason for a while. Checked before `stale()`, because the
      // UNAUTHORIZED_EVENT dispatched by this very response has already bumped the generation;
      // ignored only after a deliberate logout.
      if (hasCode(e, 'ts_left') && authRef.current !== 'out') setAuthMessage(e.message);
      if (stale()) return;
      applied.current = my;
      if (e instanceof ApiError && e.status === 401) {
        setAuth('out');
      } else {
        setOffline(e instanceof Error ? e.message : commonMessages[langRef.current].error);
        setAuth((a) => (a === 'checking' ? 'out' : a));
      }
    }
  }, []);

  useEffect(() => {
    setMotionState(readMotion());
    refresh();
    const onUnauthorized = (e: Event) => {
      gen.current += 1;
      // On first load without a session, "Login required." tells nobody anything useful.
      const detail = (e as CustomEvent<unknown>).detail;
      if (authRef.current === 'in' && typeof detail === 'string' && detail) setAuthMessage(detail);
      setAuth('out');
    };
    window.addEventListener(UNAUTHORIZED_EVENT, onUnauthorized);
    return () => window.removeEventListener(UNAUTHORIZED_EVENT, onUnauthorized);
  }, [refresh]);

  useEffect(() => {
    if (auth !== 'in') return;
    // One request at a time: the next one starts one second after the previous one answered (or
    // failed), so they do not pile up on a slow network.
    let stop = false;
    let t: ReturnType<typeof setTimeout> | undefined;
    const loop = async () => {
      await refresh();
      if (!stop) t = setTimeout(loop, 1000);
    };
    t = setTimeout(loop, 1000);
    return () => {
      stop = true;
      clearTimeout(t);
    };
  }, [auth, refresh]);

  // Initial password: warning banner on every page, only for the session that can change it
  // (password session); no request is made for a TeamSpeak session.
  const owner = auth === 'in' && state?.me.role === 'owner';
  useEffect(() => {
    if (!owner) {
      setInitialPassword(false);
      return;
    }
    let live = true;
    api
      .config()
      .then((c) => {
        if (live) setInitialPassword(c.dashboard.initial_password);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [owner]);

  const login = useCallback(
    async (password: string) => {
      await api.login(password);
      setAuthMessage(null);
      await refresh();
    },
    [refresh],
  );

  const loginTs = useCallback(
    async (body: VerifyBody) => {
      await api.verifyCode(body);
      setAuthMessage(null);
      await refresh();
    },
    [refresh],
  );

  const logout = useCallback(async () => {
    try {
      await api.logout();
    } catch {
      /* already logged out */
    }
    // State requests sent before the logout must not reopen the session.
    gen.current += 1;
    authRef.current = 'out';
    setState(null);
    setAuthMessage(null);
    setAuth('out');
  }, []);

  const act = useCallback(
    async (a: Action, opts?: { quiet?: boolean }) => {
      try {
        const r = await api.action(a);
        if (!opts?.quiet && r.message) toast(r.message);
        await refresh();
        return true;
      } catch (e) {
        toast(e instanceof Error ? e.message : commonMessages[langRef.current].error, true);
        return false;
      }
    },
    [refresh, toast],
  );

  // Christmas theme: a bot setting, the same for everyone. When logged in, read from every state
  // (so all open pages switch within a second); on the login screen, from /api/login/info
  // (re-read periodically). Set on <html data-saison="noel">: the color tokens and decorations in
  // styles/globals.css hook onto it. Until the bot answers, the last known value (browser) is
  // used, so the other decor is not shown for a round trip.
  const [cached, setCached] = useState(false);
  useEffect(() => setCached(readSaison()), []);
  const [publicNoel, setPublicNoel] = useState<boolean | null>(null);
  useEffect(() => {
    if (auth !== 'out') {
      setPublicNoel(null);
      return;
    }
    let live = true;
    const load = () =>
      api
        .loginInfo()
        .then((i) => {
          if (!live) return;
          setPublicNoel(!!i.noel);
          // Bot language: the default for a visitor who has not picked one (lib/i18n).
          if (isLang(i.lang)) setBotLang(i.lang);
        })
        .catch(() => {});
    load();
    const t = setInterval(load, SAISON_PUBLIC_MS);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [auth, setBotLang]);
  const known = auth === 'in' ? (state ? !!state.noel : null) : auth === 'out' ? publicNoel : null;
  const noel = known ?? cached;
  useEffect(() => {
    const root = document.documentElement;
    if (noel) root.dataset.saison = 'noel';
    else delete root.dataset.saison;
  }, [noel]);
  useEffect(() => {
    if (known === null) return;
    setCached(known);
    try {
      if (known) localStorage.setItem(SAISON_KEY, 'noel');
      else localStorage.removeItem(SAISON_KEY);
    } catch {
      /* storage unavailable */
    }
  }, [known]);

  // Bot language, followed live while signed in (the default of viewers without a choice).
  const stateLang = state?.lang;
  useEffect(() => {
    if (isLang(stateLang)) setBotLang(stateLang);
  }, [stateLang, setBotLang]);

  // The level is also set on <html data-motion="…"> for the stylesheets to hook onto
  // (styles/globals.css: "off" disables CSS animations and transitions, "reduced" the loops).
  useEffect(() => {
    document.documentElement.dataset.motion = motion;
  }, [motion]);

  const setMotion = useCallback((m: MotionLevel) => {
    setMotionState(m);
    try {
      localStorage.setItem(MOTION_KEY, m);
    } catch {
      /* storage unavailable */
    }
  }, []);

  const value = useMemo(
    () => ({
      auth,
      state,
      offline,
      authMessage,
      login,
      loginTs,
      logout,
      refresh,
      act,
      toasts,
      toast,
      motion,
      setMotion,
      noel,
      initialPassword,
      setInitialPassword,
    }),
    [
      auth,
      state,
      offline,
      authMessage,
      login,
      loginTs,
      logout,
      refresh,
      act,
      toasts,
      toast,
      motion,
      setMotion,
      noel,
      initialPassword,
    ],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useBot(): BotContext {
  const c = useContext(Ctx);
  if (!c) throw new Error('useBot must be used inside <BotProvider>');
  return c;
}
