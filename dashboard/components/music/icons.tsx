// Pixel icons (12 × 12 drawing pixels, text colour), purely decorative: the accessible text is
// always carried by the button or element that contains them.
// Shared icons come from styles/globals.css (.px-icon--name); those specific to the Musique page
// are in icons.module.css.
import styles from './icons.module.css';

type GlobalIcon =
  | 'note'
  | 'lecture'
  | 'pause'
  | 'suivant'
  | 'aleatoire'
  | 'boucle'
  | 'volume'
  | 'muet'
  | 'utilisateur'
  | 'porte'
  | 'plus'
  | 'croix'
  | 'loupe'
  | 'poubelle'
  | 'haut'
  | 'bas';

const LOCAL = {
  stop: styles.stop,
  paroles: styles.paroles,
  poignee: styles.poignee,
  boucleUn: styles.boucleUn,
  sansBoucle: styles.sansBoucle,
  agrandir: styles.agrandir,
  reduire: styles.reduire,
  maison: styles.maison,
  tour: styles.tour,
  entrer: styles.entrer,
  lien: styles.lien,
  ensuite: styles.ensuite,
  coffre: styles.coffre,
  sablier: styles.sablier,
  pouceBas: styles.pouceBas,
} as const;

export type IconName = GlobalIcon | keyof typeof LOCAL;

/** Sizes: whole-number scaling of the drawing (12, 24, 36 or 48 px). */
const SIZES = { s: 'px-icon--s', m: '', l: 'px-icon--l', xl: 'px-icon--xl' } as const;

export function Icon({
  name,
  size = 'm',
  className = '',
}: {
  name: IconName;
  size?: keyof typeof SIZES;
  className?: string;
}) {
  const local = (LOCAL as Record<string, string | undefined>)[name];
  const cls = local ?? `px-icon--${name}`;
  return <span className={`px-icon ${cls} ${SIZES[size]} ${className}`} aria-hidden="true" />;
}
