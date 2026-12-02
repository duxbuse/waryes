import { describe, expect, it } from 'bun:test';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

const serverDir = join(import.meta.dir, '..');

describe('json-mode recording', () => {
  it('rejects record paths outside the workspace without writing files', async () => {
    const outsideRoot = mkdtempSync(join(tmpdir(), 'waryes-json-mode-outside-'));
    const recordPath = join(outsideRoot, 'runs', 'blocked.ndjson');

    try {
      const proc = Bun.spawn({
        cmd: ['bun', 'run', 'json-mode', '--', '--record', recordPath],
        cwd: serverDir,
        stdin: 'ignore',
        stdout: 'ignore',
        stderr: 'pipe',
      });
      const [exitCode, stderr] = await Promise.all([
        proc.exited,
        new Response(proc.stderr).text(),
      ]);

      expect(exitCode).not.toBe(0);
      expect(stderr).toContain('record');
      expect(stderr).toContain('workspace');
      expect(existsSync(recordPath)).toBe(false);
    } finally {
      rmSync(outsideRoot, { recursive: true, force: true });
    }
  });
});
