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

function findMessage(messages: Array<Record<string, unknown>>, requestId: string): Record<string, unknown> {
  const message = messages.find((entry) => entry.requestId === requestId);
  if (!message) {
    throw new Error(`Missing response for ${requestId}`);
  }

  return message;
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

describe('json-mode stable actions', () => {
  it('translates stable actions through the authoritative session and echoes request ids', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":12345}',
      '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":20,"z":0}}',
      '{"requestId":"attack-1","action":"attack","unitIds":["unit_0"],"targetUnitId":"unit_1"}',
      '{"requestId":"queue-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":0,"z":0}}',
      '{"requestId":"raw-1","action":"raw_command","command":{"type":1,"tick":0,"playerId":"agent","unitIds":["unit_0"],"targetX":14,"targetZ":0}}',
      '{"requestId":"step-1","action":"step","ticks":2}',
      '{"requestId":"wait-1","action":"wait","ticks":1}',
      '{"requestId":"snapshot-1","action":"snapshot","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessage(messages, 'start-1')).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'agent-vs-ai',
      mapSize: 'small',
    });
    expect(findMessage(messages, 'move-1')).toMatchObject({
      type: 'action_accepted',
      requestId: 'move-1',
      action: 'move',
    });
    expect(findMessage(messages, 'attack-1')).toMatchObject({
      type: 'action_accepted',
      requestId: 'attack-1',
      action: 'attack',
    });
    expect(findMessage(messages, 'queue-1')).toMatchObject({
      type: 'action_accepted',
      requestId: 'queue-1',
      action: 'queue_reinforcement',
    });
    expect(findMessage(messages, 'raw-1')).toMatchObject({
      type: 'action_accepted',
      requestId: 'raw-1',
      action: 'raw_command',
    });
    expect(findMessageByType(messages, 'step_completed', 'step-1')).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 2,
      tick: 2,
    });
    expect(findMessageByType(messages, 'wait_completed', 'wait-1')).toMatchObject({
      type: 'wait_completed',
      requestId: 'wait-1',
      ticks: 1,
      tick: 3,
    });
    expect(findMessage(messages, 'snapshot-1')).toMatchObject({
      type: 'state_snapshot',
      requestId: 'snapshot-1',
      view: 'player',
      tick: 3,
      team: 'player',
      playerId: 'agent',
    });
  });

  it('rejects invalid stable actions with structured codes', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":12345}',
      '{"requestId":"bad-move-1","action":"move","unitIds":["unit_1"],"target":{"x":0,"z":0}}',
      '{"requestId":"bad-attack-1","action":"attack","unitIds":["unit_0"]}',
      '{"requestId":"bad-queue-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"not_a_unit","target":{"x":0,"z":0}}',
      '{"requestId":"bad-raw-1","action":"raw_command","command":{}}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessage(messages, 'bad-move-1')).toMatchObject({
      type: 'action_rejected',
      requestId: 'bad-move-1',
      code: 'invalid_ownership',
    });
    expect(findMessage(messages, 'bad-attack-1')).toMatchObject({
      type: 'action_rejected',
      requestId: 'bad-attack-1',
      code: 'missing_target',
    });
    expect(findMessage(messages, 'bad-queue-1')).toMatchObject({
      type: 'action_rejected',
      requestId: 'bad-queue-1',
      code: 'unknown_unit',
    });
    expect(findMessage(messages, 'bad-raw-1')).toMatchObject({
      type: 'action_rejected',
      requestId: 'bad-raw-1',
      code: 'invalid_payload',
    });
  });
});
