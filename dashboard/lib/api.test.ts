// Tests for the API client (lib/api.ts): node --test lib/api.test.ts (from dashboard/).

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

// Load the source file directly: Node runs it with the types stripped.
const mod: typeof import('./api') = await import('./api' + '.ts');
const { api, ApiError, hasCode, setApiLang, UNAUTHORIZED_EVENT } = mod;

interface Call {
  url: string;
  init: RequestInit;
}

let calls: Call[] = [];
let events: unknown[] = [];
let reply: () => Response = () => new Response('{}');

const target = new EventTarget();
target.addEventListener(UNAUTHORIZED_EVENT, (e) => events.push((e as CustomEvent).detail));
(globalThis as { window?: unknown }).window = target;
globalThis.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
  calls.push({ url: String(input), init: init ?? {} });
  return reply();
};

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

beforeEach(() => {
  calls = [];
  events = [];
  // The assertions below check the French texts; see the language tests at the end.
  setApiLang('fr');
});

test('an error keeps the message, the code and the retry delay', async () => {
  reply = () => json(429, { ok: false, error: 'Trop de demandes.', code: 'rate_limited', retry_in: 42 });
  const e = await api.requestCode('Merlin').catch((x: unknown) => x);
  assert.ok(e instanceof ApiError);
  assert.equal(e.message, 'Trop de demandes.');
  assert.equal(e.status, 429);
  assert.equal(e.code, 'rate_limited');
  assert.equal(e.retryIn, 42);
  assert.ok(hasCode(e, 'locked_out', 'rate_limited'));
  assert.ok(!hasCode(e, 'locked_out'));
});

test('error without JSON: generic message, no code and no delay', async () => {
  reply = () => new Response('panne', { status: 502 });
  const e = await api.blindSkip({ round: 1, phase: 'round' }).catch((x: unknown) => x);
  assert.ok(e instanceof ApiError);
  assert.equal(e.message, 'Erreur 502');
  assert.equal(e.code, undefined);
  assert.equal(e.retryIn, undefined);
  assert.ok(!hasCode(e, 'bot_offline'));
  assert.ok(!hasCode(new Error('x'), 'bot_offline'));
});

test('unreadable retry_in ignored', async () => {
  reply = () => json(429, { ok: false, error: 'Doucement !', code: 'rate_limited', retry_in: 'bientôt' });
  const e = await api.blindGuess('daft punk').catch((x: unknown) => x);
  assert.ok(e instanceof ApiError);
  assert.equal(e.retryIn, undefined);
});

test("401 outside sign-in: event with the bot's message", async () => {
  const msg = 'Tu as quitté le serveur TeamSpeak : reconnecte-toi.';
  reply = () => json(401, { ok: false, error: msg, code: 'ts_left' });
  const e = await api.state().catch((x: unknown) => x);
  assert.ok(hasCode(e, 'ts_left'));
  assert.deepEqual(events, [msg]);
});

test('401 from a sign-in route: no event', async () => {
  reply = () => json(401, { ok: false, error: 'Mot de passe incorrect.' });
  await api.login('x').catch(() => {});
  await api.verifyCode({ challenge: 'abc', code: '123456' }).catch(() => {});
  await api.loginNames('me').catch(() => {});
  assert.deepEqual(events, []);
  // Logout is not a login route.
  await api.logout().catch(() => {});
  assert.deepEqual(events, ['Mot de passe incorrect.']);
});

test('paths, methods and bodies of the new calls', async () => {
  reply = () => json(200, { ok: true });
  await api.loginInfo();
  await api.loginNames('Mé rlin&x');
  await api.requestCode('Merlin');
  await api.verifyCode({ name: 'Merlin', code: '012345' });
  await api.blindtest();
  await api.blindStart({ playlists: ['0123456789ab'], rounds: 5, lobby_secs: 0, name: 'Arthur' });
  await api.blindJoin('Arthur');
  await api.blindGuess('get lucky');
  await api.blindSkip({ round: 2, phase: 'reveal' });
  await api.blindStop();
  await api.leaderboard(30);
  await api.resetLeaderboard();
  const seen = calls.map((c) => [c.init.method ?? 'GET', c.url, c.init.body ?? null]);
  assert.deepEqual(seen, [
    ['GET', '/api/login/info', null],
    ['GET', '/api/login/names?q=M%C3%A9%20rlin%26x', null],
    ['POST', '/api/login/code', '{"name":"Merlin"}'],
    ['POST', '/api/login/verify', '{"name":"Merlin","code":"012345"}'],
    ['GET', '/api/blindtest', null],
    ['POST', '/api/blindtest/start', '{"playlists":["0123456789ab"],"rounds":5,"lobby_secs":0,"name":"Arthur"}'],
    ['POST', '/api/blindtest/join', '{"name":"Arthur"}'],
    ['POST', '/api/blindtest/guess', '{"text":"get lucky"}'],
    ['POST', '/api/blindtest/skip', '{"round":2,"phase":"reveal"}'],
    ['POST', '/api/blindtest/stop', '{}'],
    ['GET', '/api/blindtest/leaderboard?days=30', null],
    ['POST', '/api/blindtest/leaderboard/reset', '{}'],
  ]);
  // The blind test poll aborts a stalled request.
  assert.ok(calls[4].init.signal instanceof AbortSignal);
});

test('every request carries the viewer language, and local errors follow it', async () => {
  reply = () => new Response('panne', { status: 502 });
  setApiLang('en');
  const e = await api.stats(7).catch((x: unknown) => x);
  assert.ok(e instanceof ApiError);
  assert.equal(e.message, 'Error 502');
  await api.blindStop().catch(() => {});
  setApiLang('fr');
  await api.state().catch(() => {});
  const langs = calls.map((c) => (c.init.headers as Record<string, string>)['Accept-Language']);
  assert.deepEqual(langs, ['en', 'en', 'fr']);
  // POST requests keep their JSON content type.
  assert.equal((calls[1].init.headers as Record<string, string>)['Content-Type'], 'application/json');
  globalThis.fetch = async () => {
    throw new TypeError('network');
  };
  setApiLang('en');
  assert.equal(((await api.state().catch((x: unknown) => x)) as Error).message, 'Dashboard unreachable.');
  setApiLang('fr');
  assert.equal(((await api.state().catch((x: unknown) => x)) as Error).message, 'Tableau de bord injoignable.');
});

test('a successful HTTP status still requires a readable response', async () => {
  reply = () => new Response('{"ok":');
  await assert.rejects(api.action({ action: 'stop' }), { message: 'Réponse du bot illisible.', status: 200 });
  setApiLang('en');
  for (const body of ['<html></html>', 'null', 'true', '42', '"ok"']) {
    reply = () => new Response(body);
    await assert.rejects(api.state(), { message: 'Could not read the response from the bot.', status: 200 });
  }
  reply = () => json(200, []);
  assert.deepEqual(await api.playlists(), []);
  assert.deepEqual(events, []);
});
