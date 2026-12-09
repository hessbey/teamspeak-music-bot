// Pixel icons of the Settings page: 12 × 12 drawings specific to the page (Icons.module.css) or
// shared dashboard icons (px-icon--…, styles/globals.css). Always decorative.
import s from './Icons.module.css';

const LOCAL = {
  tour: s.tour,
  parchemin: s.parchemin,
  luth: s.luth,
  sablier: s.sablier,
  cor: s.cor,
  notes: s.notes,
  herse: s.herse,
  cle: s.cle,
  flamme: s.flamme,
  attention: s.attention,
  cadenas: s.cadenas,
  oeil: s.oeil,
  'oeil-barre': s.oeil_barre,
  annuler: s.annuler,
  chope: s.chope,
  sapin: s.sapin,
} as const;

type Common = 'coche' | 'plus' | 'croix' | 'etoile' | 'etoile-creuse' | 'rond' | 'engrenage' | 'utilisateur';
export type IconName = keyof typeof LOCAL | Common;

export function Ico({ name, size, className }: { name: IconName; size?: 's' | 'l' | 'xl'; className?: string }) {
  const shape = name in LOCAL ? LOCAL[name as keyof typeof LOCAL] : `px-icon--${name}`;
  return <span className={['px-icon', shape, size && `px-icon--${size}`, className].filter(Boolean).join(' ')} aria-hidden="true" />;
}

export const IconLock = () => <Ico name="cadenas" />;
export const IconEye = ({ off }: { off?: boolean }) => <Ico name={off ? 'oeil-barre' : 'oeil'} />;
export const IconCheck = () => <Ico name="coche" />;
export const IconWarn = () => <Ico name="attention" />;
export const IconPlus = () => <Ico name="plus" />;
export const IconUndo = () => <Ico name="annuler" />;
export const IconFlame = () => <Ico name="flamme" />;
export const IconTower = () => <Ico name="tour" />;

/** Icon of each section (table of contents and headers). */
export const SECTION_ICONS: Record<string, IconName> = {
  serveur: 'tour',
  chat: 'parchemin',
  audio: 'luth',
  automatismes: 'sablier',
  sources: 'cor',
  spotify: 'notes',
  acces: 'herse',
  securite: 'cle',
  saison: 'sapin',
  animations: 'etoile',
  membres: 'utilisateur',
  danger: 'flamme',
};

/** Coloured tavern tankard (16 × 16), shown at scale 8 (128 px): preview without 3D. */
export function ChopeImage({ className }: { className?: string }) {
  return <span className={[s.chopeImage, className].filter(Boolean).join(' ')} aria-hidden="true" />;
}
