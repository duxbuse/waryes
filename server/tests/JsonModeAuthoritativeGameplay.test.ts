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

function findMessage(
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

describe('json-mode authoritative gameplay regression suite', () => {
  it('starts real authoritative gameplay without browser dependencies', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42}',
      '{"requestId":"observer-1","action":"snapshot","view":"observer"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessage(messages, 'session_started', 'start-1')).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'agent-vs-ai',
      mapSize: 'small',
      seed: 42,
      playerId: 'agent',
      opponentId: 'enemy',
    });

    const observerSnapshot = findMessage(messages, 'state_snapshot', 'observer-1');
    expect(observerSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'observer-1',
      view: 'observer',
      tick: 0,
    });
    expect(Array.isArray((observerSnapshot as any).units)).toBe(true);
    expect((observerSnapshot as any).units.length).toBeGreaterThanOrEqual(2);
    expect(Array.isArray((observerSnapshot as any).publicState?.captureZones)).toBe(true);
  });

  it('manual steps advance the authoritative tick and emit gameplay events', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay","categories":["commands"]}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"snapshot-1","action":"snapshot","view":"observer"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessage(messages, 'step_completed', 'step-1')).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });
    expect(messages.some((message) => message.type === 'tick_update' && message.tick === 1)).toBe(true);
    expect(findMessage(messages, 'state_snapshot', 'snapshot-1')).toMatchObject({
      type: 'state_snapshot',
      requestId: 'snapshot-1',
      tick: 1,
    });
  });

  it('routes movement, attack, and reinforcement actions through JSON Mode', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay","categories":["commands"]}}',
      '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":20,"z":0}}',
      '{"requestId":"attack-1","action":"attack","unitIds":["unit_0"],"targetUnitId":"unit_1"}',
      '{"requestId":"reinforce-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":10,"z":10},"moveType":"fast"}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"observer-1","action":"snapshot","view":"observer"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessage(messages, 'action_accepted', 'move-1')).toMatchObject({
      action: 'move',
      requestId: 'move-1',
    });
    expect(findMessage(messages, 'action_accepted', 'attack-1')).toMatchObject({
      action: 'attack',
      requestId: 'attack-1',
    });
    expect(findMessage(messages, 'action_accepted', 'reinforce-1')).toMatchObject({
      action: 'queue_reinforcement',
      requestId: 'reinforce-1',
    });

    const tickUpdate = messages.find((message) => message.type === 'tick_update' && message.tick === 1);
    expect(tickUpdate).toBeDefined();

    const commands = Array.isArray(tickUpdate?.commands)
      ? tickUpdate.commands as Array<Record<string, unknown>>
      : [];
    expect(commands.some((command) => command.playerId === 'agent' && command.type === 1)).toBe(true);
    expect(commands.some((command) => command.playerId === 'agent' && command.type === 4)).toBe(true);
    expect(commands.some((command) => command.playerId === 'agent' && command.type === 14)).toBe(true);

    const observerSnapshot = findMessage(messages, 'state_snapshot', 'observer-1');
    const unitTypes = Array.isArray((observerSnapshot as any).units)
      ? (observerSnapshot as any).units.map((unit: { unitType?: string }) => unit.unitType)
      : [];
    expect(unitTypes).toContain('sdf_trooper');
  });
});
