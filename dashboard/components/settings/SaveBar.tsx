// "Save / Cancel" bar, stuck to the bottom of the settings column as long as there are
// changes left. It lifts up when a notification shows at the bottom of the screen.
import { AnimatePresence, motion } from 'framer-motion';
import { useEffect, useState, type CSSProperties } from 'react';

import { stepsEase } from '@/components/fx/PageTransition';
import { useBot } from '@/lib/bot';
import { useT } from '@/lib/i18n';
import { Ico, IconCheck, IconUndo, IconWarn } from './icons';
import { messages } from './messages';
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
  const t = useT(messages).saveBar;
  const lift = useToastLift();
  const unsaved = t.unsaved(changes);

  // Announcement for screen readers: only on state changes, not on every keystroke.
  const announce = saved ? saved : saving ? t.savingStatus : serverError ? '' : visible ? t.unsavedStatus : '';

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
              aria-label={t.region}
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
                    <strong>{unsaved.count}</strong> <span className={st.barSub}>{unsaved.rest}</span>
                  </>
                )}
                {!saved && errors > 0 && (
                  <button type="button" className={`link-btn ${st.barErrors}`} onClick={onShowErrors}>
                    {t.toFix(errors)}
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
                    <IconUndo /> {t.cancel}
                  </button>
                  <button type="submit" form={formId} className={`btn btn--primary ${st.saveBtn}`} disabled={saving} aria-keyshortcuts="Control+S">
                    {saving ? t.saving : t.save}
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
