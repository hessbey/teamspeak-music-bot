// Texts of the tracks dialog of a playlist (TracksDialog.tsx). Loaded by Node tests
// (messages.test.ts): runtime imports keep a relative path and their `.ts` extension.

import type { Catalog } from '../../lib/i18n/core.ts';
import { fmtNumber, plural } from '../../lib/i18n/format.ts';

const en = {
  tracks: (n: number) => plural('en', n, 'track', 'tracks'),
  /** After the known total duration: " (+ 2 tracks of unknown duration)". */
  unknownExtra: (n: number) => ` (+ ${plural('en', n, 'track', 'tracks')} of unknown duration)`,
  unknownOnly: ' · unknown duration',
  importedOn: (date: string) => ` · imported on ${date}`,
  /** Tracks saved as a search (Spotify, Apple Music): looked up when played. */
  searched: (all: boolean, n: number) =>
    `${all ? 'The tracks' : plural('en', n, 'track', 'tracks')} will be found by search at play time.`,
  openSource: 'Open the source',
  newTab: ' (new tab)',
  close: 'Close the track list',
  searchLabel: 'Search for a track',
  searchPlaceholder: 'Search for a track…',
  clearSearch: 'Clear search',
  loading: 'Loading the tracks',
  noMatch: (query: string) => `No track contains "${query}".`,
  empty: 'This playlist is empty.',
  found: (n: number) => plural('en', n, 'track found', 'tracks found'),
  more: (n: number, left: number) => `Show ${plural('en', n, 'more track', 'more tracks')} (${fmtNumber('en', left)} left)`,
  unknownDuration: 'unknown duration',
  openTrack: (title: string) => `Open "${title}" (new tab)`,
  failed: 'Could not load the tracks.',
  sending: 'Sending…',
  retry: 'Retry',
  play: 'Play',
  /** Tracks taken out of the playlist ("I don't like it" while it played). */
  removedTitle: (n: number) => `Removed tracks (${fmtNumber('en', n)})`,
  removedHint: 'They stay out when the playlist is updated from its source.',
  /** `name`: who removed it; `date`: when. */
  removedBy: (name: string, date: string) => `removed by ${name} on ${date}`,
  removedOn: (date: string) => `removed on ${date}`,
  restore: 'Restore',
  restoreLabel: (title: string) => `Put "${title}" back in the playlist`,
  restoreFailed: 'Could not put the track back.',
};

export type TracksMessages = typeof en;

const fr: TracksMessages = {
  tracks: (n) => plural('fr', n, 'titre', 'titres'),
  unknownExtra: (n) => ` (+ ${plural('fr', n, 'titre', 'titres')} de durée inconnue)`,
  unknownOnly: ' · durée inconnue',
  importedOn: (date) => ` · importée le ${date}`,
  searched: (all, n) =>
    `${all ? 'Les titres' : plural('fr', n, 'titre', 'titres')} seront retrouvés par recherche au moment de la lecture.`,
  openSource: 'Ouvrir la source',
  newTab: ' (nouvel onglet)',
  close: 'Fermer la liste des titres',
  searchLabel: 'Chercher un titre',
  searchPlaceholder: 'Chercher un titre…',
  clearSearch: 'Effacer la recherche',
  loading: 'Chargement des titres',
  noMatch: (query) => `Aucun titre ne contient « ${query} ».`,
  empty: 'Cette playlist est vide.',
  found: (n) => plural('fr', n, 'titre trouvé', 'titres trouvés'),
  more: (n, left) => `Afficher ${n} titres de plus (${left} restants)`,
  unknownDuration: 'durée inconnue',
  openTrack: (title) => `Ouvrir « ${title} » (nouvel onglet)`,
  failed: 'Lecture des titres impossible.',
  sending: 'Envoi…',
  retry: 'Réessayer',
  play: 'Jouer',
  removedTitle: (n) => `Titres retirés (${fmtNumber('fr', n)})`,
  removedHint: 'Ils ne reviennent pas quand la playlist est mise à jour depuis sa source.',
  removedBy: (name, date) => `retiré par ${name} le ${date}`,
  removedOn: (date) => `retiré le ${date}`,
  restore: 'Remettre',
  restoreLabel: (title) => `Remettre « ${title} » dans la playlist`,
  restoreFailed: 'Impossible de remettre le titre.',
};

export const messages: Catalog<TracksMessages> = { en, fr };
