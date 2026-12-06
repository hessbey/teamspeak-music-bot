// Texts of the Music page (pages/index.tsx) and its cards: add a track, channels, now playing,
// progress, volume, dialogs, and the page header (audience.ts, title.ts). The queue and the
// lyrics have their own catalogues (queue.messages.ts, lyrics.messages.ts).
// Loaded by Node tests (audience.test.ts): runtime imports keep a relative path and their `.ts`.

import type { Catalog, Lang } from '../../lib/i18n/core.ts';
import { plural } from '../../lib/i18n/format.ts';
import type { LoopMode } from '../../lib/types';
import { shownName } from '../stats/locale.ts';

/** Requester names the bot stores in French ("Tableau de bord", "Administrateur"): stored data,
 *  shown translated (components/stats/locale.ts). */
export { DASHBOARD_REQUESTER } from '../stats/locale.ts';

const en = {
  page: {
    title: 'Music',
    /** Browser tab while a track plays. */
    tabPlaying: (title: string) => `♪ ${title} — Music`,
    tabIdle: (bot: string) => `Music — ${bot}`,
    loading: 'The minstrel is tuning his lute…',
    /** Before the channel name: "In <channel> with …". */
    inChannel: 'In ',
    connected: 'Connected to the server',
    offline: 'The bot is not connected to the TeamSpeak server',
  },
  audience: {
    /** Continuation of "In <channel>". */
    with: (names: string) => ` with ${names}`,
    nobodyListening: ', nobody listening yet',
    alone: ', alone for now',
    /** Beyond four names: "Arthur, Merlin, Perceval, and 2 others". */
    others: (shown: string, n: number) => `${shown}, and ${n} others`,
  },
  /** Kind of what was typed in the add box (title.ts, describeInput). */
  input: {
    youtubePlaylist: 'YouTube playlist',
    youtubeLink: 'YouTube link',
    spotifyList: 'Spotify playlist / album',
    spotifyTrack: 'Spotify track',
    appleList: 'Apple Music playlist / album',
    appleTrack: 'Apple Music track',
    soundcloudLink: 'SoundCloud link',
    directLink: 'Direct link',
    search: 'Search',
  },
  add: {
    title: 'Add',
    label: 'Link or search',
    placeholder: 'https://… or "artist title"',
    /** After the "Search" chip. */
    firstResult: 'the first result will be played.',
    recognized: 'Recognized source:',
    help: 'Track, video, album or whole playlist.',
    append: 'Add to queue',
    next: 'Play next',
    adding: 'Adding…',
    moreBefore: 'To import and keep YouTube, Spotify or Apple Music playlists: ',
    moreLink: 'Playlists',
    moreAfter: '.',
  },
  channels: {
    title: 'Channels',
    server: 'TeamSpeak server',
    online: (n: number) => plural('en', n, 'person online', 'people online'),
    offline: 'The bot is not connected to the server.',
    none: 'No visible channel.',
    botHere: 'The bot is here',
    home: 'Home',
    youHere: 'You are here',
    people: (n: number) => plural('en', n, 'person', 'people'),
    joinTitle: (name: string) => `Bring the bot to "${name}"`,
    join: 'Come here',
    /** Read after "Come here" by screen readers. */
    joinHidden: (name: string) => `: bring the bot to "${name}"`,
    present: (name: string) => `People in ${name}`,
    theBot: ' (the bot)',
  },
  now: {
    title: 'Now playing',
    status: { offline: 'Offline', silence: 'Silence', autoPaused: 'Auto-paused', paused: 'Paused', playing: 'Playing' },
    newTab: ' (opens a new tab)',
    requestedBy: 'Requested by ',
    idleTitle: 'The tavern is quiet',
    idleHint: 'Add a track to start the music.',
    shuffle: 'Shuffle the queue',
    stopLabel: 'Stop playback and clear the queue',
    stop: 'Stop',
    resumeLabel: 'Resume playback',
    pauseLabel: 'Pause',
    resume: 'Resume',
    pause: 'Pause',
    skipLabel: 'Next track',
    skip: 'Next',
    /** Take the current track out of the saved playlist it was queued from (`p`: its name). */
    dislike: (p: string) => `Remove from "${p}" and skip`,
    dislikeLabel: (p: string) => `Remove this track from the playlist "${p}" and skip it`,
    lyrics: 'Lyrics',
    repeat: 'Repeat',
    loops: {
      off: { label: 'Off', hint: 'No repeat' },
      track: { label: 'Track', hint: 'Repeat the current track' },
      queue: { label: 'Queue', hint: 'Repeat the whole queue' },
    } satisfies Record<LoopMode, { label: string; hint: string }>,
    upNext: 'Up next',
    repeated: 'repeated',
    stopTitle: 'Stop the music?',
    stopText: (queued: number) =>
      `Playback stops${queued > 0 ? ` and the queue (${plural('en', queued, 'track', 'tracks')}) is cleared` : ''}.`,
    stopConfirm: 'Stop',
  },
  progress: {
    label: 'Track progress',
    of: (pos: string, total: string) => `${pos} of ${total}`,
    elapsed: (pos: string) => `${pos} elapsed`,
    unknown: 'Unknown duration',
  },
  volume: {
    label: 'Volume',
    mute: 'Mute',
    unmute: 'Unmute',
    value: (v: number) => `${v}%`,
  },
  dialog: {
    cancel: 'Cancel',
    saving: 'Saving…',
  },
  /** Requester shown on a track: the name the bot stored for a password session is translated. */
  requester: (name: string) => shownName('en', name),
};

export type MusicMessages = typeof en;

const fr: MusicMessages = {
  page: {
    title: 'Musique',
    tabPlaying: (title) => `♪ ${title} — Musique`,
    tabIdle: (bot) => `Musique — ${bot}`,
    loading: 'Le ménestrel accorde son luth…',
    inChannel: 'Dans ',
    connected: 'Connecté au serveur',
    offline: 'Le bot n’est pas connecté au serveur TeamSpeak',
  },
  audience: {
    with: (names) => ` avec ${names}`,
    nobodyListening: ', personne à l’écoute pour l’instant',
    alone: ', seul pour l’instant',
    others: (shown, n) => `${shown} et ${n} autres`,
  },
  input: {
    youtubePlaylist: 'Playlist YouTube',
    youtubeLink: 'Lien YouTube',
    spotifyList: 'Playlist / album Spotify',
    spotifyTrack: 'Titre Spotify',
    appleList: 'Playlist / album Apple Music',
    appleTrack: 'Titre Apple Music',
    soundcloudLink: 'Lien SoundCloud',
    directLink: 'Lien direct',
    search: 'Recherche',
  },
  add: {
    title: 'Ajouter',
    label: 'Lien ou recherche',
    placeholder: 'https://… ou « artiste titre »',
    firstResult: 'le premier résultat sera joué.',
    recognized: 'Source reconnue :',
    help: 'Titre, vidéo, album ou playlist entière.',
    append: 'Ajouter à la file',
    next: 'Jouer ensuite',
    adding: 'Ajout en cours…',
    moreBefore: 'Pour importer et garder des playlists YouTube, Spotify ou Apple Music : ',
    moreLink: 'Playlists',
    moreAfter: '.',
  },
  channels: {
    title: 'Canaux',
    server: 'Serveur TeamSpeak',
    online: (n) => plural('fr', n, 'personne connectée', 'personnes connectées'),
    offline: 'Le bot n’est pas connecté au serveur.',
    none: 'Aucun canal visible.',
    botHere: 'Le bot est ici',
    home: 'Départ',
    youHere: 'Tu es ici',
    people: (n) => plural('fr', n, 'personne', 'personnes'),
    joinTitle: (name) => `Faire venir le bot dans « ${name} »`,
    join: 'Venir ici',
    joinHidden: (name) => ` : faire venir le bot dans « ${name} »`,
    present: (name) => `Présents dans ${name}`,
    theBot: ' (le bot)',
  },
  now: {
    title: 'En cours',
    status: { offline: 'Hors ligne', silence: 'Silence', autoPaused: 'Pause automatique', paused: 'En pause', playing: 'En lecture' },
    newTab: ' (ouvre un nouvel onglet)',
    requestedBy: 'Demandé par ',
    idleTitle: 'La taverne est calme',
    idleHint: 'Ajoute un titre pour lancer la musique.',
    shuffle: "Mélanger la file d'attente",
    stopLabel: 'Arrêter la lecture et vider la file',
    stop: 'Arrêter',
    resumeLabel: 'Reprendre la lecture',
    pauseLabel: 'Mettre en pause',
    resume: 'Reprendre',
    pause: 'Pause',
    skipLabel: 'Titre suivant',
    skip: 'Suivant',
    dislike: (p) => `Retirer de « ${p} » et passer`,
    dislikeLabel: (p) => `Retirer ce titre de la playlist « ${p} » et le passer`,
    lyrics: 'Paroles',
    repeat: 'Répétition',
    loops: {
      off: { label: 'Aucune', hint: 'Pas de répétition' },
      track: { label: 'Titre', hint: 'Répéter le titre en cours' },
      queue: { label: 'File', hint: "Répéter toute la file d'attente" },
    },
    upNext: 'Ensuite',
    repeated: 'répété',
    stopTitle: 'Arrêter la musique ?',
    stopText: (queued) =>
      `La lecture s'arrête${queued > 0 ? ` et la file d'attente (${plural('fr', queued, 'titre', 'titres')}) est vidée` : ''}.`,
    stopConfirm: 'Arrêter',
  },
  progress: {
    label: 'Progression du titre',
    of: (pos, total) => `${pos} sur ${total}`,
    elapsed: (pos) => `${pos} écoulées`,
    unknown: 'Durée inconnue',
  },
  volume: {
    label: 'Volume',
    mute: 'Couper le son',
    unmute: 'Rétablir le son',
    value: (v) => `${v} %`,
  },
  dialog: {
    cancel: 'Annuler',
    saving: 'Enregistrement…',
  },
  requester: (name) => shownName('fr', name),
};

export const messages: Catalog<MusicMessages> = { en, fr };

/** Texts of the Music page in `lang` (pure modules: audience.ts, title.ts). */
export function musicMessages(lang: Lang): MusicMessages {
  return messages[lang];
}
