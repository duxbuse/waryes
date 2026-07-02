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

describe('json-mode event detail profiles', () => {
  it('emits a concise summary stream and a richer gameplay stream for the same playthrough', async () => {
    const summaryResult = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"summary"}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    const gameplayResult = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(summaryResult.exitCode).toBe(0);
    expect(gameplayResult.exitCode).toBe(0);

    const summaryMessages = parseNdjson(summaryResult.stdout);
    const gameplayMessages = parseNdjson(gameplayResult.stdout);

    expect(summaryMessages.some((message) => message.type === 'tick_update')).toBe(false);
    expect(summaryMessages.some((message) => message.type === 'step_summary')).toBe(true);

    expect(gameplayMessages.some((message) => message.type === 'tick_update')).toBe(true);
    expect(gameplayMessages.some((message) => message.type === 'step_summary')).toBe(true);
    expect(gameplayMessages.length).toBeGreaterThan(summaryMessages.length);
  });

  it('switches to diagnostic detail and emits category-specific events', async () => {
    const result = await runJsonMode([
      '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"summary"}}',
      '{"requestId":"set-1","action":"set_detail_profile","profile":"diagnostic","categories":["commands","performance","visibility"]}',
      '{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":20,"z":0}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const profileSet = findMessage(messages, 'set-1');
    const moveAccepted = findMessage(messages, 'move-1');
    const stepCompleted = messages.find((message) => message.type === 'step_completed' && message.requestId === 'step-1');
    const stepSummary = messages.find((message) => message.type === 'step_summary' && message.requestId === 'step-1');

    expect(profileSet).toMatchObject({
      type: 'detail_profile_set',
      profile: 'diagnostic',
      categories: ['commands', 'performance', 'visibility'],
    });
    expect(moveAccepted).toMatchObject({
      type: 'action_accepted',
      action: 'move',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      ticks: 1,
    });
    expect(stepSummary).toMatchObject({
      type: 'step_summary',
      profile: 'diagnostic',
      categories: ['commands', 'performance', 'visibility'],
    });

    expect(messages.some((message) => message.type === 'command_trace')).toBe(true);
    expect(messages.some((message) => message.type === 'step_performance')).toBe(true);
    expect(messages.some((message) => message.type === 'visibility_summary')).toBe(true);
  });
});
