// Identity of the signed-in person: role, permissions, TeamSpeak identifier (with a Copy button)
// and, for a member, how to become an administrator. Shown in the header badge popover and at
// the top of the Settings page.
import { useEffect, useId, useRef, useState } from 'react';

import { copyText } from '@/lib/clipboard';
import { useLang, useT } from '@/lib/i18n';
import type { Me } from '@/lib/types';
import { roleBadge, roleSummary } from './access';
import { messages } from './Identity.messages';
import st from './Identity.module.css';

type CopyState = 'idle' | 'ok' | 'fail';

/** "Copy" button: confirms the copy for two seconds. `what`: what is copied ("your identifier"),
 *  in the viewer's language. */
export function CopyButton({ text, label, what }: { text: string; label?: string; what: string }) {
  const t = useT(messages);
  const name = label ?? t.copy;
  const [state, setState] = useState<CopyState>('idle');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);

  async function copy() {
    const ok = await copyText(text);
    setState(ok ? 'ok' : 'fail');
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setState('idle'), ok ? 2000 : 4000);
  }

  return (
    <>
      <button type="button" className="btn btn--small" onClick={copy} aria-label={`${name} ${what}`}>
        <span aria-hidden="true" className={`px-icon px-icon--${state === 'ok' ? 'coche' : 'liste'}`} />
        {state === 'ok' ? t.copied : name}
      </button>
      <span className="visually-hidden" role="status">
        {state === 'ok' ? t.copiedStatus : state === 'fail' ? t.copyFailed(what) : ''}
      </span>
      {state === 'fail' && <span className={`small ${st.fail}`}>{t.copyRefused}</span>}
    </>
  );
}

export default function Identity({ me }: { me: Me }) {
  const { lang } = useLang();
  const t = useT(messages);
  const s = roleSummary(lang, me);
  const badge = roleBadge(lang, me);
  const idLabel = useId();
  return (
    <div className={st.root}>
      <p className={st.roleRow}>
        <span className={st.roleLabel}>{t.role}</span>
        <span className={`px-chip px-chip--${badge.tone} ${st.role}`}>{s.role}</span>
      </p>
      <p className={st.rights}>{s.rights}</p>
      {me.uid && (
        <div className={st.idBlock} role="group" aria-labelledby={idLabel}>
          <span className={st.idLabel} id={idLabel}>
            {t.uid}
          </span>
          <div className={st.idRow}>
            <code className={st.uid}>{me.uid}</code>
            <CopyButton text={me.uid} what={t.uidWhat} />
          </div>
        </div>
      )}
      {s.hint && <p className={st.hint}>{s.hint}</p>}
    </div>
  );
}
