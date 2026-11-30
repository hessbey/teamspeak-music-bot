// Identity of the signed-in person: role, permissions, TeamSpeak identifier (with a Copy button)
// and, for a member, how to become an administrator. Shown in the header badge popover and at
// the top of the Settings page.
import { useEffect, useId, useRef, useState } from 'react';

import { copyText } from '@/lib/clipboard';
import type { Me } from '@/lib/types';
import { roleBadge, roleSummary } from './access';
import st from './Identity.module.css';

type CopyState = 'idle' | 'ok' | 'fail';

/** "Copy" button: confirms the copy for two seconds. */
export function CopyButton({ text, label = 'Copier', what }: { text: string; label?: string; what: string }) {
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
      <button type="button" className="btn btn--small" onClick={copy} aria-label={`${label} ${what}`}>
        <span aria-hidden="true" className={`px-icon px-icon--${state === 'ok' ? 'coche' : 'liste'}`} />
        {state === 'ok' ? 'Copié' : label}
      </button>
      <span className="visually-hidden" role="status">
        {state === 'ok' ? 'Copié dans le presse-papiers.' : state === 'fail' ? `Copie impossible : sélectionne ${what} pour le copier.` : ''}
      </span>
      {state === 'fail' && <span className={`small ${st.fail}`}>Copie refusée par le navigateur : sélectionne le texte.</span>}
    </>
  );
}

export default function Identity({ me }: { me: Me }) {
  const s = roleSummary(me);
  const badge = roleBadge(me);
  const idLabel = useId();
  return (
    <div className={st.root}>
      <p className={st.roleRow}>
        <span className={st.roleLabel}>Rôle</span>
        <span className={`px-chip px-chip--${badge.tone} ${st.role}`}>{s.role}</span>
      </p>
      <p className={st.rights}>{s.rights}</p>
      {me.uid && (
        <div className={st.idBlock} role="group" aria-labelledby={idLabel}>
          <span className={st.idLabel} id={idLabel}>
            Ton identifiant TeamSpeak
          </span>
          <div className={st.idRow}>
            <code className={st.uid}>{me.uid}</code>
            <CopyButton text={me.uid} what="ton identifiant" />
          </div>
        </div>
      )}
      {s.hint && <p className={st.hint}>{s.hint}</p>}
    </div>
  );
}
