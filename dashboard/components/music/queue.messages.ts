// Texts of the queue card (Queue.tsx). Loaded by Node tests (messages.test.ts): runtime imports
// keep a relative path and their `.ts` extension.

import type { Catalog } from '../../lib/i18n/core.ts';
import { plural } from '../../lib/i18n/format.ts';

const en = {
  title: 'Queue',
  /** After the title, for screen readers: " (3 tracks)". */
  countHidden: (n: number) => ` (${plural('en', n, 'track', 'tracks')})`,
  saveAs: 'Save as playlist',
  clear: 'Clear',
  tracks: (n: number) => plural('en', n, 'track', 'tracks'),
  unknownDuration: 'unknown duration',
  unknownExtra: (n: number) => ` (+ ${plural('en', n, 'track', 'tracks')} of unknown duration)`,
  endsAt: (time: string) => ` · ends around ${time}`,
  readOnly: (why: string) => `Queue is read-only: ${why}`,
  help: 'Drag the handle to move a track, or select a row, press Space, move it with the arrow keys and press Space again. Escape cancels.',
  hiddenHint: 'During the blind test, the queue is set aside and its tracks stay hidden.',
  empty: 'The queue is empty.',
  emptyHint: 'Add a track or start one of your playlists: the minstrel is waiting.',
  moreTracks: (n: number) => `… and ${plural('en', n, 'more track', 'more tracks')}`,
  showMore: (n: number) => `Show ${n} more`,
  showFirst: (n: number) => `Show only the first ${n}`,
  moved: (title: string, pos: number, total: number) => `"${title}" moved to position ${pos} of ${total}.`,
  removed: (title: string) => `"${title}" removed from the queue.`,
  saved: 'Playlist saved.',
  clearTitle: 'Clear the queue?',
  clearText: (n: number) =>
    `${plural('en', n, 'track will be removed', 'tracks will be removed')} from the queue. The current track keeps playing.`,
  clearConfirm: 'Clear queue',
  saveTitle: 'Save as playlist',
  saveText: 'The current track and the whole queue will be kept in your playlists.',
  saveLabel: 'Playlist name',
  /** Default name of the saved playlist: "Queue from December 1". */
  saveDefault: (day: string) => `Queue from ${day}`,
  save: 'Save',
  item: {
    /** Keyboard hints while a row is grabbed: "↑ ↓ move · Space drop · Esc cancel". */
    move: ' move · ',
    space: 'Space',
    drop: ' drop · ',
    escape: 'Esc',
    cancel: ' cancel',
    /** Before a row is grabbed: "Space to move". */
    toMove: ' to move',
    drag: 'Drag to move',
    position: (n: number) => `Position ${n}: `,
    newTab: ' (opens a new tab)',
    unknownDuration: 'Unknown duration',
    requestedByTitle: (name: string) => `Requested by ${name}`,
    requestedBy: 'requested by ',
    upLabel: (title: string) => `Move "${title}" up`,
    up: 'Move up',
    downLabel: (title: string) => `Move "${title}" down`,
    down: 'Move down',
    removeLabel: (title: string) => `Remove "${title}" from the queue`,
    remove: 'Remove',
  },
};

export type QueueMessages = typeof en;

const fr: QueueMessages = {
  title: "File d'attente",
  countHidden: (n) => ` (${plural('fr', n, 'titre', 'titres')})`,
  saveAs: 'Enregistrer comme playlist',
  clear: 'Vider',
  tracks: (n) => plural('fr', n, 'titre', 'titres'),
  unknownDuration: 'durée inconnue',
  unknownExtra: (n) => ` (+ ${plural('fr', n, 'durée inconnue', 'durées inconnues')})`,
  endsAt: (time) => ` · fin vers ${time}`,
  readOnly: (why) => `File en lecture seule : ${why}`,
  help: 'Glisse la poignée pour déplacer un titre, ou sélectionne une ligne puis appuie sur Espace, déplace-la avec les flèches et appuie de nouveau sur Espace. Échap annule.',
  hiddenHint: "Pendant le blind test, la file d'attente est mise de côté et ses titres restent cachés.",
  empty: "La file d'attente est vide.",
  emptyHint: 'Ajoute un titre ou lance une de tes playlists : le ménestrel attend.',
  moreTracks: (n) => `… et ${plural('fr', n, 'autre titre', 'autres titres')}`,
  showMore: (n) => `Afficher ${n} de plus`,
  showFirst: (n) => `N'afficher que les ${n} premiers`,
  moved: (title, pos, total) => `« ${title} » déplacé en position ${pos} sur ${total}.`,
  removed: (title) => `« ${title} » retiré de la file.`,
  saved: 'Playlist enregistrée.',
  clearTitle: 'Vider la file ?',
  clearText: (n) =>
    `${plural('fr', n, 'titre sera retiré', 'titres seront retirés')} de la file d'attente. Le titre en cours continue.`,
  clearConfirm: 'Vider la file',
  saveTitle: 'Enregistrer comme playlist',
  saveText: "Le titre en cours et toute la file d'attente seront gardés dans tes playlists.",
  saveLabel: 'Nom de la playlist',
  saveDefault: (day) => `File du ${day}`,
  save: 'Enregistrer',
  item: {
    move: ' déplacer · ',
    space: 'Espace',
    drop: ' poser · ',
    escape: 'Échap',
    cancel: ' annuler',
    toMove: ' pour déplacer',
    drag: 'Glisser pour déplacer',
    position: (n) => `Position ${n} : `,
    newTab: ' (ouvre un nouvel onglet)',
    unknownDuration: 'Durée inconnue',
    requestedByTitle: (name) => `Demandé par ${name}`,
    requestedBy: 'demandé par ',
    upLabel: (title) => `Monter « ${title} »`,
    up: 'Monter',
    downLabel: (title) => `Descendre « ${title} »`,
    down: 'Descendre',
    removeLabel: (title) => `Retirer « ${title} » de la file`,
    remove: 'Retirer',
  },
};

export const messages: Catalog<QueueMessages> = { en, fr };
