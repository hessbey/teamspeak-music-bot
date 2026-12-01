// A section of the Settings page: plank (.card class) with an icon tile, title and introduction.
import type { CSSProperties, ReactNode } from 'react';

import { useT } from '@/lib/i18n';
import { Ico, SECTION_ICONS } from './icons';
import { messages } from './messages';
import { SECTIONS, type SectionId } from './model';
import st from './Settings.module.css';

interface Props {
  id: SectionId;
  title?: string;
  intro?: ReactNode;
  /** Number of modified fields in the section. */
  changes?: number;
  tone?: 'danger';
  children: ReactNode;
}

export default function Section({ id, title, intro, changes = 0, tone, children }: Props) {
  const t = useT(messages);
  const index = SECTIONS.findIndex((x) => x.id === id);
  return (
    <section
      id={id}
      className={`card ${st.section} ${tone === 'danger' ? st.danger : ''}`}
      aria-labelledby={`${id}-titre`}
      style={{ '--i': index } as CSSProperties}
    >
      <header className={st.head}>
        <span className={st.tile} aria-hidden="true">
          <Ico name={SECTION_ICONS[id]} />
        </span>
        <div className={st.titleRow}>
          <h2 id={`${id}-titre`} className={st.title} tabIndex={-1}>
            {title ?? t.sections[id].label}
          </h2>
          {changes > 0 && (
            <span className={st.changes}>{t.changes(changes)}</span>
          )}
        </div>
        {intro && <p className={st.intro}>{intro}</p>}
      </header>
      <div className={st.body}>{children}</div>
    </section>
  );
}
