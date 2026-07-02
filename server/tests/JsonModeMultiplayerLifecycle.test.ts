import { describe, expect, it } from 'bun:test';
import { join } from 'node:path';

const serverDir = join(import.meta.dir, '..');
const encoder = new TextEncoder();

function parseNdjson(output: string): Array<Record<string, unknown>> {
  return output
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line.length > 0)
    .map((line) => JSON.parse(line) as Record<string, unknown>);
}

function findMessageByType(
  messages: Array<Record<string, unknown>>,
  type: string,
  requestId: string,
): Record<string, unknown> {
  const message = messages.find((entry) => entry.type === type && entry.requestId === requestId);
  if (!message) {
    throw new Error(`Missing ${type} response for ${requestId}`);
  }

  return message;
}

async function runJsonMode(inputLines: string[]) {
  const proc = Bun.spawn({
    cmd: ['bun', 'run', 'json-mode'],
    cwd: serverDir,
    stdin: 'pipe',
    stdout: 'pipe',
    stderr: 'pipe',
  });

  const stdoutPromise = new Response(proc.stdout).text();
  const stderrPromise = new Response(proc.stderr).text();

  for (const line of inputLines) {
    await proc.stdin.write(encoder.encode(`${line}\n`));
  }

  await proc.stdin.end();

  const [exitCode, stdout, stderr] = await Promise.all([
    proc.exited,
    stdoutPromise,
    stderrPromise,
  ]);

  return { exitCode, stdout, stderr };
}

describe('json-mode multiplayer lifecycle', () => {
  it('creates a lobby, readies both players, and starts with player-specific snapshots', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0001","playerId":"host","playerName":"Host","mapSize":"small","seed":42,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0001","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0001","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0001","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0001","detail":{"profile":"gameplay"}}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const createAccepted = findMessageByType(messages, 'action_accepted', 'create-1');
    const joinAccepted = findMessageByType(messages, 'action_accepted', 'join-1');
    const hostReadyAccepted = findMessageByType(messages, 'action_accepted', 'ready-host-1');
    const guestReadyAccepted = findMessageByType(messages, 'action_accepted', 'ready-guest-1');
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');

    expect(createAccepted).toMatchObject({
      type: 'action_accepted',
      action: 'create_lobby',
      lobbyCode: 'LIFE-0001',
    });
    expect((createAccepted as { players?: Array<{ id?: string }> }).players?.map((player) => player.id)).toEqual(['host']);

    expect(joinAccepted).toMatchObject({
      type: 'action_accepted',
      action: 'join_lobby',
      lobbyCode: 'LIFE-0001',
    });
    expect((joinAccepted as { players?: Array<{ id?: string }> }).players?.map((player) => player.id)).toEqual(['host', 'guest']);

    expect(hostReadyAccepted).toMatchObject({
      type: 'action_accepted',
      action: 'set_player_ready',
      requestId: 'ready-host-1',
    });
    expect((hostReadyAccepted as { players?: Array<{ id?: string; isReady?: boolean }> }).players?.find((player) => player.id === 'host')?.isReady).toBe(true);

    expect(guestReadyAccepted).toMatchObject({
      type: 'action_accepted',
      action: 'set_player_ready',
      requestId: 'ready-guest-1',
    });
    expect((guestReadyAccepted as { players?: Array<{ id?: string; isReady?: boolean }> }).players?.find((player) => player.id === 'guest')?.isReady).toBe(true);

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      lobbyCode: 'LIFE-0001',
      playerId: 'host',
      opponentId: 'guest',
    });

    const playerSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{ playerId?: string; team?: string; visibleUnits?: unknown[] }>;
    }).playerSnapshots;
    expect(Array.isArray(playerSnapshots)).toBe(true);
    expect(playerSnapshots).toHaveLength(2);
    expect(playerSnapshots?.[0]).toMatchObject({
      playerId: 'host',
      team: 'player',
    });
    expect(playerSnapshots?.[1]).toMatchObject({
      playerId: 'guest',
      team: 'enemy',
    });
    expect(playerSnapshots?.[0]?.playerId).not.toBe(playerSnapshots?.[1]?.playerId);
  });
});
