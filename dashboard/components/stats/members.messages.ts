// Texts of the members section of the Statistics page (measures, honorary titles, profile,
// leaderboard). Pure module: Node tests load it directly.

import type { Catalog } from '../../lib/i18n/core.ts';
import { fmtNumber, plural } from '../../lib/i18n/format.ts';

/** "de " / "d’" before a name: elided before a vowel or an h ("d’Arthur", "de Lancelot"). */
export function dePrefix(name: string): string {
  return /^[aeiouyhàâäéèêëîïôöùûüœæ]/i.test(name.trim()) ? 'd’' : 'de ';
}

/** Texts of a measure. `spoken` gets the value and, for durations, its displayed form. */
interface MetricTexts {
  label: string;
  short: string;
  spoken: (v: { n: number; time: string }) => string;
}

/** Texts of an honorary title: `unit` gets the big value's count, `phrase` its argument (a
 *  duration or a track title). */
interface HonorTexts {
  title: string;
  unit: (n: number) => string;
  phrase: (arg: string) => string;
}

type MetricKey = 'listened_secs' | 'requested' | 'requested_secs' | 'tracks_heard' | 'distinct_requested' | 'skips';
type HonorKey = 'auditeur' | 'dj' | 'fidele' | 'eclectique' | 'impatient' | 'raye';

const enMetrics: Record<MetricKey, MetricTexts> = {
  listened_secs: { label: 'Listening time', short: 'Listening', spoken: ({ time }) => `${time} of listening` },
  requested: { label: 'Tracks requested', short: 'Requested', spoken: ({ n }) => plural('en', n, 'track requested', 'tracks requested') },
  requested_secs: { label: 'Time requested', short: 'Duration', spoken: ({ time }) => `${time} of music requested` },
  tracks_heard: { label: 'Tracks heard', short: 'Heard', spoken: ({ n }) => plural('en', n, 'track heard', 'tracks heard') },
  distinct_requested: { label: 'Different tracks', short: 'Different', spoken: ({ n }) => plural('en', n, 'different track', 'different tracks') },
  skips: { label: 'Tracks skipped', short: 'Skipped', spoken: ({ n }) => plural('en', n, 'track skipped', 'tracks skipped') },
};

const enHonors: Record<HonorKey, HonorTexts> = {
  auditeur: { title: 'The biggest listener', unit: () => 'of listening', phrase: () => 'Always seated near the minstrel.' },
  dj: {
    title: 'The tavern DJ',
    unit: (n) => (n === 1 ? 'track requested' : 'tracks requested'),
    phrase: (time) => `${time} of music under their name.`,
  },
  fidele: { title: 'The faithful', unit: (n) => (n === 1 ? 'track heard' : 'tracks heard'), phrase: () => 'Never misses a song.' },
  eclectique: { title: 'The eclectic', unit: (n) => (n === 1 ? 'different track' : 'different tracks'), phrase: () => 'Never the same tune twice.' },
  impatient: { title: 'The impatient', unit: (n) => (n === 1 ? 'track skipped' : 'tracks skipped'), phrase: () => 'No time to wait for the chorus.' },
  raye: { title: 'The broken record', unit: () => 'the same track', phrase: (title) => `“${title}”, again and again.` },
};

/** Hidden start of the profile heading ("Profile of ", "Fiche de "): gets the name. */
type ProfileOf = (name: string) => string;

const en = {
  metrics: enMetrics,
  honors: enHonors,
  /** Big value of the broken record: "4 times". */
  times: (n: string) => `${n} times`,
  /** "Arthur and Merlin". */
  and: ' and ',
  tied: ' (tied)',
  ahead: (name: string, value: string) => `Ahead of ${name} (${value})`,
  viewProfile: 'View profile',
  /** Hidden end of "View profile": " of Arthur". */
  viewProfileOf: (name: string) => `of ${name}`,
  /** Hidden start of the profile heading. */
  profileOf: (() => 'Profile of ') as ProfileOf,
  rankLine: (ordinal: string, count: number, measure: string) => `${ordinal} of ${count} · ${measure}`,
  /** Rank for screen readers, before the name: "1st: ". */
  rankPrefix: (ordinal: string) => `${ordinal}: `,
  honorsLabel: 'Honorary titles',
  zeroListening: '0 min',
  shareOfTable: (p: string) => `${p} of all listening at the table`,
  notCounted: 'Not counted yet for this period',
  ofMusic: (time: string) => `${time} of music`,
  favorite: 'Favorite track',
  requestedTimes: (n: number) => (n === 1 ? 'requested once' : `requested ${n} times`),
  requestedNothing: 'Has not requested anything',
  favoriteSource: 'Favorite source',
  firstSeen: 'First seen',
  lastSeen: 'Last seen',
  title: 'Members',
  emptyNoPlays: 'Nobody came through the tavern door in this period. Try a longer period.',
  emptyDashboard: "No members found: the tracks of this period were started from the dashboard, with nobody in the bot's channel.",
  sortBy: 'Sort by',
  tableLabel: 'Members table',
  tableCaption: (measure: string) => `Members of the period, sorted by ${measure}. The header buttons change the sort.`,
  rank: 'Rank',
  member: 'Member',
  sub: (count: number, truncated: boolean, range: string) =>
    `${truncated ? `More than ${fmtNumber('en', count)} regulars` : plural('en', count, 'regular', 'regulars')} ${range ? `· ${range}` : ''}. Who listens, who requests, who skips…`,
  noListeningNote:
    "Each member's listening time has been counted since the bot update that introduced it: older plays have none. Until then, the ranking uses the tracks requested.",
  honorsAria: 'Honorary titles of the period',
  honorsTooMany: 'Too many people in this period to award the honorary titles: try a shorter period.',
  honorsNotEnough: 'Not enough plays yet to award titles in this period: come back after a few evenings.',
  leaderboard: 'Leaderboard',
  backToBoard: 'Back to the leaderboard',
  showAllTable: 'Show all numbers as a table',
  table: 'Table',
  listLabel: (measure: string) => `Leaderboard by ${measure}`,
  notCountedYet: 'not counted yet',
  showLess: 'Show less',
  showAll: (n: number) => `Show all ${n} members`,
  foot: "Listening time: the music actually played (pauses excluded) while you are in the bot's channel, with sound on, not marked away, and while the bot is allowed to talk; a muted microphone counts. Muting the bot for yourself alone is also excluded when the server lets the bot read connection details; only lowering the bot's volume in your own client stays invisible. Counted since the update that introduced it.",
  cutNote: (n: number, measure: string) =>
    `Only the top ${n} by ${measure} are listed: the other rankings only cover them, and honorary titles decided on another measure are not awarded. `,
  hintTable: 'The column headers change the sort.',
  hintWide: 'Hover or pick a member to see their profile.',
  hintNarrow: 'Tap a member to open their profile.',
  /** Relative time of the last visit. */
  minutesAgo: (n: number) => `${n}\u00a0min ago`,
  hoursAgo: (n: number) => `${n}\u00a0h ago`,
  /** Nicknames used before ("Arthur, Merlin"). */
  aka: (names: string) => `Other nicknames: ${names}`,
  /** Member known by a nickname only (older history, no TeamSpeak identity). */
  nicknameOnly: 'nickname only',
  /** On the card of such a member (administrators, and everyone when another member has the same name). */
  nicknameOnlyHint: 'Nickname only: older plays, with no TeamSpeak identity',
  /** After the name of such a member when another member has the same name (everyone but administrators). */
  olderPlays: 'older plays',
  /** In the merge dialog, to tell apart members with the same name. */
  alsoKnown: (names: string) => `also ${names}`,
  seenWhen: (when: string) => `seen ${when}`,
  sameAs: 'Same person as…',
  mergeTitle: (name: string) => `Merge ${name}`,
  mergeText: (name: string) =>
    `${name} and the member you choose will count as one, under the more recent nickname of the two. You can undo this.`,
  mergeLabel: 'Same person as',
  mergePlaceholder: 'Choose a member…',
  mergeSubmit: 'Merge',
};

export type MembersMessages = typeof en;

const fr: MembersMessages = {
  metrics: {
    listened_secs: { label: "Temps d'écoute", short: 'Écoute', spoken: ({ time }) => `${time} d'écoute` },
    requested: { label: 'Titres demandés', short: 'Demandés', spoken: ({ n }) => plural('fr', n, 'titre demandé', 'titres demandés') },
    requested_secs: { label: 'Durée demandée', short: 'Durée', spoken: ({ time }) => `${time} de musique demandée` },
    tracks_heard: { label: 'Titres entendus', short: 'Entendus', spoken: ({ n }) => plural('fr', n, 'titre entendu', 'titres entendus') },
    distinct_requested: { label: 'Titres différents', short: 'Différents', spoken: ({ n }) => plural('fr', n, 'titre différent', 'titres différents') },
    skips: { label: 'Titres passés', short: 'Passés', spoken: ({ n }) => plural('fr', n, 'titre passé', 'titres passés') },
  },
  honors: {
    auditeur: { title: 'Le plus grand auditeur', unit: () => "d'écoute", phrase: () => 'Toujours attablé près du ménestrel.' },
    dj: {
      title: 'Le DJ de la taverne',
      unit: (n) => (n > 1 ? 'titres demandés' : 'titre demandé'),
      phrase: (time) => `${time} de musique à son nom.`,
    },
    fidele: { title: 'Le fidèle', unit: (n) => (n > 1 ? 'titres entendus' : 'titre entendu'), phrase: () => 'Il ne rate pas une chanson.' },
    eclectique: { title: "L'éclectique", unit: (n) => (n > 1 ? 'titres différents' : 'titre différent'), phrase: () => 'Jamais deux fois le même air.' },
    impatient: { title: "L'impatient", unit: (n) => (n > 1 ? 'titres passés' : 'titre passé'), phrase: () => 'Pas le temps d’attendre le refrain.' },
    raye: { title: 'Le disque rayé', unit: () => 'le même titre', phrase: (title) => `Encore et toujours « ${title} ».` },
  },
  times: (n) => `${n} fois`,
  and: ' et ',
  tied: ' (ex æquo)',
  ahead: (name, value) => `Devant ${name} (${value})`,
  viewProfile: 'Voir la fiche',
  viewProfileOf: (name) => `${dePrefix(name)}${name}`,
  profileOf: (name) => `Fiche ${dePrefix(name)}`,
  rankLine: (ordinal, count, measure) => `${ordinal} sur ${count} · ${measure}`,
  rankPrefix: (ordinal) => `${ordinal} : `,
  honorsLabel: 'Titres honorifiques',
  zeroListening: '0 min',
  shareOfTable: (p) => `${p} de l'écoute de la tablée`,
  notCounted: 'Pas encore compté sur cette période',
  ofMusic: (time) => `${time} de musique`,
  favorite: 'Titre préféré',
  requestedTimes: (n) => `demandé ${plural('fr', n, 'fois', 'fois')}`,
  requestedNothing: "N'a rien demandé",
  favoriteSource: 'Source préférée',
  firstSeen: 'Première venue',
  lastSeen: 'Dernière venue',
  title: 'Les membres',
  emptyNoPlays: 'Personne n’a poussé la porte de la taverne sur cette période. Essaie une période plus longue.',
  emptyDashboard:
    'Aucun membre repéré : les titres de cette période ont été lancés depuis le tableau de bord, sans personne dans le canal du bot.',
  sortBy: 'Classer par',
  tableLabel: 'Tableau des membres',
  tableCaption: (measure) => `Membres de la période, classés par ${measure}. Les boutons des en-têtes changent le classement.`,
  rank: 'Rang',
  member: 'Membre',
  sub: (count, truncated, range) =>
    `${truncated ? `Plus de ${fmtNumber('fr', count)} habitués` : plural('fr', count, 'habitué', 'habitués')} ${range ? `· ${range}` : ''}. Qui écoute, qui demande, qui passe…`,
  noListeningNote:
    "Le temps d'écoute de chacun est compté depuis la mise à jour du bot qui l'a introduit : les écoutes plus anciennes n'en ont pas. En attendant, le classement se fait sur les titres demandés.",
  honorsAria: 'Titres honorifiques de la période',
  honorsTooMany: 'Trop de monde sur cette période pour départager les titres honorifiques : essaie une période plus courte.',
  honorsNotEnough: 'Pas encore assez d’écoutes pour décerner des titres sur cette période : reviens après quelques soirées.',
  leaderboard: 'Le classement',
  backToBoard: 'Revenir au classement',
  showAllTable: 'Voir tous les chiffres en tableau',
  table: 'Tableau',
  listLabel: (measure) => `Classement par ${measure}`,
  notCountedYet: 'pas encore compté',
  showLess: 'Réduire',
  showAll: (n) => `Voir les ${n} membres`,
  foot: "Temps d'écoute : la musique réellement jouée (pauses exclues) pendant qu'on est dans le canal du bot, le son non coupé, sans être marqué absent, et que le bot a le droit de parler ; le micro coupé compte. Mettre le bot en sourdine pour soi seul est aussi exclu quand le serveur autorise le bot à lire les informations de connexion ; seule la baisse du volume du bot dans son propre client reste invisible. Compté depuis la mise à jour qui l'a introduit.",
  cutNote: (n, measure) =>
    `Seuls les ${n} premiers au classement par ${measure} sont listés : les autres classements ne portent que sur eux, et les titres honorifiques qui se jouent sur une autre mesure ne sont pas décernés. `,
  hintTable: 'Les en-têtes de colonne changent le classement.',
  hintWide: 'Survole ou choisis un membre pour voir sa fiche.',
  hintNarrow: 'Touche un membre pour ouvrir sa fiche.',
  minutesAgo: (n) => `il y a ${n}\u00a0min`,
  hoursAgo: (n) => `il y a ${n}\u00a0h`,
  aka: (names) => `Autres pseudos : ${names}`,
  nicknameOnly: 'pseudo seul',
  nicknameOnlyHint: 'Pseudo seul : anciennes écoutes, sans identité TeamSpeak',
  olderPlays: 'anciennes écoutes',
  alsoKnown: (names) => `aussi ${names}`,
  seenWhen: (when) => `vu ${when}`,
  sameAs: 'Même personne que…',
  mergeTitle: (name) => `Fusionner ${name}`,
  mergeText: (name) =>
    `${name} et le membre choisi compteront comme un seul, sous le plus récent de leurs pseudos. Tu pourras les séparer plus tard.`,
  mergeLabel: 'Même personne que',
  mergePlaceholder: 'Choisis un membre…',
  mergeSubmit: 'Fusionner',
};

export const messages: Catalog<MembersMessages> = { en, fr };
