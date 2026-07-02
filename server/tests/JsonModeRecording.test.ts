import { describe, expect, it } from 'bun:test';
import { existsSync, mkdtempSync, rmSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';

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

describe('json-mode recording', () => {
  it('does not create transcript files by default', async () => {
    const root = mkdtempSync(join(tmpdir(), 'waryes-json-mode-recording-'));
    const recordPath = join(root, 'runs', 'default.ndjson');

    try {
      const result = await runJsonMode([], [
        '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42}',
        '{"requestId":"quit-1","action":"quit"}',
      ]);

      expect(result.exitCode).toBe(0);
      expect(existsSync(recordPath)).toBe(false);
      expect(existsSync(dirname(recordPath))).toBe(false);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('records the same NDJSON stream to disk when --record is passed', async () => {
    const recordDirectory = join(serverDir, '.scratch', 'json-mode', 'runs', 'recording-test');
    const recordPath = join(recordDirectory, 'smoke.ndjson');

    try {
      const result = await runJsonMode(['--', '--record', recordPath], [
        '{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}',
        '{"requestId":"snapshot-1","action":"snapshot","view":"player"}',
        '{"requestId":"step-1","action":"step","ticks":1}',
        '{"requestId":"quit-1","action":"quit"}',
      ]);

      expect(result.exitCode).toBe(0);
      expect(existsSync(recordPath)).toBe(true);

      const stdoutMessages = parseNdjson(result.stdout);
      const fileMessages = parseNdjson(readFileSync(recordPath, 'utf8'));

      expect(stdoutMessages).toEqual(fileMessages);
      expect(stdoutMessages[0]).toMatchObject({
        type: 'transcript_started',
      });
      expect(stdoutMessages.some((message) => message.type === 'session_started')).toBe(true);
      expect(stdoutMessages.some((message) => message.type === 'step_completed')).toBe(true);
      expect(stdoutMessages.at(-1)).toMatchObject({
        type: 'session_ended',
        reason: 'quit',
      });
    } finally {
      rmSync(recordDirectory, { recursive: true, force: true });
    }
  });

  it('rejects record paths outside the workspace without writing files', async () => {
    const outsideRoot = mkdtempSync(join(tmpdir(), 'waryes-json-mode-outside-'));
    const recordPath = join(outsideRoot, 'runs', 'blocked.ndjson');

    try {
      const result = await runJsonMode(['--', '--record', recordPath]);

      expect(result.exitCode).not.toBe(0);
      expect(result.stderr).toContain('record');
      expect(result.stderr).toContain('workspace');
      expect(existsSync(recordPath)).toBe(false);
    } finally {
      rmSync(outsideRoot, { recursive: true, force: true });
    }
  });
});
