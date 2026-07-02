import { describe, expect, it } from 'bun:test';
import { join } from 'node:path';
import { jsonModeHelpSpec } from '../json-mode';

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

describe('json-mode guide parity', () => {
  it('keeps CLI help and in-protocol help aligned with the published guide', async () => {
    const cliHelp = await runJsonMode(['--', '--help']);
    expect(cliHelp.exitCode).toBe(0);

    for (const value of [
      ...jsonModeHelpSpec.modes,
      ...jsonModeHelpSpec.observationViews,
      ...jsonModeHelpSpec.options,
      ...jsonModeHelpSpec.actions,
      ...jsonModeHelpSpec.eventDetailProfiles,
      ...jsonModeHelpSpec.eventDetailCategories,
      jsonModeHelpSpec.requestCorrelation,
      jsonModeHelpSpec.rejectionBehavior,
      jsonModeHelpSpec.recording,
      ...jsonModeHelpSpec.examples,
    ]) {
      expect(cliHelp.stdout).toContain(value);
    }

    const protocolHelp = await runJsonMode([], ['{"requestId":"help-1","action":"help"}']);
    expect(protocolHelp.exitCode).toBe(0);

    const messages = parseNdjson(protocolHelp.stdout);
    expect(messages).toHaveLength(1);
    expect(messages[0]).toMatchObject({
      type: 'help',
      requestId: 'help-1',
      modes: jsonModeHelpSpec.modes,
      observationViews: jsonModeHelpSpec.observationViews,
      options: jsonModeHelpSpec.options,
      actions: jsonModeHelpSpec.actions,
      eventDetailProfiles: jsonModeHelpSpec.eventDetailProfiles,
      eventDetailCategories: jsonModeHelpSpec.eventDetailCategories,
      requestCorrelation: jsonModeHelpSpec.requestCorrelation,
      rejectionBehavior: jsonModeHelpSpec.rejectionBehavior,
      recording: jsonModeHelpSpec.recording,
      examples: jsonModeHelpSpec.examples,
    });
  });
});
