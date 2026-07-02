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

describe('json-mode multiplayer reconnect lifecycle', () => {
  it('pauses a multiplayer session on disconnect and resumes it on reconnect', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0010","playerId":"host","playerName":"Host","mapSize":"small","seed":133,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0010","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0010","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0010","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0010","detail":{"profile":"gameplay","scenario":"reconnect_ready"}}',
      '{"requestId":"disconnect-1","action":"disconnect_player","lobbyCode":"LIFE-0010","playerId":"host"}',
      '{"requestId":"paused-step-1","action":"step","ticks":1}',
      '{"requestId":"reconnect-1","action":"reconnect_player","lobbyCode":"LIFE-0010","playerId":"host"}',
      '{"requestId":"resume-step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const disconnectAccepted = findMessageByType(messages, 'action_accepted', 'disconnect-1');
    const pausedStepRejected = findMessageByType(messages, 'action_rejected', 'paused-step-1');
    const reconnectAccepted = findMessageByType(messages, 'action_accepted', 'reconnect-1');
    const resumeStepCompleted = findMessageByType(messages, 'step_completed', 'resume-step-1');
    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const pauseEvent = messages.find((message) => message.type === 'game_event' && message.eventType === 'pause_for_reconnect');
    const resumeEvent = messages.find((message) => message.type === 'game_event' && message.eventType === 'reconnect_resumed');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'reconnect_ready',
      },
    });
    expect(disconnectAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'disconnect-1',
      action: 'disconnect_player',
    });
    expect(pauseEvent).toMatchObject({
      type: 'game_event',
      eventType: 'pause_for_reconnect',
      playerId: 'host',
      reconnectWindow: 30,
    });
    expect(pausedStepRejected).toMatchObject({
      type: 'action_rejected',
      requestId: 'paused-step-1',
      code: 'session_paused',
    });
    expect(reconnectAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'reconnect-1',
      action: 'reconnect_player',
    });
    expect(resumeEvent).toMatchObject({
      type: 'game_event',
      eventType: 'reconnect_resumed',
      playerId: 'host',
    });
    expect(resumeStepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'resume-step-1',
      ticks: 1,
      tick: 1,
    });
    expect(hostSnapshot).toMatchObject({
      type: 'state_snapshot',
      requestId: 'host-snapshot-1',
      view: 'player',
      playerId: 'host',
      team: 'player',
    });
  });
});
