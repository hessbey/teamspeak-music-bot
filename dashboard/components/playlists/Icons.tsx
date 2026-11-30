// Pixel icons of the Playlists page: the shared ones (.px-icon--name, globals.css) and a few
// drawings specific to the page (Icons.module.css). Always decorative: the button's text or
// aria-label carries the meaning.

import s from './Icons.module.css';

interface P {
  className?: string;
}

function icon(cls: string) {
  function PxIcon({ className }: P) {
    return <span className={`px-icon ${cls} ${className ?? ''}`} aria-hidden="true" />;
  }
  return PxIcon;
}

export const IconPlay = icon('px-icon--lecture');
export const IconList = icon('px-icon--liste');
export const IconSync = icon(s.resync);
export const IconPencil = icon('px-icon--crayon');
export const IconTrash = icon('px-icon--poubelle');
export const IconClose = icon('px-icon--croix');
export const IconCheck = icon('px-icon--coche');
export const IconSearch = icon('px-icon--loupe');
export const IconShuffle = icon('px-icon--aleatoire');
export const IconExternal = icon(s.externe);
export const IconReplace = icon(s.remplacer);
export const IconAppend = icon(s.ajoutFin);
export const IconNext = icon(s.ensuite);
export const IconPlus = icon('px-icon--plus');
export const IconWarn = icon(s.attention);
export const IconScroll = icon(s.parchemin);
export const IconChevron = icon('px-icon--bas');
export const IconClock = icon('px-icon--horloge');
