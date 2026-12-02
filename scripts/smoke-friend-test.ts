import assert from 'node:assert/strict';

const timeoutMs = 15_000;
const originArgument = process.argv[2];
if (!originArgument) throw new Error('Usage: bun scripts/smoke-friend-test.ts <game-origin> [battle-seconds]');
const expectedBattleSeconds = process.argv[3] === undefined ? undefined : Number(process.argv[3]);
if (expectedBattleSeconds !== undefined) {
  assert.ok(Number.isSafeInteger(expectedBattleSeconds) && expectedBattleSeconds > 0, 'Use a positive battle clock in seconds');
}

const url = new URL(originArgument);
assert.ok(['http:', 'https:'].includes(url.protocol), 'Use an HTTP or HTTPS origin');
assert.equal(url.href, `${url.origin}/`, 'Use the game origin without a path or credentials');
const origin = url.origin;
const wsOrigin = origin.replace(/^http/, 'ws');

const headers = { Origin: origin };
const hostId = `smoke_${crypto.randomUUID()}`;
const guestId = `smoke_${crypto.randomUUID()}`;
const deckId = 'default_deck';
const mapSeed = 410675;
type Message = Record<string, unknown>;

async function get(path: string): Promise<Response> {
  const response = await fetch(`${origin}${path}`, {
    headers,
    redirect: 'error',
    signal: AbortSignal.timeout(timeoutMs),
  });
  assert.ok(response.ok, `${path} returned HTTP ${response.status}`);
  return response;
}

function waitForEvent<T>(
  socket: WebSocket,
  event: 'open' | 'message',
  description: string,
  receive: (data: Event) => T | undefined,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => fail(`Timed out waiting for ${description}`), timeoutMs);
    const cleanup = () => {
      clearTimeout(timeout);
      socket.removeEventListener(event, onEvent);
      socket.removeEventListener('error', onFailure);
      socket.removeEventListener('close', onFailure);
    };
    const fail = (message: string) => {
      cleanup();
      reject(new Error(message));
    };
    const onFailure = () => fail(`WebSocket connection failed while waiting for ${description}`);
    const onEvent = (data: Event) => {
      try {
        const result = receive(data);
        if (result === undefined) return;
        cleanup();
        resolve(result);
      } catch (error) {
        cleanup();
        reject(error);
      }
    };
    socket.addEventListener(event, onEvent);
    socket.addEventListener('error', onFailure);
    socket.addEventListener('close', onFailure);
  });
}

function waitForMessage(socket: WebSocket, type: string, matches = (_message: Message) => true): Promise<Message> {
  return waitForEvent(socket, 'message', type, (event) => {
    const message = JSON.parse((event as MessageEvent<string>).data) as Message;
    if (message.type === 'error' || message.type === 'rate_limit_exceeded') {
      throw new Error(`Server rejected a smoke action while waiting for ${type}: ${JSON.stringify(message)}`);
    }
    return message.type === type && matches(message) ? message : undefined;
  });
}

function send(socket: WebSocket, message: Message) {
  socket.send(JSON.stringify(message));
}

const health = await get('/health');
assert.equal((await health.json() as { status?: string }).status, 'ok');

const html = await (await get('/')).text();
assert.match(html, /<title>Stellar Siege/);
assert.match(html, /<script\b[^>]*src="\/config\.js"/);
const entryScript = html.match(/<script\b[^>]*src="(\/assets\/[^"?#]+\.js)"/)?.[1];
assert.ok(entryScript, 'The app shell must reference a built JavaScript asset');
const asset = await get(entryScript);
assert.match(asset.headers.get('content-type') ?? '', /javascript/);
assert.ok((await asset.arrayBuffer()).byteLength > 0, 'The app JavaScript asset is empty');

const config = await get('/config.js');
assert.equal(config.headers.get('cache-control'), 'no-store');
const configScript = await config.text();
const assignment = /^window\.APP_CONFIG\s*=\s*({[\s\S]*})\s*;\s*$/.exec(configScript);
assert.ok(assignment?.[1], '/config.js must assign APP_CONFIG');
assert.deepEqual(JSON.parse(assignment[1]), { API_URL: origin, WS_URL: wsOrigin });

const host = new WebSocket(wsOrigin, { headers });
const guest = new WebSocket(wsOrigin, { headers });
let code: string | undefined;
try {
  await Promise.all([host, guest].map(socket => waitForEvent(socket, 'open', 'WebSocket upgrade', () => true)));

  const created = waitForMessage(host, 'lobby_created');
  send(host, { type: 'create_lobby', playerId: hostId, playerName: 'Smoke Host', mapSize: 'small', mapSeed, deckId });
  const lobby = await created;
  assert.ok(typeof lobby.code === 'string', 'The server must return a lobby code');
  code = lobby.code;
  assert.match(code, /^[A-Z]{4}-\d{4}$/);

  const joined = waitForMessage(guest, 'lobby_joined');
  send(guest, { type: 'join_lobby', code, playerId: guestId, playerName: 'Smoke Guest' });
  assert.equal(((await joined).lobby as { code?: string } | undefined)?.code, code);

  const ready = new Set([hostId, guestId]);
  const bothReady = waitForMessage(host, 'player_updated', message => {
    const update = message.updates as { isReady?: boolean } | undefined;
    if (update?.isReady && typeof message.playerId === 'string') ready.delete(message.playerId);
    return ready.size === 0;
  });
  send(host, { type: 'update_state', code, playerId: hostId, updates: { team: 'team1', deckId, isReady: true } });
  send(guest, { type: 'update_state', code, playerId: guestId, updates: { team: 'team2', deckId, isReady: true } });
  await bothReady;

  const deployment = [host, guest].map(socket => waitForMessage(socket, 'game_starting'));
  send(host, { type: 'start_game', code, hostId });
  const [hostMatch, guestMatch] = await Promise.all(deployment);
  assert.deepEqual(hostMatch, guestMatch);
  assert.equal(hostMatch?.lobbyCode, code);
  assert.equal(hostMatch?.mapSize, 'small');
  assert.equal(hostMatch?.mapSeed, mapSeed);

  const battle = [host, guest].map(socket => waitForMessage(socket, 'state_snapshot', message => {
    const state = message.publicState as { phase?: string } | undefined;
    return state?.phase === 'battle';
  }));
  send(host, { type: 'deployment_ready', code, playerId: hostId });
  send(guest, { type: 'deployment_ready', code, playerId: guestId });
  const [hostState, guestState] = await Promise.all(battle);
  assert.equal(hostState?.lobbyCode, code);
  assert.equal(guestState?.lobbyCode, code);
  assert.equal(hostState?.playerId, hostId);
  assert.equal(guestState?.playerId, guestId);
  assert.equal(hostState?.team, 'player');
  assert.equal(guestState?.team, 'enemy');
  if (expectedBattleSeconds !== undefined) {
    for (const snapshot of [hostState, guestState]) {
      const publicState = snapshot?.publicState as { battleSecondsRemaining?: number } | undefined;
      assert.equal(publicState?.battleSecondsRemaining, expectedBattleSeconds);
    }
  }

  console.log(`Friend Test smoke passed for ${origin}. Two guests reached battle in ${code}.`);
} finally {
  for (const { socket, playerId } of [{ socket: guest, playerId: guestId }, { socket: host, playerId: hostId }]) {
    if (code && socket.readyState === WebSocket.OPEN) send(socket, { type: 'leave_lobby', code, playerId });
    socket.close();
  }
}
