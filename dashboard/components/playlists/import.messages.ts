// Texts of the import panel and of the "keep the queue" form (ImportPanel.tsx). Loaded by Node
// tests (messages.test.ts): runtime imports keep a relative path and their `.ts` extension.

import type { Catalog } from '../../lib/i18n/core.ts';
import { fmtNumber, plural } from '../../lib/i18n/format.ts';

const en = {
  /** Example link of each source (help and tooltips). */
  examples: {
    youtube: 'youtube.com/playlist?list=…',
    spotify: 'open.spotify.com/playlist/… or /album/…',
    apple: 'music.apple.com/…/playlist/… or /album/…',
    soundcloud: 'soundcloud.com/artist/sets/…',
  },
  /** Lines shown in turn while an import runs; `src`: the sources being read. */
  waitLines: [
    () => 'The bard unrolls the scrolls…',
    (src: string) => `A messenger gallops off to ${src}…`,
    () => 'The tracks drop one by one into the barrel…',
    () => 'Copying the tracks into the tavern ledger…',
    () => 'It is a long list, one more moment…',
  ] as ((src: string) => string)[],
  /** `src` when no source is known. */
  waitSomewhere: 'the nearby villages',
  chip: {
    notLink: 'Not a link',
    duplicate: 'Duplicate',
    imported: (source: string) => `${source} · already imported`,
    wholePlaylist: (source: string) => `${source} · whole playlist`,
    singleVideo: (source: string) => `${source} · single video`,
    singleTrack: (source: string) => `${source} · single track`,
  },
  /** Summary of the analysed links, for screen readers. */
  analysis: {
    valid: (n: number) => plural('en', n, 'valid link', 'valid links'),
    existing: (n: number) => `including ${n} already imported`,
    duplicates: (n: number) => plural('en', n, 'duplicate', 'duplicates'),
    ignored: (n: number) => plural('en', n, 'ignored line', 'ignored lines'),
  },
  running: (n: number) => `Importing ${plural('en', n, 'link', 'links')}. This can take up to half a minute.`,
  /** Parts of the end-of-import toast, joined with ", ". */
  done: {
    created: (n: number) => plural('en', n, 'playlist imported', 'playlists imported'),
    updated: (n: number) => plural('en', n, 'playlist updated', 'playlists updated'),
    partial: (n: number) => plural('en', n, 'incomplete list', 'incomplete lists'),
    failed: (n: number) => plural('en', n, 'failure', 'failures'),
    nothing: 'no link imported',
  },
  failed: 'Import failed.',
  title: 'Import',
  collapse: 'Collapse',
  importing: 'Importing…',
  add: 'Add',
  collapsedLead: 'YouTube, Spotify, Apple Music and SoundCloud playlists and albums.',
  lead: 'Paste one or more playlist or album links: the bard copies their tracks into the library.',
  sources: 'Accepted sources',
  disabled: 'Playlist import is disabled.',
  links: 'Links (one per line)',
  upTo: (n: number) => `Up to ${n} links at a time.`,
  recognized: 'Recognized links',
  videoInList: (n: number) =>
    n > 1
      ? `${n} YouTube links open a video inside a playlist: the whole playlists will be imported.`
      : 'This YouTube link opens a video inside a playlist: the whole playlist will be imported.',
  singleVideo: 'For a single video, remove "list=…" from the link.',
  tooMany: (max: number, extra: number) => `At most ${max} links per import: remove ${extra}.`,
  invalid: (n: number) =>
    n > 1
      ? `${n} lines are not recognized links: they will stay in the box after the import.`
      : 'One line is not a recognized link: it will stay in the box after the import.',
  name: 'Name',
  optional: '(optional)',
  namePlaceholder: { kept: 'Current name kept', original: 'Original name if empty', single: 'For a single link' },
  nameHint: {
    locked: (name: string, by: string | null) =>
      `Already in the library ("${name}"): only the bot administrators${by ? ` and ${by}, who added it,` : ''} can update it.`,
    existing: (name: string) => `Already in the library ("${name}"): the import updates its tracks, its name stays the same.`,
    single: 'Leave empty to keep the name of the original playlist.',
    several: 'With several links, each playlist keeps its original name.',
  },
  submitMany: (n: number) => `Import ${n} playlists`,
  update: 'Update',
  submit: 'Import',
  wait: 'Importing',
  linkCount: (n: number) => plural('en', n, 'link', 'links'),
  result: {
    title: 'Result',
    close: 'Close',
    created: 'Created',
    updated: 'Updated',
    failed: 'Failed',
    tracks: (n: number) => plural('en', n, 'track', 'tracks'),
    partial: 'Incomplete list: only some of the tracks could be read.',
    partialSpotify: ' Spotify did not let the rest be read this time: try again later with the resync button on its card.',
    limit: (n: number) => `Limit of ${n} tracks per playlist reached: the rest of the list was not imported.`,
    renameIgnored:
      'Already imported: only the tracks were updated, the chosen name was not applied (rename it from its card).',
    refreshed: 'Already imported: its tracks were refreshed.',
    error: 'import failed.',
    showLabel: (name: string) => `Show "${name}" in the library`,
    show: 'Show',
  },
  help: {
    summary: 'Which links are accepted?',
    /** YouTube paragraph, split around its code samples. */
    youtube: 'YouTube:',
    yt1: ' a link copied while listening (',
    or: ' or ',
    yt2: ') imports the whole playlist. For a single video, take its link without ',
    yt3: '. Automatic mixes (',
    yt4: ') only import the video.',
    https: 'The "https://" can be left out for these sites, and [URL] tags copied from TeamSpeak are removed.',
    update:
      'A link already imported just updates its playlist (its tracks; its name stays the same), if you added it or if you are an administrator. A link to a single track creates a one-track playlist. Private playlists cannot be read.',
  },
  saver: {
    /** What the bot saves: current track and queue. */
    text: (queued: number, current: boolean) => {
      const rest = queued === 0 ? '' : queued === 1 ? 'the queued track' : `the ${fmtNumber('en', queued)} queued tracks`;
      if (current && rest) return `Saves the current track and ${rest} as a new playlist.`;
      if (current) return 'Saves the current track as a new playlist.';
      if (rest) return `Saves ${rest} as a new playlist.`;
      return 'Nothing is playing and the queue is empty for now.';
    },
    saved: 'Queue saved.',
    failed: (name: string) => `Could not save "${name}".`,
    title: 'Keep the queue',
    nameLabel: 'New playlist name',
    placeholder: 'Playlist name',
    saving: 'Saving…',
    save: 'Save',
  },
};

export type ImportMessages = typeof en;

const fr: ImportMessages = {
  examples: {
    youtube: 'youtube.com/playlist?list=…',
    spotify: 'open.spotify.com/playlist/… ou /album/…',
    apple: 'music.apple.com/…/playlist/… ou /album/…',
    soundcloud: 'soundcloud.com/artiste/sets/…',
  },
  waitLines: [
    () => 'Le barde déroule les parchemins…',
    (src) => `Un messager file au galop vers ${src}…`,
    () => 'Les titres tombent un à un dans le tonneau…',
    () => 'Recopie des titres dans le registre de la taverne…',
    () => 'La liste est longue, encore un instant…',
  ],
  waitSomewhere: 'les villages voisins',
  chip: {
    notLink: 'Pas un lien',
    duplicate: 'Doublon',
    imported: (source) => `${source} · déjà importée`,
    wholePlaylist: (source) => `${source} · playlist entière`,
    singleVideo: (source) => `${source} · vidéo seule`,
    singleTrack: (source) => `${source} · titre seul`,
  },
  analysis: {
    valid: (n) => plural('fr', n, 'lien valide', 'liens valides'),
    existing: (n) => `dont ${n} déjà ${n > 1 ? 'importés' : 'importé'}`,
    duplicates: (n) => plural('fr', n, 'doublon', 'doublons'),
    ignored: (n) => plural('fr', n, 'ligne ignorée', 'lignes ignorées'),
  },
  running: (n) => `Import de ${plural('fr', n, 'lien', 'liens')} en cours. Cela peut prendre jusqu'à une demi-minute.`,
  done: {
    created: (n) => plural('fr', n, 'playlist importée', 'playlists importées'),
    updated: (n) => plural('fr', n, 'mise à jour', 'mises à jour'),
    partial: (n) => plural('fr', n, 'liste incomplète', 'listes incomplètes'),
    failed: (n) => plural('fr', n, 'échec', 'échecs'),
    nothing: 'aucun lien importé',
  },
  failed: 'Import impossible.',
  title: 'Importer',
  collapse: 'Replier',
  importing: 'Import en cours…',
  add: 'Ajouter',
  collapsedLead: 'Playlists et albums YouTube, Spotify, Apple Music, SoundCloud.',
  lead: "Colle un ou plusieurs liens de playlists ou d'albums : le barde en recopie les titres dans sa bibliothèque.",
  sources: 'Sources acceptées',
  disabled: "L'import de playlists est désactivé.",
  links: 'Liens (un par ligne)',
  upTo: (n) => `Jusqu’à ${n} liens à la fois.`,
  recognized: 'Liens reconnus',
  videoInList: (n) =>
    n > 1
      ? `${n} liens YouTube ouvrent une vidéo dans une playlist : ce sont les playlists entières qui seront importées.`
      : 'Ce lien YouTube ouvre une vidéo dans une playlist : c’est toute la playlist qui sera importée.',
  singleVideo: 'Pour une seule vidéo, retire « list=… » du lien.',
  tooMany: (max, extra) => `${max} liens au maximum par import : retire-en ${extra}.`,
  invalid: (n) =>
    n > 1
      ? `${n} lignes ne sont pas des liens reconnus : elles resteront dans la zone après l’import.`
      : 'Une ligne n’est pas un lien reconnu : elle restera dans la zone après l’import.',
  name: 'Nom',
  optional: '(facultatif)',
  namePlaceholder: { kept: 'Nom actuel conservé', original: 'Nom d’origine si vide', single: 'Pour un seul lien' },
  nameHint: {
    locked: (name, by) =>
      `Déjà dans la bibliothèque (« ${name} ») : seuls les administrateurs du bot${by ? ` et ${by}, qui l’a ajoutée,` : ''} peuvent la mettre à jour.`,
    existing: (name) => `Déjà dans la bibliothèque (« ${name} ») : l’import met ses titres à jour, son nom ne change pas.`,
    single: 'Laisse vide pour garder le nom de la playlist d’origine.',
    several: 'Avec plusieurs liens, chaque playlist garde son nom d’origine.',
  },
  submitMany: (n) => `Importer ${n} playlists`,
  update: 'Mettre à jour',
  submit: 'Importer',
  wait: 'Import en cours',
  linkCount: (n) => plural('fr', n, 'lien', 'liens'),
  result: {
    title: 'Résultat',
    close: 'Fermer',
    created: 'Créée',
    updated: 'Mise à jour',
    failed: 'Échec',
    tracks: (n) => plural('fr', n, 'titre', 'titres'),
    partial: 'Liste incomplète : seule une partie des titres a pu être lue.',
    partialSpotify:
      ' Spotify n’a pas laissé lire la suite cette fois : réessaie plus tard avec le bouton de resynchronisation de sa carte.',
    limit: (n) => `Limite de ${n} titres par playlist atteinte : la suite de la liste n’a pas été importée.`,
    renameIgnored:
      'Déjà importée : seuls les titres ont été mis à jour, le nom choisi n’a pas été appliqué (renomme-la depuis sa carte).',
    refreshed: 'Déjà importée : ses titres ont été rafraîchis.',
    error: 'import impossible.',
    showLabel: (name) => `Voir « ${name} » dans la bibliothèque`,
    show: 'Voir',
  },
  help: {
    summary: 'Quels liens sont acceptés ?',
    youtube: 'YouTube :',
    yt1: " un lien copié pendant l'écoute (",
    or: ' ou ',
    yt2: ') importe toute la playlist. Pour une seule vidéo, prends son lien sans ',
    yt3: '. Les mix automatiques (',
    yt4: ") n'importent que la vidéo.",
    https: 'Le « https:// » peut être omis pour ces sites, et les balises [URL] copiées depuis TeamSpeak sont retirées.',
    update:
      "Un lien déjà importé met simplement sa playlist à jour (ses titres ; son nom ne change pas), si tu l'as ajoutée ou si tu es administrateur. Un lien vers un seul titre crée une playlist d'un titre. Les playlists privées ne sont pas lisibles.",
  },
  saver: {
    text: (queued, current) => {
      const rest =
        queued === 0 ? '' : queued === 1 ? 'le titre de la file' : `les ${fmtNumber('fr', queued)} titres de la file`;
      if (current && rest) return `Enregistre le titre en cours et ${rest} comme nouvelle playlist.`;
      if (current) return 'Enregistre le titre en cours comme nouvelle playlist.';
      if (rest) return `Enregistre ${rest} comme nouvelle playlist.`;
      return 'Rien ne joue et la file est vide pour l’instant.';
    },
    saved: 'File enregistrée.',
    failed: (name) => `Enregistrement de « ${name} » impossible.`,
    title: "Garder la file d'attente",
    nameLabel: 'Nom de la nouvelle playlist',
    placeholder: 'Nom de la playlist',
    saving: 'Enregistrement…',
    save: 'Enregistrer',
  },
};

export const messages: Catalog<ImportMessages> = { en, fr };
