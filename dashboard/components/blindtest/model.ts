// Rules and texts of the Blind test page: launch bounds, game nickname, labels of the items to
// guess, guess notifications, end-of-game summary, in the viewer's language. Pure functions
// (tested by model.test.ts under Node): runtime imports keep their `.ts` extension.

import type { Lang } from '../../lib/i18n/core.ts';
import { fmtNumber, isPlural } from '../../lib/i18n/format.ts';
import { ordinal, shownName } from '../stats/locale.ts';
import { messages } from './messages.ts';
import type {
  BlindPhase,
  BlindPlayer,
  BlindReveal,
  BlindSlot,
  BlindStanding,
  BlindStartBody,
  BlindView,
  GuessFound,
  PlaylistSummary,
  SlotKind,
} from '../../lib/types';

// ---------- Launch ----------

export interface Limit {
  min: number;
  max: number;
  def: number;
}

/** Bounds of a game's settings (also checked by the bot). */
export const LIMITS = {
  rounds: { min: 3, max: 30, def: 10 },
  round_secs: { min: 10, max: 60, def: 30 },
  reveal_secs: { min: 3, max: 15, def: 5 },
  lobby_secs: { min: 0, max: 300, def: 120 },
} as const satisfies Record<string, Limit>;

export type SettingKey = keyof typeof LIMITS;

/** Maximum number of playlists a game can draw from. */
export const MAX_PLAYLISTS = 20;

/** Clamps an entered value to its bounds (integer; default value if unreadable). */
export function clampSetting(key: SettingKey, v: unknown): number {
  const l: Limit = LIMITS[key];
  const n = typeof v === 'number' ? v : typeof v === 'string' && v.trim() !== '' ? Number(v) : NaN;
  if (!Number.isFinite(n)) return l.def;
  return Math.min(l.max, Math.max(l.min, Math.round(n)));
}

/** Settings of the launch form. */
export interface LaunchPrefs {
  rounds: number;
  round_secs: number;
  reveal_secs: number;
  lobby_secs: number;
  playlists: string[];
}

export const DEFAULT_PREFS: LaunchPrefs = {
  rounds: LIMITS.rounds.def,
  round_secs: LIMITS.round_secs.def,
  reveal_secs: LIMITS.reveal_secs.def,
  lobby_secs: LIMITS.lobby_secs.def,
  playlists: [],
};

const PLAYLIST_ID = /^[0-9a-f]{12}$/;

/** Reads back the settings kept in the browser (JSON text), clamped; defaults if unreadable. */
export function readPrefs(raw: string | null): LaunchPrefs {
  let o: Record<string, unknown> = {};
  try {
    const v: unknown = raw ? JSON.parse(raw) : null;
    if (v && typeof v === 'object' && !Array.isArray(v)) o = v as Record<string, unknown>;
  } catch {
    /* damaged text: defaults */
  }
  const ids = Array.isArray(o.playlists) ? o.playlists.filter((x): x is string => typeof x === 'string' && PLAYLIST_ID.test(x)) : [];
  return {
    rounds: clampSetting('rounds', o.rounds),
    round_secs: clampSetting('round_secs', o.round_secs),
    reveal_secs: clampSetting('reveal_secs', o.reveal_secs),
    lobby_secs: clampSetting('lobby_secs', o.lobby_secs),
    playlists: [...new Set(ids)].slice(0, MAX_PLAYLISTS),
  };
}

/** Game nickname as the bot keeps it: edge spaces removed, runs of spaces collapsed. */
export function compactName(name: string): string {
  return name.trim().replace(/\s+/gu, ' ');
}

/** Maximum length of a game nickname (characters). */
export const NAME_MAX = 24;

/** Why this game nickname will be refused, or null if it is fine (1 to 24 characters, at least one
 *  letter or digit, no control characters). */
export function nameProblem(lang: Lang, name: string): string | null {
  const t = messages[lang].name;
  const n = compactName(name);
  if (!n) return t.empty;
  if ([...n].length > NAME_MAX) return t.tooLong(NAME_MAX);
  if (/\p{Cc}/u.test(n)) return t.invisible;
  if (!/[\p{L}\p{N}]/u.test(n)) return t.noLetter;
  return null;
}

/** Body of POST /api/blindtest/start. */
export function startBody(p: LaunchPrefs, name: string): BlindStartBody {
  return {
    playlists: p.playlists.slice(0, MAX_PLAYLISTS),
    rounds: clampSetting('rounds', p.rounds),
    round_secs: clampSetting('round_secs', p.round_secs),
    reveal_secs: clampSetting('reveal_secs', p.reveal_secs),
    lobby_secs: clampSetting('lobby_secs', p.lobby_secs),
    name: compactName(name),
  };
}

/** Number of tracks in the checked playlists (before the bot removes duplicates). */
export function selectedCount(all: Pick<PlaylistSummary, 'id' | 'count'>[], ids: string[]): number {
  const set = new Set(ids);
  return all.reduce((n, p) => (set.has(p.id) ? n + p.count : n), 0);
}

/** Checked playlists imported from Spotify or Apple Music before version 1.8: without separate
 *  titles and artists, answers are recognised less reliably ("Mettre à jour" fixes this). */
export function needsMetaUpdate<T extends Pick<PlaylistSummary, 'id' | 'source' | 'with_meta' | 'source_url'>>(all: T[], ids: string[]): T[] {
  const set = new Set(ids);
  return all.filter((p) => set.has(p.id) && (p.source === 'spotify' || p.source === 'apple') && p.with_meta === 0 && !!p.source_url);
}

/** Readable duration of a setting in seconds: "30 s", "2 min", "1 min 30 s", "aucune" / "none". */
export function fmtSecs(lang: Lang, secs: number): string {
  if (secs <= 0) return messages[lang].noTime;
  if (secs < 60) return `${secs} s`;
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return s ? `${m} min ${s} s` : `${m} min`;
}

// ---------- Phases and items ----------

/** Phase heading in the game header. */
export function phaseLabel(lang: Lang, phase: BlindPhase): string {
  const t = messages[lang].phases;
  switch (phase) {
    case 'lobby':
    case 'loading':
    case 'countdown':
    case 'round':
    case 'reveal':
    case 'finished':
      return t[phase];
    default:
      return t.other;
  }
}

/** Browser tab title during the game. */
export function pageTitle(lang: Lang, phase: BlindPhase, round: number, rounds: number | null): string {
  const t = messages[lang].page;
  if (phase === 'lobby') return t.tabLobby;
  if (phase === 'idle' || phase === 'finished' || !rounds || round < 1) return t.title;
  return t.tabRound(round, rounds);
}

/** Name of an item to guess: "Titre", "Artiste", "Featuring" (or "Featuring 2" when there are several). */
export function slotLabel(lang: Lang, kind: SlotKind, index: number, feats = 2): string {
  const t = messages[lang].slots;
  if (kind === 'title') return t.title;
  if (kind === 'artist') return t.artist;
  return feats > 1 ? t.featN(index + 1) : t.feat;
}

/** Footer of a plate: how many players have found it ("pour l'instant" only while the round
 *  lasts, not during the reveal). */
export function findersText(lang: Lang, n: number, reveal: boolean): string {
  const t = messages[lang].finders;
  if (n <= 0) return reveal ? t.nobodyFound : t.nobodyYet;
  return t.foundBy(n);
}

/** Number of featured artists among the round's items. */
export function featCount(slots: Pick<BlindSlot, 'kind'>[]): number {
  return slots.filter((s) => s.kind === 'feat').length;
}

/** Readable rank: "1er", "2e"… (fr), "1st", "2nd"… (en). */
export function rankLabel(lang: Lang, rank: number): string {
  return ordinal(lang, rank);
}

/** Points with their sign: "+128". */
export function plusPoints(lang: Lang, n: number): string {
  return `+${fmtNumber(lang, n)}`;
}

/** Game score: "1 240 pts" (fr), "1,240 pts" (en). */
export function pointsText(lang: Lang, n: number): string {
  return `${fmtNumber(lang, n)} pts`;
}

/** Answer time: "6,2 s" (fr), "6.2 s" (en). */
export function fmtAnswerTime(lang: Lang, ms: number): string {
  const s = Math.max(0, ms) / 1000;
  return `${fmtNumber(lang, s, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} s`;
}

/** Notification for a found item: "+128 · Titre (1er)". */
export function foundNotice(lang: Lang, f: Pick<GuessFound, 'kind' | 'index' | 'points' | 'rank'>, feats: number): string {
  return `${plusPoints(lang, f.points)} · ${slotLabel(lang, f.kind, f.index, feats)} (${rankLabel(lang, f.rank)})`;
}

/** Message shown without calling the bot when a guess cannot be counted right now. */
export function guessBlocked(lang: Lang, phase: BlindPhase, slots: Pick<BlindSlot, 'found_by_me'>[]): string | null {
  const t = messages[lang].guess;
  if (phase === 'round') {
    return slots.length > 0 && slots.every((s) => s.found_by_me) ? t.allFound : null;
  }
  if (phase === 'reveal' || phase === 'finished' || phase === 'idle') return t.roundOver;
  return t.notStarted;
}

// ---------- Leaderboards ----------

const collator = typeof Intl !== 'undefined' ? new Intl.Collator('fr', { sensitivity: 'base' }) : null;

function byName(a: string, b: string): number {
  return collator ? collator.compare(a, b) : a < b ? -1 : a > b ? 1 : 0;
}

/** Live leaderboard: rank, then score, then name. */
export function sortPlayers<T extends Pick<BlindPlayer, 'rank' | 'score' | 'name'>>(players: T[]): T[] {
  return [...players].sort((a, b) => a.rank - b.rank || b.score - a.score || byName(a.name, b.name));
}

/** Final leaderboard: rank, then tracks found, then name (display tie-break). */
export function sortStandings<T extends Pick<BlindStanding, 'rank' | 'score' | 'titles' | 'name'>>(s: T[]): T[] {
  return [...s].sort((a, b) => a.rank - b.rank || b.score - a.score || b.titles - a.titles || byName(a.name, b.name));
}

/** "4 titres" (fr), "4 titles" (en): number then noun. */
function count(lang: Lang, n: number, [one, many]: string[]): string {
  return `${fmtNumber(lang, n)} ${isPlural(lang, n) ? many : one}`;
}

/** What a player found during the game: "4 titres · 6 artistes · 1 featuring". */
export function foundSummary(lang: Lang, s: Pick<BlindStanding, 'titles' | 'artists' | 'feats'>): string {
  const t = messages[lang].found;
  const parts = [count(lang, s.titles, t.titles), count(lang, s.artists, t.artists)];
  if (s.feats > 0) parts.push(count(lang, s.feats, t.feats));
  return parts.join(' · ');
}

/** Places on the final podium (the top three of the leaderboard). */
export function podiumEntries(lang: Lang, standings: BlindStanding[]) {
  return sortStandings(standings)
    .slice(0, 3)
    .map((s) => ({
      title: shownName(lang, s.name),
      plays: s.score,
      caption: pointsText(lang, s.score),
      rank: s.rank,
      detail: count(lang, s.titles, messages[lang].found.titles),
    }));
}

/** Best player of a round (most points; on a tie, the first to answer). */
export function bestFinder(r: Pick<BlindReveal, 'finds'>): { name: string; points: number } | null {
  const sums = new Map<string, { name: string; points: number; first: number }>();
  r.finds.forEach((f, i) => {
    const cur = sums.get(f.player_id);
    if (cur) cur.points += f.points;
    else sums.set(f.player_id, { name: f.name, points: f.points, first: i });
  });
  let best: { name: string; points: number; first: number } | null = null;
  for (const v of sums.values()) {
    if (!best || v.points > best.points || (v.points === best.points && v.first < best.first)) best = v;
  }
  return best ? { name: best.name, points: best.points } : null;
}

/** "Daft Punk — Get Lucky" (the title alone if the artist is unknown). */
export function revealHeadline(r: Pick<BlindReveal, 'title' | 'artist'>): string {
  return r.artist ? `${r.artist} — ${r.title}` : r.title;
}

/** "feat. Pharrell Williams", or null without a featured artist. */
export function featLine(feats: string[]): string | null {
  return feats.length ? `feat. ${feats.join(', ')}` : null;
}

/** Round label: "Manche 3 / 10", "Avant la première manche". */
export function roundLabel(lang: Lang, view: Pick<BlindView, 'round'> & { settings: { rounds: number } | null }): string {
  if (view.round < 1 || !view.settings) return messages[lang].beforeFirst;
  return messages[lang].roundOf(view.round, view.settings.rounds);
}

/** Margin before the end of a phase during which "Passer" is no longer sent: the command does not
 *  target a specific phase and, reaching the bot after the end, would apply to the next one (a
 *  cut-short reveal, a skipped countdown). */
export const SKIP_MARGIN_MS = 300;

/** The displayed phase is ending (or has already ended according to the bot's clock): "Passer"
 *  would be sent too late. Never true without a deadline. */
export function skipTooLate(endsAt: number | null, serverNow: number): boolean {
  return endsAt !== null && Number.isFinite(endsAt) && serverNow >= endsAt - SKIP_MARGIN_MS;
}

/** Time left before "Passer" is accepted, in ms (0: right away). */
export function skipWait(skipAt: number | null, serverNow: number): number {
  return skipAt === null ? 0 : Math.max(0, skipAt - serverNow);
}
