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

describe('json-mode two-agent mode', () => {
  it('routes explicit player actions and returns distinct player-limited snapshots', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"two-agent","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
      '{"requestId":"agent-move-1","action":"move","playerId":"agent","unitIds":["unit_0"],"target":{"x":32,"z":0}}',
      '{"requestId":"enemy-move-1","action":"move","playerId":"enemy","unitIds":["unit_1"],"target":{"x":-32,"z":0}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"agent-snapshot-1","action":"snapshot","playerId":"agent","view":"player"}',
      '{"requestId":"enemy-snapshot-1","action":"snapshot","playerId":"enemy","view":"player"}',
      '{"requestId":"observer-snapshot-1","action":"snapshot","view":"observer"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const agentMove = findMessageByType(messages, 'action_accepted', 'agent-move-1');
    const enemyMove = findMessageByType(messages, 'action_accepted', 'enemy-move-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }
    const agentSnapshot = findMessageByType(messages, 'state_snapshot', 'agent-snapshot-1');
    const enemySnapshot = findMessageByType(messages, 'state_snapshot', 'enemy-snapshot-1');
    const observerSnapshot = findMessageByType(messages, 'state_snapshot', 'observer-snapshot-1');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
    });

    expect(agentMove).toMatchObject({
      type: 'action_accepted',
      requestId: 'agent-move-1',
      action: 'move',
    });
    expect(enemyMove).toMatchObject({
      type: 'action_accepted',
      requestId: 'enemy-move-1',
      action: 'move',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });

    const commands = Array.isArray((tickUpdate as any)?.commands) ? (tickUpdate as any).commands as Array<Record<string, unknown>> : [];
    expect(commands.some((command) => command.playerId === 'agent')).toBe(true);
    expect(commands.some((command) => command.playerId === 'enemy')).toBe(true);

    expect(agentSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'agent-snapshot-1',
      view: 'player',
      playerId: 'agent',
      team: 'player',
    });
    expect((agentSnapshot as any)?.ownedUnits?.some((unit: { id?: string }) => unit.id === 'unit_0')).toBe(true);
    expect((agentSnapshot as any)?.visibleUnits?.some((unit: { id?: string }) => unit.id === 'unit_1')).toBe(true);
    expect((agentSnapshot as any)?.visibleUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(false);

    expect(enemySnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'enemy-snapshot-1',
      view: 'player',
      playerId: 'enemy',
      team: 'enemy',
    });
    expect((enemySnapshot as any)?.ownedUnits?.some((unit: { id?: string }) => unit.id === 'unit_1')).toBe(true);
    expect((enemySnapshot as any)?.ownedUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(true);
    expect((enemySnapshot as any)?.visibleUnits?.some((unit: { id?: string }) => unit.id === 'unit_0')).toBe(true);
    expect((enemySnapshot as any)?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_0')).toBe(true);

    expect((agentSnapshot as any)?.visibleUnits).not.toEqual((enemySnapshot as any)?.visibleUnits);

    expect(observerSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'observer-snapshot-1',
      view: 'observer',
    });
    expect(Array.isArray((observerSnapshot as any)?.units)).toBe(true);
    expect((observerSnapshot as any)?.ownedUnits).toBeUndefined();
    expect((observerSnapshot as any)?.visibleEnemyUnits).toBeUndefined();
  });
});
