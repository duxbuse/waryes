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

describe('json-mode multiplayer scenario fixtures', () => {
  it('starts a movement_ready session with no resupply point and no visible enemy units', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0003","playerId":"host","playerName":"Host","mapSize":"small","seed":126,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0003","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0003","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0003","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0003","detail":{"profile":"gameplay","scenario":"movement_ready"}}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'movement_ready',
      },
    });
    expect((sessionStarted as { resupplyPointIds?: unknown[] }).resupplyPointIds).toEqual([]);

    const playerSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{ playerId?: string; visibleEnemyUnits?: unknown[]; suggestedActions?: string[] }>;
    }).playerSnapshots;
    expect(Array.isArray(playerSnapshots)).toBe(true);
    expect(playerSnapshots).toHaveLength(2);
    expect(playerSnapshots?.[0]?.visibleEnemyUnits).toHaveLength(0);
    expect(playerSnapshots?.[0]?.suggestedActions).toContain('move');
    expect(playerSnapshots?.[0]?.suggestedActions).not.toContain('queue_reinforcement');
  });

  it('moves a host unit through a movement_ready transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0004","playerId":"host","playerName":"Host","mapSize":"small","seed":127,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0004","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0004","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0004","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0004","detail":{"profile":"gameplay","scenario":"movement_ready"}}',
      '{"requestId":"move-1","action":"move","playerId":"host","unitIds":["unit_0"],"target":{"x":30,"z":0}}',
      '{"requestId":"step-1","action":"step","ticks":10}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const moveAccepted = findMessageByType(messages, 'action_accepted', 'move-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }

    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const startSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{
        playerId?: string;
        ownedUnits?: Array<{ id?: string; x?: number; y?: number; z?: number }>;
      }>;
    }).playerSnapshots ?? [];
    const hostStartSnapshot = startSnapshots.find((snapshot) => snapshot.playerId === 'host');
    const initialHostUnit = hostStartSnapshot?.ownedUnits?.find((unit) => unit.id === 'unit_0');
    const movedHostUnit = (hostSnapshot as {
      ownedUnits?: Array<{ id?: string; x?: number; y?: number; z?: number }>;
    }).ownedUnits?.find((unit) => unit.id === 'unit_0');
    const tickCommands = Array.isArray((tickUpdate as { commands?: unknown[] }).commands)
      ? (tickUpdate as { commands: Array<{ playerId?: string; type?: number }> }).commands
      : [];

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'movement_ready',
      },
    });
    expect(moveAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'move-1',
      action: 'move',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 10,
      tick: 10,
    });
    expect(initialHostUnit).toBeDefined();
    expect(movedHostUnit).toBeDefined();
    expect([movedHostUnit?.x, movedHostUnit?.y, movedHostUnit?.z]).not.toEqual([
      initialHostUnit?.x,
      initialHostUnit?.y,
      initialHostUnit?.z,
    ]);
    expect(tickCommands.some((command) => command.playerId === 'host' && command.type === 1)).toBe(true);
  });

  it('damages the enemy unit in an attack_duel transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0005","playerId":"host","playerName":"Host","mapSize":"small","seed":128,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0005","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0005","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0005","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0005","detail":{"profile":"gameplay","scenario":"attack_duel"}}',
      '{"requestId":"attack-1","action":"attack","playerId":"host","unitIds":["unit_0"],"targetUnitId":"unit_1"}',
      '{"requestId":"step-1","action":"step","ticks":2}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const attackAccepted = findMessageByType(messages, 'action_accepted', 'attack-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }

    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const startSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{
        playerId?: string;
        visibleEnemyUnits?: Array<{ id?: string; health?: number }>;
      }>;
    }).playerSnapshots ?? [];
    const hostStartSnapshot = startSnapshots.find((snapshot) => snapshot.playerId === 'host');
    const initialTarget = hostStartSnapshot?.visibleEnemyUnits?.find((unit) => unit.id === 'unit_1');
    const postTarget = (hostSnapshot as {
      visibleEnemyUnits?: Array<{ id?: string; health?: number }>;
    }).visibleEnemyUnits?.find((unit) => unit.id === 'unit_1');
    const tickCommands = Array.isArray((tickUpdate as { commands?: unknown[] }).commands)
      ? (tickUpdate as { commands: Array<{ playerId?: string; type?: number }> }).commands
      : [];

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'attack_duel',
      },
    });
    expect(attackAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'attack-1',
      action: 'attack',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 2,
      tick: 2,
    });
    expect(initialTarget).toBeDefined();
    expect(postTarget?.health ?? 0).toBeLessThan(initialTarget?.health ?? 0);
    expect(tickCommands.some((command) => command.playerId === 'host' && command.type === 4)).toBe(true);
  });

  it('spawns a reinforcement unit in a reinforcement_ready transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0006","playerId":"host","playerName":"Host","mapSize":"small","seed":129,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0006","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0006","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0006","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0006","detail":{"profile":"gameplay","scenario":"reinforcement_ready"}}',
      '{"requestId":"reinforce-1","action":"queue_reinforcement","playerId":"host","entryPointId":"test-resupply-point","unitType":"sdf_trooper","target":{"x":8,"z":8},"moveType":"fast"}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const reinforceAccepted = findMessageByType(messages, 'action_accepted', 'reinforce-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }

    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const startSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{
        playerId?: string;
        ownedUnits?: Array<{ id?: string }>;
        suggestedActions?: string[];
      }>;
      resupplyPointIds?: unknown[];
    }).playerSnapshots ?? [];
    const hostStartSnapshot = startSnapshots.find((snapshot) => snapshot.playerId === 'host');
    const commands = Array.isArray((tickUpdate as { commands?: unknown[] }).commands)
      ? (tickUpdate as { commands: Array<{ playerId?: string; type?: number; unitIds?: string[]; unitType?: string; targetX?: number; targetZ?: number; moveType?: string }> }).commands
      : [];

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'reinforcement_ready',
      },
    });
    expect((sessionStarted as { resupplyPointIds?: unknown[] }).resupplyPointIds).toContain('test-resupply-point');
    expect(hostStartSnapshot?.suggestedActions).toContain('queue_reinforcement');
    expect(reinforceAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'reinforce-1',
      action: 'queue_reinforcement',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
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
    expect(commands.some((command) => command.playerId === 'host' && command.type === 14)).toBe(true);
    expect(commands.some((command) => command.playerId === 'host' && command.unitIds?.[0] === 'test-resupply-point')).toBe(true);
    expect(commands.some((command) => command.playerId === 'host' && command.unitType === 'sdf_trooper' && command.targetX === 8 && command.targetZ === 8 && command.moveType === 'fast')).toBe(true);
  });

  it('captures a zone and increases score in a capture_zone_race transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0007","playerId":"host","playerName":"Host","mapSize":"small","seed":130,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0007","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0007","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0007","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0007","detail":{"profile":"gameplay","scenario":"capture_zone_race"}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update' && message.tick === 1);
    const captureZoneChanged = messages.find((message) => message.type === 'capture_zone_changed' && message.requestId === 'step-1');
    const scoreChanged = messages.find((message) => message.type === 'score_changed' && message.requestId === 'step-1');
    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'capture_zone_race',
      },
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });
    expect(tickUpdate).toMatchObject({
      type: 'tick_update',
      tick: 1,
    });
    expect(captureZoneChanged).toMatchObject({
      type: 'capture_zone_changed',
      requestId: 'step-1',
    });
    expect((captureZoneChanged as { captureZone?: { owner?: string; captureProgress?: number } }).captureZone).toMatchObject({
      owner: 'player',
      captureProgress: 100,
    });
    expect(scoreChanged).toMatchObject({
      type: 'score_changed',
      requestId: 'step-1',
    });
    expect((scoreChanged as { score?: { player?: number } }).score?.player).toBeGreaterThan(0);
    expect((tickUpdate as { publicState?: { score?: { player?: number } } }).publicState?.score?.player).toBeGreaterThan(0);
    expect((hostSnapshot as { publicState?: { captureZones?: Array<{ owner?: string; captureProgress?: number }>; score?: { player?: number } } }).publicState?.captureZones?.[0]).toMatchObject({
      owner: 'player',
      captureProgress: 100,
    });
    expect((hostSnapshot as { publicState?: { score?: { player?: number } } }).publicState?.score?.player).toBeGreaterThan(0);
  });

  it('broadcasts victory in a near_victory transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0008","playerId":"host","playerName":"Host","mapSize":"small","seed":131,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0008","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0008","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0008","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0008","detail":{"profile":"gameplay","scenario":"near_victory"}}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const victory = messages.find((message) => message.type === 'game_event' && message.eventType === 'victory');
    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'near_victory',
      },
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });
    expect(victory).toMatchObject({
      type: 'game_event',
      eventType: 'victory',
      winner: 'player',
    });
    expect((victory as { score?: { player?: number } }).score?.player).toBeGreaterThanOrEqual(2000);
    expect((sessionStarted as { snapshot?: { publicState?: { score?: { player?: number } } } }).snapshot?.publicState?.score?.player).toBe(1999);
    expect((hostSnapshot as { publicState?: { victory?: string | null; score?: { player?: number } } }).publicState?.victory).toBe('player');
    expect((hostSnapshot as { publicState?: { score?: { player?: number } } }).publicState?.score?.player).toBeGreaterThanOrEqual(2000);
  });

  it('unloads a mounted passenger through a transport_loaded transcript', async () => {
    const result = await runJsonMode([
      '{"requestId":"create-1","action":"create_lobby","lobbyCode":"LIFE-0009","playerId":"host","playerName":"Host","mapSize":"small","seed":132,"deckId":"host-deck"}',
      '{"requestId":"join-1","action":"join_lobby","lobbyCode":"LIFE-0009","playerId":"guest","playerName":"Guest","deckId":"guest-deck"}',
      '{"requestId":"ready-host-1","action":"set_player_ready","lobbyCode":"LIFE-0009","playerId":"host","ready":true}',
      '{"requestId":"ready-guest-1","action":"set_player_ready","lobbyCode":"LIFE-0009","playerId":"guest","ready":true}',
      '{"requestId":"start-1","action":"start_multiplayer_session","lobbyCode":"LIFE-0009","detail":{"profile":"gameplay","scenario":"transport_loaded"}}',
      '{"requestId":"unload-1","action":"unload","playerId":"host","unitIds":["unit_0"]}',
      '{"requestId":"step-1","action":"step","ticks":1}',
      '{"requestId":"host-snapshot-1","action":"snapshot","playerId":"host","view":"player"}',
      '{"requestId":"quit-1","action":"quit"}',
    ]);

    expect(result.exitCode).toBe(0);

    const messages = parseNdjson(result.stdout);
    const sessionStarted = findMessageByType(messages, 'session_started', 'start-1');
    const unloadAccepted = findMessageByType(messages, 'action_accepted', 'unload-1');
    const stepCompleted = findMessageByType(messages, 'step_completed', 'step-1');
    const tickUpdate = messages.find((message) => message.type === 'tick_update');
    if (!tickUpdate) {
      throw new Error('Missing tick_update broadcast');
    }

    const hostSnapshot = findMessageByType(messages, 'state_snapshot', 'host-snapshot-1');
    const startSnapshots = (sessionStarted as {
      playerSnapshots?: Array<{
        playerId?: string;
        ownedUnits?: Array<{ id?: string; x?: number; z?: number }>;
        suggestedActions?: string[];
      }>;
    }).playerSnapshots ?? [];
    const hostStartSnapshot = startSnapshots.find((snapshot) => snapshot.playerId === 'host');
    const transportStart = hostStartSnapshot?.ownedUnits?.find((unit) => unit.id === 'unit_0');
    const passengerStart = hostStartSnapshot?.ownedUnits?.find((unit) => unit.id === 'unit_2');
    const passengerAfter = (hostSnapshot as {
      ownedUnits?: Array<{ id?: string; x?: number; z?: number }>;
    }).ownedUnits?.find((unit) => unit.id === 'unit_2');
    const tickCommands = Array.isArray((tickUpdate as { commands?: unknown[] }).commands)
      ? (tickUpdate as { commands: Array<{ playerId?: string; type?: number }> }).commands
      : [];

    expect(sessionStarted).toMatchObject({
      type: 'session_started',
      requestId: 'start-1',
      mode: 'two-agent',
      detail: {
        profile: 'gameplay',
        scenario: 'transport_loaded',
      },
    });
    expect(hostStartSnapshot?.suggestedActions).toContain('unload');
    expect(unloadAccepted).toMatchObject({
      type: 'action_accepted',
      requestId: 'unload-1',
      action: 'unload',
    });
    expect(stepCompleted).toMatchObject({
      type: 'step_completed',
      requestId: 'step-1',
      ticks: 1,
      tick: 1,
    });
    expect(transportStart).toBeDefined();
    expect(passengerStart).toBeDefined();
    expect(passengerAfter).toBeDefined();
    expect([passengerAfter?.x, passengerAfter?.z]).not.toEqual([passengerStart?.x, passengerStart?.z]);
    expect(tickCommands.some((command) => command.playerId === 'host' && command.type === 11)).toBe(true);
  });
});
