// Settings table of contents: sticky panel on a desktop, scrolling tab strip on a phone.
import { motion } from 'framer-motion';
import { useEffect, useRef } from 'react';

import { stepsEase } from '@/components/fx/PageTransition';
import { useBot } from '@/lib/bot';
import { useT } from '@/lib/i18n';
import { Ico, SECTION_ICONS } from './icons';
import { messages } from './messages';
import { SECTIONS, type SectionId } from './model';
import st from './Settings.module.css';

interface Props {
  active: SectionId;
  counts: Partial<Record<SectionId, number>>;
  errors: Partial<Record<SectionId, number>>;
  onGo: (id: SectionId) => void;
  total: number;
}

/** The marker slides in four steps (full animations), otherwise jumps at once. */
const SLIDE = { duration: 0.16, ease: stepsEase(4) };
const JUMP = { duration: 0 };
/** Margin kept on each side of a tab brought back into the strip (focus outline included). */
const BAND_MARGIN = 24;

/** Centres a tab in the scrolling strip (phone). The centre is also the strip's snap point
 *  (scroll-snap-align: center): any other target would be pulled to the neighbouring tab. */
function centerTab(ol: HTMLElement, a: HTMLElement, smooth: boolean) {
  if (ol.scrollWidth <= ol.clientWidth + 1) return;
  const box = ol.getBoundingClientRect();
  const r = a.getBoundingClientRect();
  const shift = r.left + r.width / 2 - (box.left + ol.clientLeft + ol.clientWidth / 2);
  const left = Math.min(ol.scrollWidth - ol.clientWidth, Math.max(0, ol.scrollLeft + shift));
  if (Math.abs(left - ol.scrollLeft) >= 1) ol.scrollTo({ left, behavior: smooth ? 'smooth' : 'auto' });
}

export default function Toc({ active, counts, errors, onGo, total }: Props) {
  const { motion: level } = useBot();
  const t = useT(messages);
  const list = useRef<HTMLOListElement>(null);

  // Keeps the active entry visible in the strip (without scrolling the page).
  useEffect(() => {
    const ol = list.current;
    const a = ol?.querySelector<HTMLElement>(`[data-id="${active}"]`);
    if (ol && a) centerTab(ol, a, level === 'full');
  }, [active, level]);

  // With the keyboard, the tab receiving focus is brought fully into the strip: the browser does
  // not scroll a list whose focused element still sticks out by a few pixels.
  const reveal = (a: HTMLElement) => {
    const ol = list.current;
    if (!ol) return;
    const box = ol.getBoundingClientRect();
    const r = a.getBoundingClientRect();
    if (r.left < box.left + BAND_MARGIN || r.right > box.right - BAND_MARGIN) centerTab(ol, a, level === 'full');
  };

  return (
    <nav className={st.toc} aria-label={t.toc.label}>
      <p className={st.tocTitle} aria-hidden="true">
        {t.toc.title}
      </p>
      <ol className={st.tocList} ref={list}>
        {SECTIONS.map((s) => {
          const on = active === s.id;
          const n = counts[s.id] ?? 0;
          const err = errors[s.id] ?? 0;
          const extra = [n > 0 && t.changes(n), err > 0 && t.toc.errors(err)].filter(Boolean).join(', ');
          const { label, short } = t.sections[s.id];
          return (
            <li key={s.id} className={st.tocItem}>
              <a
                href={`#${s.id}`}
                data-id={s.id}
                className={[st.tocLink, on && st.tocActive, s.id === 'danger' && st.tocDanger].filter(Boolean).join(' ')}
                aria-current={on ? 'location' : undefined}
                aria-label={extra ? `${label} (${extra})` : label}
                onFocus={(e) => reveal(e.currentTarget)}
                onClick={(e) => {
                  e.preventDefault();
                  onGo(s.id);
                }}
              >
                {on && <motion.span layoutId="tsmb-toc-repere" className={st.tocMarker} transition={level === 'full' ? SLIDE : JUMP} />}
                <span className={st.tocIcon}>
                  <Ico name={SECTION_ICONS[s.id]} />
                </span>
                <span className={st.tocLabel}>
                  <span className={st.tocLong}>{label}</span>
                  <span className={st.tocShort} aria-hidden="true">
                    {short}
                  </span>
                </span>
                {(n > 0 || err > 0) && <span className={`${st.tocDot} ${err ? st.tocDotErr : ''}`} title={extra} aria-hidden="true" />}
              </a>
            </li>
          );
        })}
      </ol>
      <p className={`${st.tocFoot} ${total ? st.tocFootDirty : ''}`} aria-hidden="true">
        {total ? t.toc.pending(total) : t.toc.allSaved}
      </p>
    </nav>
  );
}
