// Texts of the Playlists page: library view, playlist cards, play options, empty library, source
// names and the helpers of util.ts. The import panel and the tracks dialog have their own
// catalogues (import.messages.ts, tracks.messages.ts).
// Loaded by Node tests (messages.test.ts, util.test.ts): runtime imports keep a relative path
// and their `.ts` extension.

import type { Catalog } from '../../lib/i18n/core.ts';
import { plural } from '../../lib/i18n/format.ts';
import type { PlayMode } from '../../lib/types';
import type { SortKey } from './util';

const en = {
  /** Source names that are not brands (the brands are written the same in every language). */
  sources: { file: 'Queue', autre: 'Other' },
  sort: {
    updated: 'Recently updated',
    imported: 'Most recently imported',
    name: 'Name (A → Z)',
    count: 'Number of tracks',
    duration: 'Total duration',
  } satisfies Record<SortKey, string>,
  /** Relative dates (util.ts, fmtAgo): below 45 seconds. */
  justNow: 'just now',
  /** Long total durations (util.ts, fmtTotal). */
  total: {
    underMinute: '< 1 min',
    minutes: (m: number) => `${m} min`,
    days: (d: number, h: number) => `${d} d ${h} h`,
    hours: (h: number, m: number) => `${h} h ${m} min`,
  },
  view: {
    title: 'Playlists',
    sub: (bot: string | null) =>
      `${bot ? `${bot}'s library` : "The bard's library"}: import your playlists, then play them in one click.`,
    totalPlaylists: 'Playlists',
    totalTracks: 'Tracks',
    totalDuration: 'Duration',
    library: 'Library',
    count: (n: number) => plural('en', n, 'playlist', 'playlists'),
    countOf: (shown: number, n: number) => `${shown} of ${plural('en', n, 'playlist', 'playlists')}`,
    searchLabel: 'Search playlists by name',
    searchPlaceholder: 'Search by name…',
    clearSearch: 'Clear search',
    sortBy: 'Sort by',
    filterBy: 'Filter by source',
    all: 'All',
    retry: 'Retry',
    loading: 'Loading the library',
    noMatch: (query: string | null, source: string | null) =>
      `No playlist matches${query ? ` "${query}"` : ''}${source ? ` among the ${source} playlists` : ''}.`,
    clearFilters: 'Clear filters',
    sent: (name: string) => `"${name}" sent to the bard.`,
    synced: (name: string) => `"${name}" updated.`,
    renamed: 'Playlist renamed.',
    deleted: (name: string) => `"${name}" deleted.`,
    /** First sentence of an error toast; the bot's reason follows. */
    errLibrary: 'Could not load the library.',
    errPlay: (name: string) => `Could not play "${name}".`,
    errSync: (name: string) => `Could not resync "${name}".`,
    errRename: (name: string) => `Could not rename "${name}".`,
    errDelete: (name: string) => `Could not delete "${name}".`,
  },
  card: {
    /** Unit under the big track count of the card. */
    unit: (n: number): string => (n === 1 ? 'track' : 'tracks'),
    newName: 'New playlist name',
    saveName: 'Save name',
    save: 'Save',
    cancelRename: 'Cancel renaming',
    cancel: 'Cancel',
    created: 'New',
    updated: 'Updated',
    tracksHidden: (n: number) => `${plural('en', n, 'track', 'tracks')}, `,
    length: (total: string) => `${total} of music`,
    unknownDuration: 'Unknown duration',
    /** Before the relative date: "Updated 3 days ago". */
    updatedAgo: 'Updated ',
    addedBy: (name: string) => `Added by ${name}`,
    /** Tracks taken out of it (listed in its track list, where they can be put back). */
    removed: (n: number) => plural('en', n, 'track removed', 'tracks removed'),
    playLabel: (name: string) => `Play "${name}"`,
    play: 'Play',
    tracksLabel: (name: string) => `Tracks of "${name}"`,
    tracks: 'Tracks',
    openSource: (name: string, source: string) => `Open "${name}" on ${source} (new tab)`,
    source: 'Source',
    notWeb: 'Not a web link',
    noSource: 'No source link',
    syncLabel: (name: string, source: string) => `Resync "${name}" from ${source}`,
    sync: 'Resync from the source',
    renameLabel: (name: string) => `Rename "${name}"`,
    rename: 'Rename',
    deleteLabel: (name: string) => `Delete "${name}"`,
    delete: 'Delete',
    syncing: 'Resyncing…',
    sending: 'Sending…',
    start: 'Start',
    deleteTitle: 'Delete this playlist?',
    /** Around the playlist name in bold: '"<name>" and its 12 tracks will leave the library…'. */
    deleteBefore: '"',
    deleteAfter: (n: number) =>
      `" and its ${plural('en', n, 'track', 'tracks')} will leave the library. The current queue is not affected.`,
    keep: 'Keep',
    deleting: 'Deleting…',
    onItsWay: 'On its way!',
  },
  play: {
    legend: 'How to play',
    shuffle: 'Shuffle',
    modes: {
      append: { label: 'Add to the end', hint: 'After the queue' },
      next: { label: 'Play next', hint: 'Right after the current track' },
      replace: { label: 'Replace the queue', hint: 'Clears the queue before playing' },
    } satisfies Record<PlayMode, { label: string; hint: string }>,
  },
  empty: {
    title: 'The song chest is still empty',
    text: 'Paste a playlist or album link: the bard copies all its tracks, ready to play in one click.',
    sources: 'Accepted sources',
    import: 'Import a playlist',
  },
};

export type PlaylistsMessages = typeof en;

const fr: PlaylistsMessages = {
  sources: { file: "File d'attente", autre: 'Autre' },
  sort: {
    updated: 'Mise à jour récente',
    imported: 'Import le plus récent',
    name: 'Nom (A → Z)',
    count: 'Nombre de titres',
    duration: 'Durée totale',
  },
  justNow: 'à l’instant',
  total: {
    underMinute: '< 1 min',
    minutes: (m) => `${m} min`,
    days: (d, h) => `${d} j ${h} h`,
    hours: (h, m) => `${h} h ${String(m).padStart(2, '0')}`,
  },
  view: {
    title: 'Playlists',
    sub: (bot) =>
      `La bibliothèque ${bot ? `de ${bot}` : 'du barde'} : importe tes playlists, puis joue-les d'un geste.`,
    totalPlaylists: 'Playlists',
    totalTracks: 'Titres',
    totalDuration: 'Durée',
    library: 'Bibliothèque',
    count: (n) => plural('fr', n, 'playlist', 'playlists'),
    countOf: (shown, n) => `${shown} sur ${plural('fr', n, 'playlist', 'playlists')}`,
    searchLabel: 'Rechercher une playlist par nom',
    searchPlaceholder: 'Rechercher par nom…',
    clearSearch: 'Effacer la recherche',
    sortBy: 'Trier par',
    filterBy: 'Filtrer par source',
    all: 'Toutes',
    retry: 'Réessayer',
    loading: 'Chargement de la bibliothèque',
    noMatch: (query, source) =>
      `Aucune playlist ne correspond${query ? ` à « ${query} »` : ''}${source ? ` parmi les playlists ${source}` : ''}.`,
    clearFilters: 'Effacer les filtres',
    sent: (name) => `« ${name} » envoyée au barde.`,
    synced: (name) => `« ${name} » mise à jour.`,
    renamed: 'Playlist renommée.',
    deleted: (name) => `« ${name} » supprimée.`,
    errLibrary: 'Lecture de la bibliothèque impossible.',
    errPlay: (name) => `Lecture de « ${name} » impossible.`,
    errSync: (name) => `Resynchronisation de « ${name} » impossible.`,
    errRename: (name) => `Renommage de « ${name} » impossible.`,
    errDelete: (name) => `Suppression de « ${name} » impossible.`,
  },
  card: {
    unit: (n) => (n > 1 ? 'titres' : 'titre'),
    newName: 'Nouveau nom de la playlist',
    saveName: 'Enregistrer le nom',
    save: 'Enregistrer',
    cancelRename: 'Annuler le renommage',
    cancel: 'Annuler',
    created: 'Nouvelle',
    updated: 'Mise à jour',
    tracksHidden: (n) => `${plural('fr', n, 'titre', 'titres')}, `,
    length: (total) => `${total} d’écoute`,
    unknownDuration: 'Durée inconnue',
    updatedAgo: 'Mise à jour ',
    addedBy: (name) => `Ajoutée par ${name}`,
    removed: (n) => plural('fr', n, 'titre retiré', 'titres retirés'),
    playLabel: (name) => `Jouer « ${name} »`,
    play: 'Jouer',
    tracksLabel: (name) => `Titres de « ${name} »`,
    tracks: 'Titres',
    openSource: (name, source) => `Ouvrir « ${name} » sur ${source} (nouvel onglet)`,
    source: 'Source',
    notWeb: 'Lien non web',
    noSource: 'Sans lien d’origine',
    syncLabel: (name, source) => `Resynchroniser « ${name} » depuis ${source}`,
    sync: 'Resynchroniser depuis la source',
    renameLabel: (name) => `Renommer « ${name} »`,
    rename: 'Renommer',
    deleteLabel: (name) => `Supprimer « ${name} »`,
    delete: 'Supprimer',
    syncing: 'Resynchronisation…',
    sending: 'Envoi…',
    start: 'Lancer',
    deleteTitle: 'Supprimer cette playlist ?',
    deleteBefore: '« ',
    deleteAfter: (n) =>
      ` » et ses ${plural('fr', n, 'titre', 'titres')} quitteront la bibliothèque. La file d'attente actuelle n'est pas touchée.`,
    keep: 'Garder',
    deleting: 'Suppression…',
    onItsWay: 'En route !',
  },
  play: {
    legend: 'Façon de jouer',
    shuffle: 'Mélanger',
    modes: {
      append: { label: 'Ajouter à la fin', hint: 'À la suite de la file' },
      next: { label: 'Jouer ensuite', hint: 'Juste après le titre en cours' },
      replace: { label: 'Remplacer la file', hint: 'Vide la file avant de jouer' },
    },
  },
  empty: {
    title: 'Le coffre à chansons est encore vide',
    text: "Colle le lien d'une playlist ou d'un album : le barde en recopie tous les titres, prêts à être joués d'un geste.",
    sources: 'Sources acceptées',
    import: 'Importer une playlist',
  },
};

export const messages: Catalog<PlaylistsMessages> = { en, fr };
