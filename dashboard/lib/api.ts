// Client for the bot's API. Same origin as the page: the (HttpOnly) session cookie is sent
// automatically, no token is ever handled in JavaScript.

import type {
  ApiMessage,
  BlindPhase,
  BlindStartBody,
  BlindView,
  CodeChallenge,
  ConfigEdit,
  ConfigView,
  ErrorCode,
  GuessResult,
  ImportResult,
  Leaderboard,
  LoginInfo,
  LoginNames,
  LoopMode,
  Lyrics,
  MembersView,
  Playlist,
  PlaylistSummary,
  PlayMode,
  Snapshot,
  StatsView,
  VerifyBody,
  VideoConfig,
} from './types';
import { initialLang, type Catalog, type Lang } from './i18n/core.ts';

const en = {
  timeout: 'The response took too long.',
  unreachable: 'Dashboard unreachable.',
  unreadable: 'Could not read the response from the bot.',
  status: (status: number) => `Error ${status}`,
};
type Messages = typeof en;
const fr: Messages = {
  timeout: 'Délai de réponse dépassé.',
  unreachable: 'Tableau de bord injoignable.',
  unreadable: 'Réponse du bot illisible.',
  status: (status) => `Erreur ${status}`,
};
const messages: Catalog<Messages> = { en, fr };

/** Language sent with every request (`Accept-Language`): the bot answers in it. Set by the
 *  language provider (lib/i18n/react.tsx); until then, what the browser alone can tell. */
let apiLang: Lang | null = null;

export function setApiLang(l: Lang): void {
  apiLang = l;
}

function requestLang(): Lang {
  apiLang ??= initialLang();
  return apiLang;
}

export class ApiError extends Error {
  /** HTTP status; 0 for a network error or a timeout. */
  readonly status: number;
  /** Error code returned by the bot (absent for network errors and older routes). */
  readonly code?: ErrorCode;
  /** Seconds before a retry is allowed (`rate_limited`, `locked_out`). */
  readonly retryIn?: number;

  constructor(message: string, status: number, code?: ErrorCode, retryIn?: number) {
    super(message);
    this.status = status;
    this.code = code;
    this.retryIn = retryIn;
  }
}

/** True if `e` is an API error carrying one of these codes. */
export function hasCode(e: unknown, ...codes: ErrorCode[]): e is ApiError & { code: ErrorCode } {
  return e instanceof ApiError && e.code !== undefined && codes.includes(e.code);
}

/** Event dispatched when the session has expired or was closed (the shell then shows the login
 *  screen). It is a `CustomEvent` whose `detail` is the bot's message (« Tu as quitté le serveur
 *  TeamSpeak : reconnecte-toi. »…). Never dispatched by the login routes. */
export const UNAUTHORIZED_EVENT = 'tsmb:unauthorized';

/** Parses the error JSON: message, plus code and retry delay when present. */
function apiError(data: unknown, status: number, lang: Lang): ApiError {
  const d = (data && typeof data === 'object' ? data : {}) as ApiMessage;
  const msg = typeof d.error === 'string' && d.error ? d.error : messages[lang].status(status);
  const code = typeof d.code === 'string' ? d.code : undefined;
  const retryIn = typeof d.retry_in === 'number' && Number.isFinite(d.retry_in) && d.retry_in >= 0 ? d.retry_in : undefined;
  return new ApiError(msg, status, code, retryIn);
}

/** `timeoutMs`: abort the request if the full response has not arrived in time (otherwise, on a
 *  stalled network, the request would stay pending without ever failing). */
async function request<T>(path: string, body?: unknown, timeoutMs?: number): Promise<T> {
  const lang = requestLang();
  const t = messages[lang];
  const init: RequestInit = { credentials: 'same-origin', headers: { 'Accept-Language': lang } };
  if (timeoutMs) init.signal = AbortSignal.timeout(timeoutMs);
  if (body !== undefined) {
    init.method = 'POST';
    (init.headers as Record<string, string>)['Content-Type'] = 'application/json';
    init.body = JSON.stringify(body);
  }
  let res: Response;
  try {
    res = await fetch(path, init);
  } catch {
    if (init.signal?.aborted) throw new ApiError(t.timeout, 0);
    throw new ApiError(t.unreachable, 0);
  }
  let data: unknown = null;
  try {
    data = await res.json();
  } catch {
    // Body cut short by the timeout: this is not an empty response.
    if (init.signal?.aborted && res.status !== 401) throw new ApiError(t.timeout, 0);
    /* response without JSON */
  }
  if (!res.ok) {
    const err = apiError(data, res.status, lang);
    // Login routes answer the login page themselves (wrong password…): only the other routes
    // signal a lost session.
    if (res.status === 401 && !path.startsWith('/api/login')) {
      window.dispatchEvent(new CustomEvent<string>(UNAUTHORIZED_EVENT, { detail: err.message }));
    }
    throw err;
  }
  // Successful endpoints return a JSON object or an array. A truncated response or a
  // proxy's HTML page must not be treated as a successful action or a new snapshot.
  if (data === null || typeof data !== 'object') throw new ApiError(t.unreadable, res.status);
  return data as T;
}

/** Simple player action (POST /api/action). */
export type Action =
  | { action: 'play'; query: string; next?: boolean }
  | { action: 'pause' | 'resume' | 'skip' | 'stop' | 'clear' | 'shuffle' }
  /** Seek to `position` seconds in track `id` (rejected with 409 `track_changed` if it is no
   *  longer playing); pause state is kept. */
  | { action: 'seek'; id: number; position: number }
  /** Take track `id` (the current one) out of the saved playlist it was queued from, for good,
   *  and skip it; 409 `track_changed` if it is no longer playing. */
  | { action: 'dislike'; id: number }
  | { action: 'volume'; value: number }
  | { action: 'loop'; mode: LoopMode }
  | { action: 'remove'; id: number }
  | { action: 'move'; id: number; to: number }
  | { action: 'join'; channel: number }
  /** Christmas theme for everyone (password session and listed admins). */
  | { action: 'theme'; noel: boolean };

export const api = {
  login: (password: string) => request<ApiMessage>('/api/login', { password }),
  logout: () => request<ApiMessage>('/api/logout', {}),
  loginInfo: () => request<LoginInfo>('/api/login/info', undefined, 5000),
  loginNames: (q: string) => request<LoginNames>(`/api/login/names?q=${encodeURIComponent(q)}`, undefined, 5000),
  /** The bot sends the code as a TeamSpeak private message before responding. */
  requestCode: (name: string) => request<CodeChallenge>('/api/login/code', { name }, 20000),
  verifyCode: (body: VerifyBody) => request<ApiMessage>('/api/login/verify', body),

  state: () => request<Snapshot>('/api/state', undefined, 5000),
  action: (a: Action) => request<ApiMessage>('/api/action', a),
  lyrics: () => request<Lyrics>('/api/lyrics'),

  video: () => request<VideoConfig>('/api/video', undefined, 8000),
  saveVideo: (config: VideoConfig) => request<ApiMessage>('/api/video', config, 10000),
  stream: (url: string) => request<ApiMessage>('/api/video/control', { action: 'start', url }, 10000),
  videoControl: (session: string, command:
    | { action: 'pause' | 'resume' | 'stop' }
    | { action: 'jump'; delta_ms: number }
    | { action: 'seek'; position_ms: number }) =>
    request<ApiMessage>('/api/video/control', { session, ...command }, 10000),
  config: () => request<ConfigView>('/api/config'),
  saveConfig: (edit: ConfigEdit) => request<ApiMessage>('/api/config', edit),
  changePassword: (current: string, next: string) => request<ApiMessage>('/api/password', { current, new: next }),

  playlists: () => request<PlaylistSummary[]>('/api/playlists'),
  playlist: (id: string) => request<Playlist>(`/api/playlists/${encodeURIComponent(id)}`),
  importPlaylists: (urls: string[], name?: string) =>
    request<{ ok: boolean; results: ImportResult[] }>('/api/playlists/import', { urls, name: name || null }),
  syncPlaylist: (id: string) => request<ApiMessage>(`/api/playlists/${encodeURIComponent(id)}/sync`, {}),
  renamePlaylist: (id: string, name: string) =>
    request<ApiMessage>(`/api/playlists/${encodeURIComponent(id)}/rename`, { name }),
  deletePlaylist: (id: string) => request<ApiMessage>(`/api/playlists/${encodeURIComponent(id)}/delete`, {}),
  /** Put a removed track (`key`: RemovedTrack.key) back in the playlist. */
  restoreTrack: (id: string, key: string) =>
    request<ApiMessage>(`/api/playlists/${encodeURIComponent(id)}/restore`, { key }),
  playPlaylist: (id: string, mode: PlayMode, shuffle: boolean) =>
    request<ApiMessage>(`/api/playlists/${encodeURIComponent(id)}/play`, { mode, shuffle }),
  saveQueueAsPlaylist: (name: string) => request<ApiMessage>('/api/playlists/from-queue', { name }),

  stats: (days: number) => request<StatsView>(`/api/stats?days=${days}`),
  resetStats: () => request<ApiMessage>('/api/stats/reset', {}),
  /** All of member `from`'s statistics now count for member `into` (`UserStats.id`). */
  mergeMembers: (from: string, into: string) => request<ApiMessage>('/api/stats/merge', { from, into }),
  /** Undo a merge (`StatsMerge.id`). */
  unmergeMember: (id: string) => request<ApiMessage>('/api/stats/unmerge', { id }),
  /** Every member, the suggested merges and the merges made (Settings). */
  statsMembers: () => request<MembersView>('/api/stats/members'),
  /** Accept suggested merges, as shown (`MemberBrief.id` of both sides). */
  acceptSuggestions: (pairs: { from: string; into: string }[]) => request<ApiMessage>('/api/stats/suggestions/accept', { pairs }),

  blindtest: () => request<BlindView>('/api/blindtest', undefined, 4000),
  blindStart: (body: BlindStartBody) => request<ApiMessage>('/api/blindtest/start', body),
  blindJoin: (name: string) => request<ApiMessage>('/api/blindtest/join', { name }),
  blindGuess: (text: string) => request<GuessResult>('/api/blindtest/guess', { text }),
  /** `at`: round and phase displayed when clicked; the bot refuses (409 `phase_changed`) if the
   *  game has already moved past them. */
  blindSkip: (at: { round: number; phase: BlindPhase }) => request<ApiMessage>('/api/blindtest/skip', at),
  blindStop: () => request<ApiMessage>('/api/blindtest/stop', {}),
  leaderboard: (days: number) => request<Leaderboard>(`/api/blindtest/leaderboard?days=${days}`),
  resetLeaderboard: () => request<ApiMessage>('/api/blindtest/leaderboard/reset', {}),
};

/** Only allows http(s) links in href attributes. */
export function safeHref(url: string | null | undefined): string | undefined {
  return url && /^https?:\/\//i.test(url) ? url : undefined;
}
