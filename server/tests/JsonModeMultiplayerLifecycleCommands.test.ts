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

describe('json-mode multiplayer lifecycle command routing', () => {
  it('routes stable commands from both players through a lifecycle-created session', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0002","playerId":"host","playerName":"Host","mapSize":"small","seed":84,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0002","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0002","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0002","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0002","detail":{"profile":"gameplay"}}',
      '{"requestId":"move-1","action":"move","playerId":"host","unitIds":["unit_0"],"target":{"x":24,"z":0}}',
      '{"requestId":"attack-1","action":"attack","playerId":"guest","unitIds":["unit_1"],"targetUnitId":"unit_0"}',
      '{"requestId":"reinforce-1","action":"queue_reinforcement","playerId":"host","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":8,"z":8},"moveType":"normal"}',
      '{"requestId":"stop-1","action":"stop","playerId":"guest","unitIds":["unit_1"]}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"guest-snapshot-1","action":"snapshot","playerId":"guest","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const moveAccepted = findMessageByType(messages, 'action_accepted', 'move-1');
    const attackAccepted = findMessageByType(messages, 'action_accepted', 'attack-1');
    const reinforceAccepted = findMessageByType(messages, 'action_accepted', 'reinforce-1');
    const stopAccepted = findMessageByType(messages, 'action_accepted', 'stop-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }
    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const guestSnapshot = findMessageByType(messages, 'state_snapshot', 'guest-snapshot-1');

    expect(moveAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'move-1',
      action: 'move',
    });
    expect(attackAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'attack-1',
      action: 'attack',
    });
    expect(reinforceAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'reinforce-1',
      action: 'queue_reinforcement',
    });
    expect(stopAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'stop-1',
      action: 'stop',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });

    const commands = Array.isArray((tickUpdate as any)?.commands) ? (tickUpdate as any).commands as Array<Record<string, unknown>> : [];
    expect(commands.some((command) => command.playerId === 'host')).toBe(true);
    expect(commands.some((command) => command.playerId === 'guest')).toBe(true);
    expect(commands.some((command) => command.type === 1)).toBe(true);
    expect(commands.some((command) => command.type === 4)).toBe(true);
    expect(commands.some((command) => command.type === 6)).toBe(true);
    expect(commands.some((command) => command.type === 14)).toBe(true);

    expect(hostSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'host-snapshot-1',
      view: 'player',
      playerId: 'host',
      team: 'player',
    });
    expect(guestSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'guest-snapshot-1',
      view: 'player',
      playerId: 'guest',
      team: 'enemy',
    });
    expect((hostSnapshot as any)?.visibleUnits).not.toEqual((guestSnapshot as any)?.visibleUnits);
  });
});
