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

describe('json-mode observations', () => {
  it('defaults snapshot requests to the player-limited view', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42}',
      '{"requestId":"snapshot-default","action":"snapshot"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const snapshot = findMessage(messages, 'snapshot-default');

    expect(snapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'snapshot-default',
      view: 'player',
      tick: 0,
    });
    expect((snapshot as any)?.units).toBeUndefined();
    expect((snapshot as any)?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(false);
  });

  it('keeps player snapshots limited while observer snapshots expose the full state', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42}',
      '{"requestId":"player-1","action":"snapshot","view":"player"}',
      '{"requestId":"observer-1","action":"snapshot","view":"observer"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessage(messages, 'start-1');
    const playerSnapshot = findMessage(messages, 'player-1');
    const observerSnapshot = findMessage(messages, 'observer-1');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      snapshot: {
        view: 'player',
      },
    });

    expect((sessionStarted as any)?.snapshot?.tick).toBe(0);
    expect((sessionStarted as any)?.snapshot?.phase).toBeDefined();
    expect((sessionStarted as any)?.snapshot?.score).toBeDefined();
    expect(Array.isArray((sessionStarted as any)?.snapshot?.ownedUnits)).toBe(true);
    expect((sessionStarted as any)?.snapshot?.ownedUnits?.some((unit: { id?: string }) => unit.id === 'unit_0')).toBe(true);
    expect(Array.isArray((sessionStarted as any)?.snapshot?.visibleEnemyUnits)).toBe(true);
    expect((sessionStarted as any)?.snapshot?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_1')).toBe(true);
    expect((sessionStarted as any)?.snapshot?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(false);
    expect((sessionStarted as any)?.snapshot?.units).toBeUndefined();

    expect(playerSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'player-1',
      view: 'player',
      tick: 0,
    });
    expect((playerSnapshot as any)?.phase).toBeDefined();
    expect((playerSnapshot as any)?.score).toBeDefined();
    expect(Array.isArray((playerSnapshot as any)?.ownedUnits)).toBe(true);
    expect((playerSnapshot as any)?.ownedUnits?.some((unit: { id?: string }) => unit.id === 'unit_0')).toBe(true);
    expect(Array.isArray((playerSnapshot as any)?.visibleEnemyUnits)).toBe(true);
    expect((playerSnapshot as any)?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_1')).toBe(true);
    expect((playerSnapshot as any)?.visibleEnemyUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(false);
    expect((playerSnapshot as any)?.visibleUnits?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(false);
    expect((playerSnapshot as any)?.units).toBeUndefined();
    expect(Array.isArray((playerSnapshot as any)?.publicState?.captureZones)).toBe(true);

    expect(observerSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'observer-1',
      view: 'observer',
      tick: 0,
    });
    expect((observerSnapshot as any)?.phase).toBeDefined();
    expect((observerSnapshot as any)?.score).toBeDefined();
    expect(Array.isArray((observerSnapshot as any)?.units)).toBe(true);
    expect((observerSnapshot as any)?.units?.some((unit: { id?: string }) => unit.id === 'unit_1')).toBe(true);
    expect((observerSnapshot as any)?.units?.some((unit: { id?: string }) => unit.id === 'unit_hidden')).toBe(true);
    expect((observerSnapshot as any)?.ownedUnits).toBeUndefined();
    expect((observerSnapshot as any)?.visibleEnemyUnits).toBeUndefined();
  });
});
