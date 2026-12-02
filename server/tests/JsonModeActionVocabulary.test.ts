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

async function runJsonMode(args: string[] = [], inputLines: string[] = []) {
  const proc = Bun.spawn({
    cmd: ['bun', 'run', 'json-mode', ...args],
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

describe('json-mode action vocabulary', () => {
  it('starts a session, echoes requestIds, and translates stable actions through the manual runner', async () => {
    const result = await runJsonMode([], [
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
      '{"requestId":"snapshot-1","action":"snapshot","view":"player"}',
      '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":20,"z":10},"queue":false}',
      '{"requestId":"reinforce-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":12,"z":8},"moveType":"fast"}',
      '{"requestId":"attack-1","action":"attack","unitIds":["unit_0"],"targetUnitId":"unit_1"}',
      '{"requestId":"raw-1","action":"raw_command","command":{"type":6,"tick":1,"playerId":"agent","unitIds":["unit_0"]}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"observer-1","action":"snapshot","view":"observer"}',
      '{"requestId":"raw-move-1","action":"raw_command","command":{"type":1,"tick":1,"playerId":"agent","unitIds":["unit_0"],"targetX":14,"targetZ":0}}',
      '{"requestId":"reinforce-default-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":0,"z":0}}',
      '{"requestId":"step-2","action":"step","ticks":2}',
      '{"requestId":"wait-1","action":"wait","ticks":1}',
      '{"requestId":"snapshot-2","action":"snapshot","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = messages.find((message) => message.type === 'session_started');
    const snapshot = messages.find((message) => message.type === 'state_snapshot' && message.requestId === 'snapshot-1');
    const moveAccepted = messages.find((message) => message.type === 'action_accepted' && message.requestId === 'move-1');
    const reinforceAccepted = messages.find((message) => message.type === 'action_accepted' && message.requestId === 'reinforce-1');
    const attackAccepted = messages.find((message) => message.type === 'action_accepted' && message.requestId === 'attack-1');
    const stepCompleted = messages.find((message) => message.type === 'step_completed' && message.requestId === 'step-1');
    const rawAccepted = messages.find((message) => message.type === 'action_accepted' && message.requestId === 'raw-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'agent-vs-ai',
      mapSize: 'small',
      seed: 42,
    });
    expect(Array.isArray((sessionStarted as any)?.snapshot?.visibleUnits)).toBe(true);
    expect((sessionStarted as any)?.snapshot?.visibleUnits.length).toBeGreaterThan(0);
    expect(Array.isArray((sessionStarted as any)?.resupplyPointIds)).toBe(true);
    expect((sessionStarted as any)?.resupplyPointIds.length).toBeGreaterThan(0);

    expect(snapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'snapshot-1',
      playerId: 'agent',
    });

    expect(moveAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'move-1',
      action: 'move',
    });
    expect(reinforceAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'reinforce-1',
      action: 'queue_reinforcement',
    });
    expect(attackAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'attack-1',
      action: 'attack',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });
    expect(rawAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'raw-1',
      action: 'raw_command',
    });

    expect(tickUpdate).toMatchObject({
      type: 'tick_update',
      tick: 1,
    });
    const commandTypes = ((tickUpdate as any)?.commands as Array<{ type: number }> | undefined)?.map((command) => command.type) ?? [];
    expect(commandTypes.slice(0, 4)).toEqual([1, 14, 4, 6]);
    expect(commandTypes.length).toBeGreaterThanOrEqual(4);
    expect((tickUpdate as any)?.commands?.[0]).toMatchObject({
      playerId: 'agent',
      unitIds: ['unit_0'],
      targetX: 20,
      targetZ: 10,
      queue: false,
    });
    expect((tickUpdate as any)?.commands?.[1]).toMatchObject({
      playerId: 'agent',
      unitIds: ['test-resupply-point'],
      unitType: 'sdf_trooper',
      targetX: 12,
      targetZ: 8,
      moveType: 'fast',
    });
    expect((tickUpdate as any)?.commands?.[2]).toMatchObject({
      playerId: 'agent',
      unitIds: ['unit_0'],
      targetUnitId: 'unit_1',
    });
    expect((tickUpdate as any)?.commands?.[3]).toMatchObject({
      playerId: 'agent',
      unitIds: ['unit_0'],
      type: 6,
    });

    expect(messages.find((message) => message.requestId === 'observer-1')).toMatchObject({
      type: 'state_snapshot',
      view: 'observer',
      tick: 1,
    });
    expect(messages.find((message) => message.requestId === 'raw-move-1')).toMatchObject({
      type: 'action_accepted',
      action: 'raw_command',
    });
    expect(messages.find((message) => message.requestId === 'reinforce-default-1')).toMatchObject({
      type: 'action_accepted',
      action: 'queue_reinforcement',
    });
    expect(messages.find((message) => message.type === 'step_completed' && message.requestId === 'step-2')).toMatchObject({
      ticks: 2,
      tick: 3,
    });
    expect(messages.find((message) => message.type === 'wait_completed' && message.requestId === 'wait-1')).toMatchObject({
      ticks: 1,
      tick: 4,
    });
    expect(messages.find((message) => message.requestId === 'snapshot-2')).toMatchObject({
      type: 'state_snapshot',
      view: 'player',
      tick: 4,
      team: 'player',
      playerId: 'agent',
    });
  });

  it('rejects malformed, missing, and unauthorized actions with stable codes', async () => {
    const result = await runJsonMode([], [
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42}',
      '{"requestId":"owner-1","action":"move","unitIds":["unit_1"],"target":{"x":20,"z":10}}',
      '{"requestId":"unknown-unit-1","action":"attack","unitIds":["missing-unit"],"targetUnitId":"unit_0"}',
      '{"requestId":"missing-target-1","action":"attack","unitIds":["unit_0"]}',
      '{"requestId":"shape-1","action":"move","unitIds":"oops","target":{"x":20,"z":10}}',
      '{"requestId":"unknown-reinforcement-1","action":"queue_reinforcement","entryPointId":"test-resupply-point","unitType":"not_a_unit","target":{"x":0,"z":0}}',
      '{"requestId":"bad-raw-1","action":"raw_command","command":{}}',
      '{"requestId":"bad-1","action":"fly_to_moon"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const ownerRejected = messages.find((message) => message.type === 'action_rejected' && message.requestId === 'owner-1');
    const unknownUnitRejected = messages.find((message) => message.type === 'action_rejected' && message.requestId === 'unknown-unit-1');
    const missingTargetRejected = messages.find((message) => message.type === 'action_rejected' && message.requestId === 'missing-target-1');
    const shapeRejected = messages.find((message) => message.type === 'action_rejected' && message.requestId === 'shape-1');
    const unknownActionRejected = messages.find((message) => message.type === 'action_rejected' && message.requestId === 'bad-1');

    expect(ownerRejected).toMatchObject({
      type: 'action_rejected',
      code: 'invalid_ownership',
    });
    expect(unknownUnitRejected).toMatchObject({
      type: 'action_rejected',
      code: 'unknown_unit',
    });
    expect(missingTargetRejected).toMatchObject({
      type: 'action_rejected',
      code: 'missing_target',
    });
    expect(shapeRejected).toMatchObject({
      type: 'action_rejected',
      code: 'invalid_payload',
    });
    expect(messages.find((message) => message.requestId === 'unknown-reinforcement-1')).toMatchObject({
      type: 'action_rejected',
      code: 'unknown_unit',
    });
    expect(messages.find((message) => message.requestId === 'bad-raw-1')).toMatchObject({
      type: 'action_rejected',
      code: 'invalid_payload',
    });
    expect(unknownActionRejected).toMatchObject({
      type: 'action_rejected',
      code: 'unknown_action',
    });
  });
});
