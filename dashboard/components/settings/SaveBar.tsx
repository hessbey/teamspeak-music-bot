// "Enregistrer / Annuler" bar, stuck to the bottom of the settings column as long as there are
// changes left. It lifts up when a notification shows at the bottom of the screen.
import { AnimatePresence, motion } from 'framer-motion';
import { useEffect, useState, type CSSProperties } from 'react';

import { stepsEase } from '@/components/fx/PageTransition';
import { useBot } from '@/lib/bot';
import { Ico, IconCheck, IconUndo, IconWarn } from './icons';
import st from './Settings.module.css';

interface Props {
  visible: boolean;
  changes: number;
  errors: number;
  saving: boolean;
  saved: string | null;
  serverError: string | null;
  formId: string;
  onCancel: () => void;
  onShowErrors: () => void;
}

/** Height taken by the notifications at the bottom of the screen (0 if there are none). */
function useToastLift(): number {
  const { toasts } = useBot();
  const [lift, setLift] = useState(0);
  useEffect(() => {
    if (!toasts.length) {
      setLift(0);
      return;
    }
    const stack = document.querySelector<HTMLElement>('.toast-stack');
    if (!stack) return;
    const measure = () => {
      const r = stack.getBoundingClientRect();
      setLift(r.height > 0 ? Math.max(0, Math.round(window.innerHeight - r.top)) + 10 : 0);
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(stack);
    return () => ro.disconnect();
  }, [toasts]);
  return lift;
}

export default function SaveBar({ visible, changes, errors, saving, saved, serverError, formId, onCancel, onShowErrors }: Props) {
  const { motion: level } = useBot();
  const lift = useToastLift();

  // Announcement for screen readers: only on state changes, not on every keystroke.
  const announce = saved ? saved : saving ? 'Enregistrement en cours…' : serverError ? '' : visible ? 'Des réglages sont modifiés et pas encore enregistrés.' : '';

  return (
    <>
      <span className="visually-hidden" role="status">
        {announce}
      </span>
      {/* Bar stuck to the bottom: keyboard focus does not stop underneath it (useFocusClearOfBars). */}
      <div className={st.dock} data-sticky-overlay="bottom" style={lift ? ({ '--lift': `${lift}px` } as CSSProperties) : undefined}>
        <AnimatePresence>
          {visible && (
            <motion.div
              key="barre"
              className={`card--parchemin ${st.bar} ${saved ? st.barSaved : ''}`}
              role="region"
              aria-label="Enregistrement des réglages"
              initial={{ y: 24, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              exit={{ y: 24, opacity: 0 }}
              transition={level === 'full' ? { duration: 0.24, ease: stepsEase(3) } : { duration: 0 }}
            >
              <span className={st.tally} aria-hidden="true">
                {saved ? (
                  <IconCheck />
                ) : saving ? (
                  <Ico name="sablier" className={st.tallyWait} />
                ) : serverError ? (
                  <IconWarn />
                ) : (
                  <span className={st.tallyCount}>{changes}</span>
                )}
              </span>
              <div className={st.barText}>
                {saved ? (
                  <strong>{saved}</strong>
                ) : (
                  <>
                    <strong>
                      {changes} modification{changes > 1 ? 's' : ''}
                    </strong>{' '}
                    <span className={st.barSub}>non enregistrée{changes > 1 ? 's' : ''}</span>
                  </>
                )}
                {!saved && errors > 0 && (
                  <button type="button" className={`link-btn ${st.barErrors}`} onClick={onShowErrors}>
                    {errors} champ{errors > 1 ? 's' : ''} à corriger
                  </button>
                )}
                {!saved && serverError && (
                  <span className={st.barServerError} role="alert">
                    {serverError}
                  </span>
                )}
              </div>
              {!saved && (
                <div className={st.barActions}>
                  <button type="button" className="btn btn--ghost" onClick={onCancel} disabled={saving}>
                    <IconUndo /> Annuler
                  </button>
                  <button type="submit" form={formId} className={`btn btn--primary ${st.saveBtn}`} disabled={saving} aria-keyshortcuts="Control+S">
                    {saving ? 'Enregistrement…' : 'Enregistrer'}
                  </button>
                </div>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </>
  );
}
