import { describe, expect, it } from 'bun:test';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';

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

describe('json-mode acceptance smoke', () => {
  it('prints CLI help for the terminal entry point', async () => {
    const result = await runJsonMode(['--', '--help']);

    expect(result.exitCode).toBe(0);
    expect(result.stdout).toContain('JSON Mode');
    expect(result.stdout).toContain('agent-vs-ai');
    expect(result.stdout).toContain('two-agent');
    expect(result.stdout).toContain('requestId');
    expect(result.stdout).toContain('--record');
  });

  it('runs the first-milestone agent-vs-ai smoke flow and records the exact NDJSON transcript', async () => {
    const recordPath = join(serverDir, '.scratch', 'json-mode', 'acceptance-smoke', 'transcript.ndjson');

    try {
      const result = await runJsonMode(['--', '--record', recordPath], [
        '{"requestId":"help-1","action":"help"}',
        '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay","categories":["commands","visibility"]}}',
        '{"requestId":"snapshot-1","action":"snapshot","view":"player"}',
        '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":24,"z":0}}',
        '{"requestId":"bad-1","action":"fly_to_moon"}',
        '{"requestId":"step-1","action":"step","ticks":4}',
        '{"requestId":"quit-1","action":"quit"}',
      ]);

      expect(result.exitCode).toBe(0);
      expect(existsSync(recordPath)).toBe(true);

      const stdoutMessages = parseNdjson(result.stdout);
      const fileMessages = parseNdjson(readFileSync(recordPath, 'utf8'));

      expect(stdoutMessages).toEqual(fileMessages);
      expect(stdoutMessages[0]).toMatchObject({
        type: 'transcript_started',
        recordPath,
      });
      expect(stdoutMessages[1]).toMatchObject({
        type: 'help',
        requestId: 'help-1',
      });

      const sessionStarted = stdoutMessages.find((message) => message.type === 'session_started' && message.requestId === 'start-1');
      const snapshot = stdoutMessages.find((message) => message.type === 'state_snapshot' && message.requestId === 'snapshot-1');
      const moveAccepted = stdoutMessages.find((message) => message.type === 'action_accepted' && message.requestId === 'move-1');
      const invalidAction = stdoutMessages.find((message) => message.type === 'action_rejected' && message.requestId === 'bad-1');
      const stepCompleted = stdoutMessages.find((message) => message.type === 'step_completed' && message.requestId === 'step-1');
      const tickUpdate = stdoutMessages.find((message) => message.type === 'tick_update');
      const sessionEnded = stdoutMessages.at(-1);

      expect(sessionStarted).toMatchObject({
        type: 'session_started',
        mode: 'agent-vs-ai',
        mapSize: 'small',
        seed: 42,
      });
      expect(Array.isArray((sessionStarted as { snapshot?: { visibleUnits?: unknown[] } } | undefined)?.snapshot?.visibleUnits)).toBe(true);
      expect(((sessionStarted as { snapshot?: { visibleUnits?: unknown[] } } | undefined)?.snapshot?.visibleUnits ?? []).length).toBeGreaterThan(0);
      expect(snapshot).toMatchObject({
        type: 'state_snapshot',
        requestId: 'snapshot-1',
        view: 'player',
        playerId: 'agent',
      });
      expect(moveAccepted).toMatchObject({
        type: 'action_accepted',
        requestId: 'move-1',
        action: 'move',
      });
      expect(invalidAction).toMatchObject({
        type: 'action_rejected',
        requestId: 'bad-1',
        code: 'unknown_action',
      });
      expect(stepCompleted).toMatchObject({
        type: 'step_completed',
        requestId: 'step-1',
        ticks: 4,
        tick: 4,
      });
      expect(Array.isArray((tickUpdate as { commands?: unknown[] } | undefined)?.commands)).toBe(true);
      expect(((tickUpdate as { commands?: Array<{ playerId?: string }> } | undefined)?.commands ?? []).some((command) => command.playerId === 'agent')).toBe(true);
      expect(((tickUpdate as { commands?: Array<{ playerId?: string }> } | undefined)?.commands ?? []).some((command) => command.playerId === 'enemy')).toBe(true);
      expect(sessionEnded).toMatchObject({
        type: 'session_ended',
        requestId: 'quit-1',
        reason: 'quit',
      });
    } finally {
      rmSync(dirname(recordPath), { recursive: true, force: true });
    }
  });

  it('exercises two-agent mode through the same protocol', async () => {
    const result = await runJsonMode([], [
      '{"requestId":"start-1","action":"start_session","mode":"two-agent","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
      '{"requestId":"agent-move-1","action":"move","playerId":"agent","unitIds":["unit_0"],"target":{"x":32,"z":0}}',
      '{"requestId":"enemy-move-1","action":"move","playerId":"enemy","unitIds":["unit_1"],"target":{"x":-32,"z":0}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = messages.find((message) => message.type === 'session_started' && message.requestId === 'start-1');
    const stepCompleted = messages.find((message) => message.type === 'step_completed' && message.requestId === 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      mode: 'two-agent',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      ticks: 1,
      tick: 1,
    });
    expect(Array.isArray((tickUpdate as { commands?: unknown[] } | undefined)?.commands)).toBe(true);
    expect(((tickUpdate as { commands?: Array<{ playerId?: string }> } | undefined)?.commands ?? []).some((command) => command.playerId === 'agent')).toBe(true);
    expect(((tickUpdate as { commands?: Array<{ playerId?: string }> } | undefined)?.commands ?? []).some((command) => command.playerId === 'enemy')).toBe(true);
  });
});
