// Texts of the Statistics page (page, charts, tiles, sources, recent plays, chronicle, podium).
// The members section and the blind test hall of fame have their own catalogues
// (members.messages.ts, leaderboard.messages.ts). Pure module: Node tests load it directly.

import type { Catalog } from '../../lib/i18n/core.ts';
import { fmtNumber, plural } from '../../lib/i18n/format.ts';

/** Piece of a sentence: plain text, bold (`b`) or a quoted title (`q`, quotes included). */
export type Seg = string | { b: string } | { q: string };

const en = {
  video: {
    category: 'Activity', music: 'Music', title: 'Video', people: 'Video by member', member: 'Member',
    streams: 'Streams', viewers: 'Unique viewers', watched: 'Streams watched', watched_secs: 'Watch time',
    started: 'Streams started', started_secs: 'Time streamed', total: 'Total watch time', breakdown: 'Watch time by platform',
    note: 'Counted when a stream ends, from video sent to each viewer. A shared dashboard login has no named host.',
    empty: 'No streams recorded in this period.', action: 'Open video', cut: 'Showing the top 200 members by watch time.',
  },
  common: {
    retry: 'Retry',
    cancel: 'Cancel',
    clearing: 'Clearing…',
    table: 'Table',
    showLess: 'Show less',
    showAll: (n: number) => `Show all ${n}`,
    tableOf: (title: string) => `Table: ${title}`,
    rank: 'Rank',
    track: 'Track',
    plays: 'Plays',
    share: 'Share',
    listening: 'Listening',
    source: 'Source',
    /** "12 plays". */
    playCount: (n: number) => plural('en', n, 'play', 'plays'),
    /** "3 h 05 listened". */
    ofListening: (time: string) => `${time} listened`,
    /** "12% of plays". */
    ofPlays: (p: string) => `${p} of plays`,
    noPlays: 'No plays',
    /** Rank for screen readers, before the name: "1st: ". */
    rankPrefix: (ordinal: string) => `${ordinal}: `,
  },
  partial: { day: 'partial day', week: 'partial week', month: 'partial month' },
  periods: {
    legend: 'Period',
    '7': { label: '7 d', long: 'Last 7 days' },
    '30': { label: '30 d', long: 'Last 30 days' },
    '90': { label: '90 d', long: 'Last 90 days' },
    '365': { label: '1 yr', long: 'Last twelve months' },
    '3650': { label: 'All', long: 'Since the start' },
  },
  page: {
    title: 'Statistics',
    sub: "Music, video and member activity in the tavern.",
    since: (date: string) => `Since ${date}`,
    range: (from: string, to: string) => `From ${from} to ${to}`,
    statsUnavailable: 'Statistics unavailable.',
    boardUnavailable: 'Leaderboard unavailable.',
    boardReset: 'Leaderboard reset.',
    statsReset: 'Statistics reset.',
    updating: 'Updating',
    loadFailed: 'Could not load the statistics.',
    previousPeriod: ' The numbers shown are from the previous period.',
    loading: 'Leafing through the ledger',
    emptyTitle: 'The ledger is still blank',
    emptyBefore:
      'Every track played here goes into the ledger: listening time, peak hours, favorite tracks and tavern regulars. Play a first tune from the Music page, or with ',
    emptyAfter: ' in TeamSpeak.',
    emptyAction: 'Play a track',
    capNote: (n: string) => `Charts and the day × hour map use the last ${n} plays; key figures and rankings cover the whole period.`,
    podiumHeading: 'The hit stage',
    podiumList: 'The three most played tracks',
    topTitle: 'Top tracks',
    topSub: (total: number) => `The most played, out of ${plural('en', total, 'play', 'plays')}.`,
    recentTitle: 'Recent plays',
    recentSub: (n: number) => `The last ${plural('en', n, 'track', 'tracks')}, across all periods.`,
    recentNone: 'No recent plays.',
    resetTitle: 'Reset',
    resetText: 'Clears the entire music and video history (a backup copy is kept on the server). Playlists and settings are not affected.',
    resetConfirm: 'Confirm the reset',
    resetYes: 'Yes, clear everything',
    resetButton: 'Reset',
    /** Notice for those who may merge members, when the bot suggests merges (Settings). */
    suggestionsNotice: (n: number) =>
      n === 1 ? '1 older nickname could belong to a member.' : `${fmtNumber('en', n)} older nicknames could belong to members.`,
    suggestionsLink: (n: number): string => (n === 1 ? 'Review it in Settings' : 'Review them in Settings'),
  },
  chart: {
    backToChart: 'Back to the chart',
    showTable: 'Show the values as a table',
    emptyLine1: 'Nothing was played in this period.',
    emptyLine2: 'Try a longer period.',
  },
  kpi: {
    played: 'Tracks played',
    perDay: (x: string) => `about\u00a0${x} per day`,
    sinceStart: (x: string) => `${x} since the start`,
    music: 'Music played',
    silence: 'Complete silence',
    repertoire: 'Repertoire',
    distinctSpoken: (n: number) => plural('en', n, 'different track', 'different tracks'),
    distinctAll: (plays: string) => `different tracks, out of ${plays} plays`,
    distinctPeriod: (all: string) => `different tracks · ${all} since the start`,
    listeners: 'Listeners',
    musicLovers: 'Music lovers',
    listenersRequesting: (n: number, exact: boolean) => `of whom ${exact ? '' : 'at least '}${fmtNumber('en', n)} requested tracks`,
    membersRequesting: (n: number) => `${plural('en', n, 'member', 'members')} requested tracks`,
    noneRequested: 'none requested anything',
    perPerson: (n: number) => `about ${plural('en', n, 'track', 'tracks')} each`,
    nobodyYet: 'Nobody yet',
    skipped: 'Tracks skipped',
    failures: (n: number) => `${fmtNumber('en', n)} failure${n === 1 ? '' : 's'}`,
    /** Big value of a duration, as (number, unit) chunks. */
    durationParts: (d: number, h: number, m: number): [string, string][] => {
      if (d > 0) return [[fmtNumber('en', d), 'd'], [String(h), 'h']];
      if (h > 0) return [[String(h), 'h'], [String(m).padStart(2, '0'), 'm']];
      return [[String(m), 'min']];
    },
    /** The same duration, spelled out for screen readers. */
    durationText: (d: number, h: number, m: number) => {
      if (d > 0) return `${plural('en', d, 'day', 'days')} and ${plural('en', h, 'hour', 'hours')}`;
      if (h > 0) return `${plural('en', h, 'hour', 'hours')} and ${plural('en', m, 'minute', 'minutes')}`;
      return plural('en', m, 'minute', 'minutes');
    },
    /** Short duration: "42 min", "3 h 5 min". */
    shortDuration: (h: number, m: number) => (h > 0 ? `${h}\u00a0h\u00a0${m}\u00a0min` : `${m}\u00a0min`),
  },
  daily: {
    day: { title: 'Listening per day', per: 'per day', col: 'Day' },
    week: { title: 'Listening per week', per: 'per week', col: 'Week' },
    month: { title: 'Listening per month', per: 'per month', col: 'Month' },
    partialEnd: (name: string) => `${name}, in progress`,
    partialStart: (name: string) => `${name}, start of period`,
    summary: (per: string, first: string, last: string, peak: { plays: number; long: string } | null, mean: string) =>
      `Columns: plays ${per}, from ${first} to ${last}. ` +
      (peak ? `Maximum: ${plural('en', peak.plays, 'play', 'plays')}, ${peak.long}. ` : '') +
      `Average: ${mean} ${per}. Left and right arrows to browse.`,
    noListening: 'no listening',
    sub: (per: string, total: number) => `Plays ${per}, ${plural('en', total, 'play', 'plays')} in total.`,
    live: (long: string, plays: number, rest: string) => `${long}: ${plural('en', plays, 'play', 'plays')}, ${rest}.`,
    mean: (mean: string, per: string) => `average: ${mean} ${per}`,
  },
  heat: {
    title: 'Listening days and hours',
    /** Width of the hour labels when the hours are the rows (narrow screens). */
    hourAxisWidth: 52,
    sub: (day: string, hours: string, plays: number) => `Peak hour: ${day} ${hours} (${plural('en', plays, 'play', 'plays')}).`,
    tableLabel: 'Table: plays by weekday and hour',
    day: 'Day',
    total: 'Total',
    map: (peak: string | null) => `Map of plays by weekday and hour. ${peak ?? ''} Arrows to browse the cells.`,
    mapPeak: (day: string, hours: string) => `Peak on ${day} ${hours}.`,
    live: (day: string, hours: string, plays: number) => `${day}, ${hours}: ${plural('en', plays, 'play', 'plays')}.`,
    none: 'none',
  },
  sources: {
    labels: { youtube: 'YouTube', apple: 'Apple Music', spotify: 'Spotify', soundcloud: 'SoundCloud', autre: 'Other' },
    title: 'Sources',
    lead: (label: string, p: string) => `${label} provides ${p} of plays.`,
    bar: (list: string) => `Plays by source: ${list}. Left and right arrows to browse.`,
    live: (label: string, plays: number, p: string, time: string) => `${label}: ${plural('en', plays, 'play', 'plays')}, ${p}, ${time} of listening.`,
    playsHidden: ' plays',
  },
  ranked: {
    /** Plays read after the number, for screen readers. */
    playsWord: (n: number): string => (n === 1 ? 'play' : 'plays'),
    hiddenTime: (p: string) => ` of listening, ${p} of plays`,
  },
  recent: {
    end: { fini: 'Finished', passe: 'Skipped', arret: 'Stopped', echec: 'Failed' },
    unknown: 'Unknown',
    justNow: 'just now',
    minutesAgo: (n: number) => `${n}\u00a0min ago`,
    hoursAgo: (n: number) => `${n}\u00a0h ago`,
    caption: (n: number) => `The last ${plural('en', n, 'play', 'plays')}, across all periods`,
    when: 'When',
    requestedBy: 'Requested by',
    duration: 'Duration',
    outcome: 'Outcome',
    skippedBy: (name: string) => ` by ${name}`,
  },
  chronicle: {
    title: "The town crier's gazette",
    theBot: 'the bot',
    sinceFirst: (date: string) => `Since the first tune, on ${date}`,
    sinceStart: 'Since the start',
    lastYear: 'Over the last twelve months',
    lastDays: (n: number) => `Over the last ${n} days`,
    tracks: (n: number) => plural('en', n, 'track', 'tracks'),
    played: (opening: string, who: string, tracks: string, time: string, perDay: string): Seg[] => [
      `${opening}, ${who} played `,
      { b: tracks },
      ' for ',
      { b: time },
      ` of listening, about ${perDay} per day.`,
    ],
    nothing: (opening: string) => `${opening}, no track was played: the stage stayed empty. Older news awaits you over a longer period.`,
    plays: (n: number) => plural('en', n, 'play', 'plays'),
    peakWhen: (day: string, hour: string) => `on ${day} around ${hour}`,
    busiest: (g: 'day' | 'week' | 'month', phrase: string, plays: string, when: string | null): Seg[] => [
      `The busiest ${g} was `,
      { b: phrase },
      `, with ${plays}`,
      ...(when ? ['; the peak hour falls ', { b: when }] : []),
      '.',
    ],
    times: (n: number) => (n === 1 ? 'once' : `${fmtNumber('en', n)} times`),
    favorite: (title: string, times: string): Seg[] => ['The favorite track is ', { q: `“${title}”` }, `, played ${times}.`],
    requests: (n: number) => plural('en', n, 'request', 'requests'),
    lovers: (n: number) => plural('en', n, 'music lover', 'music lovers'),
    fan: (name: string, requests: string, among: string | null): Seg[] => [
      ' ',
      { b: name },
      ` is the top requester with ${requests}`,
      among ? `, among ${among}` : '',
      '.',
    ],
    listeners: (n: number) => plural('en', n, 'listener', 'listeners'),
    heard: (listeners: string, time: string, ear: { name: string; time: string } | null): Seg[] => [
      `At the table, ${listeners} heard `,
      { b: time },
      ' of music in total (each counted separately)',
      ...(ear ? ['; ', { b: ear.name }, ` stayed the longest, with ${ear.time}`] : []),
      '.',
    ],
    source: (label: string, p: string): Seg[] => [{ b: label }, ` provides ${p} of plays. `],
    skipped: (n: number, p: string) => `${plural('en', n, 'track was', 'tracks were')} skipped before the end (${p}).`,
    noSkip: 'No track was skipped before the end.',
    failed: (n: number) => ` ${plural('en', n, 'play', 'plays')} failed.`,
    seal: (date: string, time: string) => `Written on ${date} at ${time}.`,
  },
  podium: {
    places: ['First', 'Second', 'Third'],
    tied: (place: string) => `${place} (tied)`,
    placePrefix: (place: string) => `${place}: `,
    vacant: 'Empty place',
  },
};

export type StatsMessages = typeof en;

const fr: StatsMessages = {
  video: {
    category: 'Activité', music: 'Musique', title: 'Vidéo', people: 'Vidéo par membre', member: 'Membre',
    streams: 'Lives', viewers: 'Spectateurs uniques', watched: 'Lives regardés', watched_secs: 'Temps de visionnage',
    started: 'Lives lancés', started_secs: 'Temps de diffusion', total: 'Visionnage cumulé', breakdown: 'Visionnage par plateforme',
    note: 'Le bot compte les images envoyées à chaque spectateur et enregistre les durées à la fin du live. Les lives lancés avec le mot de passe partagé restent sans auteur.',
    empty: 'Aucun live enregistré sur cette période.', action: 'Ouvrir la vidéo', cut: 'Les 200 premiers membres par temps de visionnage sont affichés.',
  },
  common: {
    retry: 'Réessayer',
    cancel: 'Annuler',
    clearing: 'Effacement…',
    table: 'Tableau',
    showLess: 'Réduire',
    showAll: (n) => `Voir les ${n}`,
    tableOf: (title) => `Tableau : ${title}`,
    rank: 'Rang',
    track: 'Titre',
    plays: 'Lectures',
    share: 'Part',
    listening: 'Écoute',
    source: 'Source',
    playCount: (n) => plural('fr', n, 'lecture', 'lectures'),
    ofListening: (time) => `${time} d'écoute`,
    ofPlays: (p) => `${p} des lectures`,
    noPlays: 'Aucune lecture',
    rankPrefix: (ordinal) => `${ordinal} : `,
  },
  partial: { day: 'jour partiel', week: 'semaine partielle', month: 'mois partiel' },
  periods: {
    legend: 'Période',
    '7': { label: '7 j', long: '7 derniers jours' },
    '30': { label: '30 j', long: '30 derniers jours' },
    '90': { label: '90 j', long: '90 derniers jours' },
    '365': { label: '1 an', long: 'Douze derniers mois' },
    '3650': { label: 'Tout', long: 'Depuis le début' },
  },
  page: {
    title: 'Statistiques',
    sub: 'Musique, vidéo et activité des membres de la taverne.',
    since: (date) => `Depuis le ${date}`,
    range: (from, to) => `Du ${from} au ${to}`,
    statsUnavailable: 'Statistiques indisponibles.',
    boardUnavailable: 'Classement indisponible.',
    boardReset: 'Classement remis à zéro.',
    statsReset: 'Statistiques remises à zéro.',
    updating: 'Mise à jour',
    loadFailed: 'Impossible de lire les statistiques.',
    previousPeriod: ' Les chiffres affichés sont ceux de la période précédente.',
    loading: 'On feuillette le registre',
    emptyTitle: 'Le registre est encore vierge',
    emptyBefore:
      "Chaque titre joué ici sera noté au registre : temps d'écoute, heures de pointe, titres favoris et habitués de la taverne. Lance un premier air depuis la page Musique, ou avec ",
    emptyAfter: ' dans TeamSpeak.',
    emptyAction: 'Lancer un titre',
    capNote: (n) =>
      `Graphiques et carte jour × heure calculés sur les ${n} dernières lectures ; les chiffres clés et les classements portent sur toute la période.`,
    podiumHeading: "L'estrade des tubes",
    podiumList: 'Les trois titres les plus joués',
    topTitle: 'Top des titres',
    topSub: (total) => `Les plus joués, sur ${fmtNumber('fr', total)} lectures.`,
    recentTitle: 'Dernières écoutes',
    recentSub: (n) => `Les ${n} derniers titres, toutes périodes confondues.`,
    recentNone: 'Aucune écoute récente.',
    resetTitle: 'Remise à zéro',
    resetText:
      "Efface tout l’historique de musique et de vidéo (une copie de sauvegarde est gardée sur le serveur). Les playlists et les réglages ne sont pas touchés.",
    resetConfirm: 'Confirmer la remise à zéro',
    resetYes: 'Oui, tout effacer',
    resetButton: 'Remettre à zéro',
    suggestionsNotice: (n) =>
      n === 1 ? '1 ancien pseudo pourrait appartenir à un membre.' : `${fmtNumber('fr', n)} anciens pseudos pourraient appartenir à des membres.`,
    suggestionsLink: (n) => (n === 1 ? 'Le vérifier dans les réglages' : 'Les vérifier dans les réglages'),
  },
  chart: {
    backToChart: 'Revenir au graphique',
    showTable: 'Voir les valeurs en tableau',
    emptyLine1: "Rien n'a été joué sur cette période.",
    emptyLine2: 'Essaie une période plus longue.',
  },
  kpi: {
    played: 'Titres joués',
    perDay: (x) => `env.\u00a0${x} par jour`,
    sinceStart: (x) => `${x} depuis le début`,
    music: 'Musique jouée',
    silence: 'Silence complet',
    repertoire: 'Répertoire',
    distinctSpoken: (n) => plural('fr', n, 'titre différent', 'titres différents'),
    distinctAll: (plays) => `titres différents, sur ${plays} lectures`,
    distinctPeriod: (all) => `titres différents · ${all} depuis le début`,
    listeners: 'Auditeurs',
    musicLovers: 'Mélomanes',
    listenersRequesting: (n, exact) => `dont ${exact ? '' : 'au moins '}${plural('fr', n, 'a demandé', 'ont demandé')} des titres`,
    membersRequesting: (n) => `${plural('fr', n, 'membre a', 'membres ont')} demandé des titres`,
    noneRequested: 'aucun n’a rien demandé',
    perPerson: (n) => `env.\u00a0${plural('fr', n, 'titre', 'titres')} chacun`,
    nobodyYet: 'Personne encore',
    skipped: 'Titres passés',
    failures: (n) => `${fmtNumber('fr', n)} échec${n > 1 ? 's' : ''}`,
    durationParts: (d, h, m) => {
      if (d > 0) return [[fmtNumber('fr', d), 'j'], [String(h), 'h']];
      if (h > 0) return [[String(h), 'h'], [String(m).padStart(2, '0'), '']];
      return [[String(m), 'min']];
    },
    durationText: (d, h, m) => {
      if (d > 0) return `${d} jours et ${h} heures`;
      if (h > 0) return `${h} heure${h > 1 ? 's' : ''} et ${m} minute${m > 1 ? 's' : ''}`;
      return `${m} minute${m > 1 ? 's' : ''}`;
    },
    shortDuration: (h, m) => (h > 0 ? `${h}\u00a0h\u00a0${String(m).padStart(2, '0')}` : `${m}\u00a0min`),
  },
  daily: {
    day: { title: 'Écoute par jour', per: 'par jour', col: 'Jour' },
    week: { title: 'Écoute par semaine', per: 'par semaine', col: 'Semaine' },
    month: { title: 'Écoute par mois', per: 'par mois', col: 'Mois' },
    partialEnd: (name) => `${name}, en cours`,
    partialStart: (name) => `${name}, début de période`,
    summary: (per, first, last, peak, mean) =>
      `Colonnes : lectures ${per}, de ${first} à ${last}. ` +
      (peak ? `Maximum : ${plural('fr', peak.plays, 'lecture', 'lectures')}, ${peak.long}. ` : '') +
      `Moyenne : ${mean} ${per}. Flèches gauche et droite pour parcourir.`,
    noListening: "pas d'écoute",
    sub: (per, total) => `Lectures ${per}, sur ${plural('fr', total, 'lecture', 'lectures')} au total.`,
    live: (long, plays, rest) => `${long} : ${plural('fr', plays, 'lecture', 'lectures')}, ${rest}.`,
    mean: (mean, per) => `moyenne : ${mean} ${per}`,
  },
  heat: {
    title: "Jours et heures d'écoute",
    hourAxisWidth: 40,
    sub: (day, hours, plays) => `Heure de pointe : le ${day} ${hours} (${plural('fr', plays, 'lecture', 'lectures')}).`,
    tableLabel: 'Tableau : lectures par jour de la semaine et par heure',
    day: 'Jour',
    total: 'Total',
    map: (peak) => `Carte des lectures par jour de la semaine et par heure. ${peak ?? ''} Flèches pour parcourir les cases.`,
    mapPeak: (day, hours) => `Pointe le ${day} ${hours}.`,
    live: (day, hours, plays) => `${day}, ${hours} : ${plural('fr', plays, 'lecture', 'lectures')}.`,
    none: 'aucune',
  },
  sources: {
    labels: { youtube: 'YouTube', apple: 'Apple Music', spotify: 'Spotify', soundcloud: 'SoundCloud', autre: 'Autre' },
    title: 'Sources',
    lead: (label, p) => `${label} fournit ${p} des lectures.`,
    bar: (list) => `Répartition des lectures par source : ${list}. Flèches gauche et droite pour parcourir.`,
    live: (label, plays, p, time) => `${label} : ${plural('fr', plays, 'lecture', 'lectures')}, ${p}, ${time} d'écoute.`,
    playsHidden: ' lectures',
  },
  ranked: {
    playsWord: (n) => (n > 1 ? 'lectures' : 'lecture'),
    hiddenTime: (p) => ` d'écoute, ${p} des lectures`,
  },
  recent: {
    end: { fini: 'Terminé', passe: 'Passé', arret: 'Arrêté', echec: 'Échec' },
    unknown: 'Inconnue',
    justNow: "à l'instant",
    minutesAgo: (n) => `il y a ${n}\u00a0min`,
    hoursAgo: (n) => `il y a ${n}\u00a0h`,
    caption: (n) => `Les ${n} dernières écoutes, toutes périodes confondues`,
    when: 'Quand',
    requestedBy: 'Demandé par',
    duration: 'Durée',
    outcome: 'Issue',
    skippedBy: (name) => ` par ${name}`,
  },
  chronicle: {
    title: 'La gazette du crieur',
    theBot: 'le bot',
    sinceFirst: (date) => `Depuis le premier air, le ${date}`,
    sinceStart: 'Depuis le début',
    lastYear: 'Durant les douze derniers mois',
    lastDays: (n) => `Durant les ${n} derniers jours`,
    tracks: (n) => plural('fr', n, 'titre', 'titres'),
    played: (opening, who, tracks, time, perDay) => [
      `${opening}, ${who} a joué `,
      { b: tracks },
      ' pour ',
      { b: time },
      ` d'écoute, soit environ ${perDay} par jour.`,
    ],
    nothing: (opening) =>
      `${opening}, aucun titre n'a été joué : la scène est restée vide. Les nouvelles plus anciennes t'attendent sur une période plus longue.`,
    plays: (n) => plural('fr', n, 'lecture', 'lectures'),
    peakWhen: (day, hour) => `le ${day} vers ${hour}`,
    busiest: (g, phrase, plays, when) => [
      `${{ day: 'Le jour le plus animé fut', week: 'La semaine la plus animée fut', month: 'Le mois le plus animé fut' }[g]} `,
      { b: phrase },
      `, avec ${plays}`,
      ...(when ? [" ; l'heure de pointe tombe ", { b: when }] : []),
      '.',
    ],
    times: (n) => plural('fr', n, 'fois', 'fois'),
    favorite: (title, times) => ['Le titre favori est ', { q: `« ${title} »` }, `, joué ${times}.`],
    requests: (n) => plural('fr', n, 'demande', 'demandes'),
    lovers: (n) => plural('fr', n, 'mélomane', 'mélomanes'),
    fan: (name, requests, among) => [' ', { b: name }, ` est le plus gros demandeur avec ${requests}`, among ? `, parmi ${among}` : '', '.'],
    listeners: (n) => plural('fr', n, 'auditeur a', 'auditeurs ont'),
    heard: (listeners, time, ear) => [
      `Côté tablée, ${listeners} écouté `,
      { b: time },
      ' de musique en tout (chacun compté à part)',
      ...(ear ? [' ; ', { b: ear.name }, ` est resté le plus longtemps à l'écoute, avec ${ear.time}`] : []),
      '.',
    ],
    source: (label, p) => [{ b: label }, ` fournit ${p} des lectures. `],
    skipped: (n, p) => `${plural('fr', n, 'titre a été passé', 'titres ont été passés')} avant la fin (${p}).`,
    noSkip: "Aucun titre n'a été passé avant la fin.",
    failed: (n) => ` ${plural('fr', n, 'lecture a échoué', 'lectures ont échoué')}.`,
    seal: (date, time) => `Écrit le ${date} à ${time}.`,
  },
  podium: {
    places: ['Premier', 'Deuxième', 'Troisième'],
    tied: (place) => `${place} ex æquo`,
    placePrefix: (place) => `${place} : `,
    vacant: 'Place libre',
  },
};

export const messages: Catalog<StatsMessages> = { en, fr };
