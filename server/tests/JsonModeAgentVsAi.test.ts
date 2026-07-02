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

describe('json-mode agent-vs-ai mode', () => {
  it('drives an enemy side through the same stepped authoritative simulation', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
      '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":36,"z":0}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(findMessageByType(messages, 'session_started', 'start-1')).toMatchObject({
      type: 'session_started',
      mode: 'agent-vs-ai',
      playerId: 'agent',
      opponentId: 'enemy',
    });
    expect(findMessage(messages, 'move-1')).toMatchObject({
      type: 'action_accepted',
      action: 'move',
    });
    expect(findMessageByType(messages, 'step_completed', 'step-1')).toMatchObject({
      type: 'step_completed',
      ticks: 1,
      tick: 1,
    });

    const tickUpdate = messages.find((message) => message.type === 'tick_update' && message.tick === 1);
    expect(tickUpdate).toBeDefined();

    const commands = Array.isArray(tickUpdate?.commands) ? tickUpdate?.commands as Array<Record<string, unknown>> : [];
    expect(commands.some((command) => command.playerId === 'agent')).toBe(true);
    expect(commands.some((command) => command.playerId === 'enemy')).toBe(true);
  });
});
