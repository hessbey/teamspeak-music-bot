// Texts of the lyrics panel (Lyrics.tsx), the karaoke view (Karaoke.tsx) and its line buttons
// (seek.ts). Loaded by Node tests (seek.test.ts): runtime imports keep a relative path and `.ts`.

import type { Catalog } from '../../lib/i18n/core.ts';

const en = {
  panel: {
    title: 'Lyrics',
    karaoke: 'Karaoke',
    large: 'Large view',
    hide: 'Hide lyrics',
    loading: 'The scribe is copying the lyrics…',
    none: 'No lyrics found for this track (instrumental?).',
    changed: 'The track just changed: lyrics unavailable.',
    unavailable: 'Lyrics unavailable.',
    syncedOf: (title: string) => `Synced lyrics for "${title}"`,
    lyricsOf: (title: string) => `Lyrics for "${title}"`,
  },
  big: {
    paused: 'Paused',
    exitFull: 'Exit full screen',
    full: 'Full screen',
    close: 'Close',
  },
  karaoke: {
    instrumental: 'Instrumental break',
    goTo: (time: string) => `Go to ${time}`,
    backToLine: 'Back to the current line',
    notClickable: 'Lines are not clickable.',
    tipPointer: 'Click a line to jump to it.',
    tipTouch: 'Tap a line to jump to it.',
  },
  /** Accessible name of a line's button (seek.ts). */
  seek: {
    instrumental: 'instrumental break',
    label: (time: string, excerpt: string) => `Go to ${time}: ${excerpt}`,
  },
};

export type LyricsMessages = typeof en;

const fr: LyricsMessages = {
  panel: {
    title: 'Paroles',
    karaoke: 'Karaoké',
    large: 'Grand format',
    hide: 'Masquer les paroles',
    loading: 'Le scribe recopie les paroles…',
    none: 'Aucune parole trouvée pour ce titre (morceau instrumental ?).',
    changed: 'Le titre vient de changer : paroles indisponibles.',
    unavailable: 'Paroles indisponibles.',
    syncedOf: (title) => `Paroles synchronisées de « ${title} »`,
    lyricsOf: (title) => `Paroles de « ${title} »`,
  },
  big: {
    paused: 'En pause',
    exitFull: 'Quitter le plein écran',
    full: 'Plein écran',
    close: 'Fermer',
  },
  karaoke: {
    instrumental: 'Pause instrumentale',
    goTo: (time) => `Aller à ${time}`,
    backToLine: 'Revenir à la ligne en cours',
    notClickable: 'Lignes non cliquables.',
    tipPointer: 'Clique sur une ligne pour y aller.',
    tipTouch: 'Touche une ligne pour y aller.',
  },
  seek: {
    instrumental: 'pause instrumentale',
    label: (time, excerpt) => `Aller à ${time} : ${excerpt}`,
  },
};

export const messages: Catalog<LyricsMessages> = { en, fr };
