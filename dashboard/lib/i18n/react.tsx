// Language of the dashboard in React: provider, hooks and the EN/FR switch.
//
// The static HTML is rendered in English (DEFAULT_LANG). On the client, the language is resolved
// before the first paint of the hydrated page (layout effect): viewer's choice, then the bot
// language, then the browser. The bot writes its language into every page it serves
// (`<html data-bot-lang>`, see src/web/assets.rs), so it is known from the start; the last known
// value (browser storage) serves when the page comes from elsewhere (`npm run dev`), and the live
// one (state, login info) follows changes. Until then `ready` is false, and the few texts shown
// before it (loading screen) wait for it, so no other language flashes.

import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react';

import { setApiLang } from '../api';
import {
  BOT_LANG_KEY,
  browserLang,
  DEFAULT_LANG,
  LANG_KEY,
  LANG_NAMES,
  LANGS,
  isLang,
  readStored,
  resolveLang,
  writeStored,
  type Catalog,
  type Lang,
} from './core';
import { messages as common } from './messages';

interface LangContext {
  lang: Lang;
  /** The language is resolved (always true after the first client render). */
  ready: boolean;
  /** The viewer's own choice, or null when the language follows the bot / the browser. */
  choice: Lang | null;
  /** EN/FR switch: remembered in this browser. */
  setLang: (l: Lang) => void;
  /** Bot language, reported by the bot state or /api/login/info (see lib/bot.tsx). */
  setBotLang: (l: Lang | null) => void;
}

const Ctx = createContext<LangContext | null>(null);

/** Bot language written into the page by the bot (`<html data-bot-lang="fr">`), if any. */
function pageBotLang(): Lang | null {
  const v = document.documentElement.dataset.botLang;
  return isLang(v) ? v : null;
}

// Layout effect in the browser (before paint), plain effect during the static export.
const useIsoLayoutEffect = typeof window === 'undefined' ? useEffect : useLayoutEffect;

export function LangProvider({ children }: { children: ReactNode }) {
  const [ready, setReady] = useState(false);
  const [choice, setChoice] = useState<Lang | null>(null);
  const [bot, setBot] = useState<Lang | null>(null);
  const [browser, setBrowser] = useState<Lang | null>(null);

  useIsoLayoutEffect(() => {
    setChoice(readStored(LANG_KEY));
    setBot(pageBotLang() ?? readStored(BOT_LANG_KEY));
    setBrowser(browserLang(navigator.languages ?? [navigator.language]));
    setReady(true);
  }, []);

  const lang = ready ? resolveLang(choice, bot, browser) : DEFAULT_LANG;

  useIsoLayoutEffect(() => {
    if (!ready) return;
    document.documentElement.lang = lang;
    setApiLang(lang);
  }, [lang, ready]);

  const setLang = useCallback((l: Lang) => {
    setChoice(l);
    writeStored(LANG_KEY, l);
  }, []);

  const setBotLang = useCallback((l: Lang | null) => {
    if (!l) return;
    setBot(l);
    writeStored(BOT_LANG_KEY, l);
  }, []);

  const value = useMemo(() => ({ lang, ready, choice, setLang, setBotLang }), [lang, ready, choice, setLang, setBotLang]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Language of the viewer and the means to change it. */
export function useLang(): LangContext {
  const c = useContext(Ctx);
  if (!c) throw new Error('useLang must be used inside <LangProvider>');
  return c;
}

/** Texts of a catalogue in the viewer's language: `const t = useT(messages); t.title`. */
export function useT<T>(catalog: Catalog<T>): T {
  return catalog[useLang().lang];
}

/** EN/FR switch: one button per language, the current one pressed. */
export function LangSwitch({ className }: { className?: string }) {
  const { lang, setLang } = useLang();
  const t = useT(common);
  return (
    <div className={`lang-switch ${className ?? ''}`} role="group" aria-label={t.language}>
      {LANGS.map((l) => (
        <button
          key={l}
          type="button"
          className={`btn btn--small lang-switch__option ${l === lang ? 'btn--primary' : 'btn--ghost'}`}
          lang={l}
          aria-pressed={l === lang}
          title={LANG_NAMES[l]}
          onClick={() => setLang(l)}
        >
          {l.toUpperCase()}
        </button>
      ))}
    </div>
  );
}
