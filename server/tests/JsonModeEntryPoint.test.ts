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

describe('json-mode entry point', () => {
  it('prints CLI help when invoked with --help', async () => {
    const result = await runJsonMode(['--', '--help']);

    expect(result.exitCode).toBe(0);
    expect(result.stdout).toContain('JSON Mode');
    expect(result.stdout).toContain('agent-vs-ai');
    expect(result.stdout).toContain('two-agent');
    expect(result.stdout).toContain('create_lobby');
    expect(result.stdout).toContain('join_lobby');
    expect(result.stdout).toContain('set_player_ready');
    expect(result.stdout).toContain('start_multiplayer_session');
    expect(result.stdout).toContain('disconnect_player');
    expect(result.stdout).toContain('reconnect_player');
    expect(result.stdout).toContain('Scenario fixtures');
    expect(result.stdout).toContain('movement_ready');
    expect(result.stdout).toContain('attack_duel');
    expect(result.stdout).toContain('reinforcement_ready');
    expect(result.stdout).toContain('transport_loaded');
    expect(result.stdout).toContain('capture_zone_race');
    expect(result.stdout).toContain('near_victory');
    expect(result.stdout).toContain('reconnect_ready');
    expect(result.stdout).toContain('unload');
    expect(result.stdout).toContain('stop');
    expect(result.stdout).toContain('help');
    expect(result.stdout).toContain('quit');
    expect(result.stdout).toContain('summary');
    expect(result.stdout).toContain('gameplay');
    expect(result.stdout).toContain('diagnostic');
    expect(result.stdout).toContain('combat');
    expect(result.stdout).toContain('movement');
    expect(result.stdout).toContain('economy');
    expect(result.stdout).toContain('visibility');
    expect(result.stdout).toContain('commands');
    expect(result.stdout).toContain('rng');
    expect(result.stdout).toContain('performance');
    expect(result.stdout).toContain('Examples');
  });

  it('handles in-protocol help, recoverable rejection, and quit', async () => {
    const result = await runJsonMode([], [
      '{"requestId":"help-1","action":"help"}',
      '{"requestId":"bad-1","action":"fly_to_moon"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    expect(messages).toHaveLength(3);
    expect(messages[0]).toMatchObject({
      type: 'help',
      requestId: 'help-1',
      scenarioFixtures: ['movement_ready', 'attack_duel', 'reinforcement_ready', 'transport_loaded', 'capture_zone_race', 'near_victory', 'reconnect_ready'],
    });
    expect(messages[1]).toMatchObject({
      type: 'action_rejected',
      requestId: 'bad-1',
      code: 'unknown_action',
    });
    expect(messages[2]).toMatchObject({
      type: 'session_ended',
      requestId: 'quit-1',
      reason: 'quit',
    });
  });
});
