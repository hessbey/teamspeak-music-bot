// Plates for the items to guess (Titre, Artiste, Featuring…), styled as nailed parchment. A found
// plate flips over (three steps) and shows the text and points earned; during the reveal, all
// are flipped, the ones I did not find dimmed.
import { memo } from 'react';

import { useLang, useT } from '@/lib/i18n';
import type { BlindSlot } from '@/lib/types';
import styles from './BlindTest.module.css';
import { messages } from './messages';
import { featCount, findersText, plusPoints, slotLabel } from './model';

interface Props {
  slots: BlindSlot[];
  reveal: boolean;
}

function Slots({ slots, reveal }: Props) {
  const { lang } = useLang();
  const t = useT(messages).plates;
  const feats = featCount(slots);
  if (!slots.length) return null;
  return (
    <ul className={styles.slots} aria-label={t.label}>
      {slots.map((s) => {
        const name = slotLabel(lang, s.kind, s.index, feats);
        const shown = s.label !== null;
        const missed = reveal && !s.found_by_me;
        return (
          <li
            // The key changes when the plate flips: the animation is replayed at that moment.
            key={`${s.kind}-${s.index}-${shown ? 'face' : 'dos'}`}
            className={`${styles.plate} ${shown ? styles.plateShown : ''} ${s.found_by_me ? styles.plateMine : ''} ${missed ? styles.plateMissed : ''}`}
          >
            <span className={styles.plateKind}>{name}</span>
            {shown ? (
              <span className={styles.plateText} title={s.label ?? undefined}>
                {s.label}
              </span>
            ) : (
              <span className={styles.plateHidden} aria-label={t.hidden}>
                ? ? ?
              </span>
            )}
            <span className={styles.plateFoot}>
              {s.found_by_me ? (
                <strong className={styles.platePoints}>
                  <span className="px-icon px-icon--coche px-icon--s" aria-hidden="true" /> {plusPoints(lang, s.my_points)}
                </strong>
              ) : missed ? (
                <span>{t.missed}</span>
              ) : null}
              <span className={styles.plateFinders}>{findersText(lang, s.finders, reveal)}</span>
            </span>
          </li>
        );
      })}
    </ul>
  );
}

export default memo(Slots);
