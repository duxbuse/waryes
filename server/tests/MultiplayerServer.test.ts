import { afterEach, beforeAll, describe, expect, it } from 'bun:test';
import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { CommandType, createAttackCommand, createMoveCommand, createQueueReinforcementCommand, serializeCommand } from '@shared/multiplayer/CommandProtocol';
import type { GameCommand } from '@shared/multiplayer/CommandProtocol';
import { DEFAULT_MAP_SIZE, GAME_CONSTANTS, MAP_SIZE_IDS } from '@shared/data/types';
import { BIOME_CONFIGS } from '@shared/data/biomeConfigs';
import type { DeckData } from '@shared/data/types';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { getUnitById, loadGameData } from '../game/ServerDataLoader.ts';
import type { GameSession } from '../game/GameSession.ts';
import type { AuthoritativeGame } from '../game/AuthoritativeGame.ts';
import { MultiplayerServer, type MultiplayerServerOptions } from '../server.ts';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

class MockWebSocket {
  readyState = 1;
  readonly sentMessages: string[] = [];

  send(message: string): void {
    this.sentMessages.push(message);
  }
}

function parseMessages(ws: MockWebSocket): any[] {
  return ws.sentMessages.map((message) => JSON.parse(message));
}

function createDeck(id: string, unitPrefix: string): DeckData {
  return {
    id,
    name: `${unitPrefix} deck`,
    divisionId: 'division-alpha',
    activationPoints: 2,
    units: [
      { unitId: `${unitPrefix}-infantry`, veterancy: 0, quantity: 1 },
      { unitId: `${unitPrefix}-armor`, veterancy: 1, quantity: 1 },
    ],
  };
}

beforeAll(loadGameData);
const servers = new Set<MultiplayerServer>();
afterEach(() => {
  for (const server of servers) server.dispose();
  servers.clear();
});

function createServerWithSockets(options: MultiplayerServerOptions = {}) {
  const server = new MultiplayerServer({
    startCleanupTask: false,
    resolveDeck: async (_playerId, deckId) => {
      if (deckId === 'host-deck') return createDeck('host-deck', 'host');
      if (deckId === 'guest-deck') return createDeck('guest-deck', 'guest');
      return null;
    },
    ...options,
  });
  servers.add(server);
  const hostWs = new MockWebSocket();
  const guestWs = new MockWebSocket();

  server.registerConnection('conn-host', hostWs);
  server.registerConnection('conn-guest', guestWs);

  return { server, hostWs, guestWs };
}

function readyPlayers(server: MultiplayerServer, code: string) {
  server.joinLobby(code, 'guest-1', 'Guest One', 'conn-guest');
  server.updatePlayerState(code, 'host-1', { isReady: true });
  server.updatePlayerState(code, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });
}

async function startStoppedMatch(server: MultiplayerServer, seed = 410675) {
  const lobby = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck', seed).lobby!;
  readyPlayers(server, lobby.code);
  expect((await server.startGame(lobby.code, 'host-1')).success).toBe(true);
  const session = server.sessionManager.getSession(lobby.code)!;
  session.game.stop();
  return session;
}

function finishDeployment(session: GameSession, ticks = 1) {
  session.markDeploymentReady('host-1');
  session.markDeploymentReady('guest-1');
  session.game.advanceTicks(ticks);
}

function spawnMatchUnit(game: AuthoritativeGame, id: string, team: 'player' | 'enemy', x: number, z: number,
  unitType = 'sdf_armored_transport', transportCapacity?: number,
) {
  const unitData = getUnitById(unitType)!;
  return game.spawnUnit({
    id,
    name: unitData.name,
    unitType,
    team,
    ownerId: team === 'player' ? 'host-1' : 'guest-1',
    position: new THREE.Vector3(x, game.getElevationAt(x, z), z),
    maxHealth: unitData.health,
    speed: unitData.speed.offRoad,
    rotationSpeed: unitData.speed.rotation,
    unitData: transportCapacity === undefined ? unitData : { ...unitData, transportCapacity },
  });
}

describe('MultiplayerServer combat', () => {
  it('requires a live, visible opposing target in battle and queues confirmed attacks', async () => {
    const { server } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game, lobbyCode } = session;
    const attacker = spawnMatchUnit(game, 'attacker', 'player', -115, -115, 'sdf_centurion_apc');
    const target = spawnMatchUnit(game, 'target', 'enemy', -105, -115);
    const hidden = spawnMatchUnit(game, 'hidden', 'enemy', 120, 120);
    const sendAttack = (unitIds: string[], targetId: string, queue = false) => server.handleGameCommand(
      lobbyCode, 'host-1', serializeCommand(createAttackCommand(game.getTick(), 'host-1', unitIds, targetId, queue)), 'conn-host',
    ).success;

    expect(sendAttack([attacker.id], target.id)).toBe(false);
    finishDeployment(session);

    expect(sendAttack([attacker.id], hidden.id)).toBe(false);
    expect(sendAttack([attacker.id], attacker.id)).toBe(false);
    expect(sendAttack([attacker.id], 'missing')).toBe(false);
    expect(sendAttack([], target.id)).toBe(false);
    expect(sendAttack([target.id], target.id)).toBe(false);

    const move = createMoveCommand(game.getTick(), 'host-1', [attacker.id], -100, -100);
    expect(server.handleGameCommand(lobbyCode, 'host-1', serializeCommand(move), 'conn-host').success).toBe(true);
    expect(sendAttack([attacker.id], target.id, true)).toBe(true);
    game.advanceTicks(1);
    expect(attacker.getCurrentCommand()).toMatchObject({ type: 'move' });
    expect(attacker.getCommandQueue()).toMatchObject([{ type: 'attack', targetUnit: { id: target.id } }]);
  });

  it('sends a destruction notice and immediate state to each player with vision of the destroyed unit', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game, lobbyCode } = session;
    spawnMatchUnit(game, 'observer', 'player', -115, -115);
    const target = spawnMatchUnit(game, 'target', 'enemy', -105, -115);
    const hidden = spawnMatchUnit(game, 'hidden', 'enemy', 120, 120);
    finishDeployment(session, 6);

    const hostSnapshot = session.getPlayerStateSnapshot('host-1');
    expect(hostSnapshot.visibleUnits.map((unit) => unit.id)).toEqual(['observer', target.id]);
    target.takeDamage(target.health);
    target.takeDamage(1);
    game.advanceTicks(1);
    const tick = game.getTick();
    const { x, y, z } = target.simPosition;

    for (const socket of [hostWs, guestWs]) {
      const messages = parseMessages(socket);
      const deaths = messages.filter((message) => message.eventType === 'unit_destroyed');
      expect(deaths).toEqual([{ type: 'game_event', eventType: 'unit_destroyed', lobbyCode, unitId: target.id, tick, x, y, z }]);

      const snapshot = messages.at(-1);
      expect(snapshot).toMatchObject({ type: 'state_snapshot', tick });
      expect(snapshot.visibleUnits.map((unit: { id: string }) => unit.id)).not.toContain(target.id);
    }

    const hostMessages = hostWs.sentMessages.length;
    hidden.takeDamage(hidden.health);
    game.advanceTicks(1);
    expect(hostWs.sentMessages).toHaveLength(hostMessages);
    expect(parseMessages(guestWs).at(-2)).toMatchObject({ eventType: 'unit_destroyed', unitId: hidden.id });
    expect(parseMessages(guestWs).at(-1)).toMatchObject({ type: 'state_snapshot', tick: game.getTick() });

    game.advanceTicks(6);
    expect(parseMessages(hostWs).filter((message) => message.eventType === 'unit_destroyed')).toHaveLength(1);
    expect(parseMessages(guestWs).filter((message) => message.eventType === 'unit_destroyed')).toHaveLength(2);
  });
});

describe('MultiplayerServer transports', () => {
  it('only refunds an empty unarmed vehicle after it reaches the nearest friendly entry', async () => {
    const { server } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game } = session;
    const point = game.currentMap!.resupplyPoints.filter(p => p.team === 'player' && p.isActive).at(-1)!;
    const x = point.x, z = point.z + 38;
    const truck = spawnMatchUnit(game, 'truck', 'player', x, z, 'sdf_transport_truck');
    const squad = spawnMatchUnit(game, 'squad', 'player', x, z, 'sdf_trooper');
    const armed = spawnMatchUnit(game, 'armed', 'player', x + 20, z, 'sdf_centurion_apc');
    const second = spawnMatchUnit(game, 'second', 'player', x - 20, z, 'sdf_transport_truck');
    const host = 'host-1';
    const sell = (id: string, playerId = host, type = CommandType.SellTransport) =>
      game.receiveCommand({ type, playerId, unitIds: [id], tick: game.getTick() });
    expect(sell(truck.id)).toBe(false);
    finishDeployment(session);
    expect(game.tryMount(squad, truck)).toBe(true);
    expect(sell(truck.id)).toBe(false);
    game.unloadAll(truck);
    expect(sell(armed.id)).toBe(false);
    expect(sell(squad.id)).toBe(false);
    expect(sell(truck.id, 'guest-1')).toBe(false);
    const before = game.getPlayerInventory(host);
    expect(sell(truck.id)).toBe(true);
    expect(sell(second.id)).toBe(true);
    game.advanceTicks(10);
    expect(session.getPlayerStateSnapshot(host).visibleUnits.find(u => u.id === truck.id)?.returning).toBe(true);
    expect(truck.getCurrentCommand().target).toMatchObject({ x: point.x, z: point.z });
    expect(game.getPlayerInventory(host)).toEqual(before);
    expect(sell(truck.id)).toBe(false);
    expect(game.tryMount(squad, truck)).toBe(false);
    expect(sell(truck.id, host, CommandType.Stop)).toBe(true);
    game.destroyUnit(second);
    game.advanceTicks(240);
    expect(game.getPlayerInventory(host)).toEqual(before);
    expect(sell(truck.id)).toBe(true);
    game.advanceTicks(240);
    expect(game.getAllUnits('player')).not.toContain(truck);
    expect(game.getPlayerInventory(host)).toEqual({ ...before, credits: before.credits + truck.cost });
    expect(sell(truck.id)).toBe(false);
    expect(game.tryMount(squad, truck)).toBe(false);
    const observer = spawnMatchUnit(game, 'observer', 'enemy', point.x, point.z);
    expect(game.canAutoEngage(observer, truck)).toBe(false);
  });

  it('boards owned infantry, hides it while carried, and restores its original ID at the server unload position', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game, lobbyCode } = session;
    const carrier = spawnMatchUnit(game, 'carrier', 'player', -116, -115);
    const passenger = spawnMatchUnit(game, 'passenger', 'player', -104, -115, 'sdf_trooper');
    const observer = spawnMatchUnit(game, 'observer', 'enemy', -95, -122);
    const send = (side: 'host' | 'guest', type: CommandType, unitIds: string[], extra: Partial<GameCommand> = {}) => {
      const playerId = `${side}-1`;
      const command = { type, unitIds, playerId, tick: game.getTick(), ...extra };
      return server.handleGameCommand(lobbyCode, playerId, serializeCommand(command), `conn-${side}`).success;
    };
    const mount = { targetUnitId: carrier.id };
    expect(send('host', CommandType.Mount, [passenger.id], mount)).toBe(false);
    finishDeployment(session, 6);

    expect(send('host', CommandType.Mount, [passenger.id], { targetUnitId: observer.id })).toBe(false);
    expect(send('host', CommandType.Mount, [carrier.id], { targetUnitId: passenger.id })).toBe(false);
    expect(send('host', CommandType.Unload, [carrier.id])).toBe(false);
    expect(send('host', CommandType.Mount, [passenger.id], mount)).toBe(true);
    game.advanceTicks(1);
    expect(passenger.getCurrentCommand().type).toBe(UnitCommand.Mount);
    expect(passenger.isMounted).toBe(false);
    // At the small-board travel speed, walking to the carrier takes several snapshots.
    for (let i = 0; i < 5 * 60 && !passenger.isMounted; i++) game.advanceTicks(1);
    game.advanceTicks(6 - game.getTick() % 6); // Resume on a snapshot boundary.

    expect(passenger.mountedIn?.id).toBe(carrier.id);
    const visibleUnit = (socket: MockWebSocket, id: string) => parseMessages(socket).at(-1)?.visibleUnits
      .find((unit: { id: string }) => unit.id === id);
    expect(visibleUnit(hostWs, carrier.id)).toMatchObject({ passengerCount: 1 });
    expect(visibleUnit(guestWs, carrier.id)).toBeDefined();
    expect(visibleUnit(guestWs, carrier.id)).not.toHaveProperty('passengerCount');
    for (const socket of [hostWs, guestWs]) expect(visibleUnit(socket, passenger.id)).toBeUndefined();

    expect(send('host', CommandType.Move, [passenger.id], { targetX: -90, targetZ: -125 })).toBe(false);
    expect(send('guest', CommandType.Attack, [observer.id], { targetUnitId: passenger.id })).toBe(false);
    expect(send('guest', CommandType.Unload, [carrier.id])).toBe(false);
    expect(send('host', CommandType.Move, [carrier.id], { targetX: -90, targetZ: -110 })).toBe(true);
    game.advanceTicks(3 * 60);
    expect(carrier.simPosition.x).toBeCloseTo(-90);
    expect(passenger.simPosition.toArray()).toEqual(carrier.simPosition.toArray());
    expect(send('host', CommandType.Unload, [carrier.id])).toBe(true);
    game.advanceTicks(6);

    const dismounted = visibleUnit(hostWs, passenger.id);
    expect(passenger.isMounted).toBe(false);
    expect(visibleUnit(hostWs, carrier.id)).toMatchObject({ passengerCount: 0 });
    expect(dismounted).toBeDefined();
    expect(visibleUnit(guestWs, passenger.id)).toEqual(dismounted);
    expect(dismounted.y).toBeCloseTo(game.getElevationAt(dismounted.x, dismounted.z));
    expect(Math.hypot(dismounted.x - carrier.simPosition.x, dismounted.z - carrier.simPosition.z)).toBeGreaterThan(2);

    observer.simPosition.set(140, 0, 140);
    expect(send('host', CommandType.Mount, [passenger.id], mount)).toBe(true);
    game.advanceTicks(60);
    expect(visibleUnit(hostWs, carrier.id)).toMatchObject({ passengerCount: 1 });
    expect(visibleUnit(guestWs, carrier.id)).toBeUndefined();
    const guestMessages = guestWs.sentMessages.length;
    expect(send('host', CommandType.Unload, [carrier.id])).toBe(true);
    game.advanceTicks(1);
    expect(guestWs.sentMessages).toHaveLength(guestMessages);
    game.advanceTicks(5);
    expect(visibleUnit(guestWs, passenger.id)).toBeUndefined();
  });

  it('frees space when a passenger dies and unloads stranded infantry when the carrier dies', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game } = session;
    const carrier = spawnMatchUnit(game, 'carrier', 'player', -148, -148, 'sdf_armored_transport', 1);
    const first = spawnMatchUnit(game, 'first', 'player', -146, -148, 'sdf_trooper');
    const waiting = spawnMatchUnit(game, 'waiting', 'player', -148, -146, 'sdf_trooper');
    spawnMatchUnit(game, 'observer', 'enemy', -120, -120);
    finishDeployment(session);

    expect(game.tryMount(first, carrier)).toBe(true);
    expect(game.tryMount(waiting, carrier)).toBe(false);
    first.takeDamage(first.health);
    expect(first.isMounted).toBe(false);
    game.advanceTicks(1);
    const sawPassengerDeath = (socket: MockWebSocket) => parseMessages(socket).some((message) =>
      message.eventType === 'unit_destroyed' && message.unitId === first.id);
    expect(sawPassengerDeath(hostWs)).toBe(true);
    expect(sawPassengerDeath(guestWs)).toBe(false);
    expect(game.tryMount(waiting, carrier)).toBe(true);
    carrier.takeDamage(carrier.health);

    expect(waiting.isMounted).toBe(false);
    expect(waiting.simPosition.x).toBeGreaterThanOrEqual(-150);
    expect(waiting.simPosition.z).toBeGreaterThanOrEqual(-150);
    expect(waiting.simPosition.y).toBeCloseTo(game.getElevationAt(waiting.simPosition.x, waiting.simPosition.z));
    expect(game.tryMount(waiting, carrier)).toBe(false);
  });
});

describe('MultiplayerServer lobby validation', () => {
  it('defaults omitted map sizes and accepts only known sizes and biomes from the wire', () => {
    const { server } = createServerWithSockets();
    expect(server.createLobby('host-1', 'Host One').lobby?.mapSize).toBe(DEFAULT_MAP_SIZE);
    for (const value of [null, 42, 'toString', 'unknown', ['large']]) {
      expect(server.createLobby('host-1', 'Host One', value).success).toBe(false);
      expect(server.createLobby('host-1', 'Host One', 'xl', 'conn-host', 'host-deck', 42, { biome: value }).success).toBe(false);
    }
    for (const size of MAP_SIZE_IDS) expect(server.createLobby('host-1', 'Host One', size).lobby?.mapSize).toBe(size);
    for (const { id: biome } of Object.values(BIOME_CONFIGS)) {
      const { lobby } = server.createLobby('host-1', 'Host One', 'xxl', 'conn-host', 'host-deck', 42, { biome });
      expect(lobby?.biome).toBe(biome);
    }
  });

  it('keeps each lobby seat on its recorded connection and rejects duplicate IDs', async () => {
    const { server, guestWs } = createServerWithSockets();
    const lobby = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck').lobby!;
    const hostSeat = lobby.players.get('host-1')!;
    expect(server.joinLobby(lobby.code, 'host-1', 'Duplicate', 'conn-guest').success).toBe(false);
    expect(lobby.players.get('host-1')).toBe(hostSeat);
    expect(server.joinLobby(lobby.code, 'guest-1', 'Guest One', 'conn-guest').success).toBe(true);
    expect(server.joinLobby(lobby.code, 'other-1', 'Second Seat', 'conn-guest').success).toBe(false);

    server.updatePlayerState(lobby.code, 'host-1', { isReady: true }, 'conn-guest');
    expect(hostSeat.isReady).toBe(false);
    expect(server.kickPlayer(lobby.code, 'host-1', 'guest-1', 'conn-guest').success).toBe(false);
    server.leaveLobby(lobby.code, 'host-1', 'conn-guest');
    expect(lobby.players.get('host-1')).toBe(hostSeat);

    server.updatePlayerState(lobby.code, 'host-1', { isReady: true }, 'conn-host');
    server.updatePlayerState(lobby.code, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' }, 'conn-guest');
    expect((await server.startGame(lobby.code, 'host-1', 'host-deck', 'conn-guest')).success).toBe(false);
    expect(lobby.status).toBe('waiting');

    const guestSeat = lobby.players.get('guest-1')!;
    expect(typeof hostSeat.resumeToken === 'string' && hostSeat.resumeToken.length >= 32).toBe(true);
    expect(typeof guestSeat.resumeToken === 'string' && guestSeat.resumeToken !== hostSeat.resumeToken).toBe(true);
    expect(JSON.stringify(server.serializeLobby(lobby)).includes(hostSeat.resumeToken)).toBe(false);
    expect(JSON.stringify(server.serializeLobby(lobby)).includes(guestSeat.resumeToken)).toBe(false);
    expect(guestWs.sentMessages.some((message) => message.includes(hostSeat.resumeToken))).toBe(false);
    expect((await server.startGame(lobby.code, 'host-1', 'host-deck', 'conn-host')).success).toBe(true);
    expect(guestWs.sentMessages.some((message) => message.includes(hostSeat.resumeToken))).toBe(false);
  });

  it.each([
    ['Tokyo', 'small', { urbanCity: 'tokyo' }],
    ['Melbourne', 'xl', { biome: 'cities' }],
    ['Valley', 'large', { biome: 'plains' }],
  ] as const)('preserves %s through authoritative generation, match start, and reconnect', async (_name, size, selection) => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    expect(server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck', 42, {
      urbanCity: 'missing-city',
    }).success).toBe(false);
    const created = server.createLobby('host-1', 'Host One', size, 'conn-host', 'host-deck', 42, selection);
    expect(created.success).toBe(true);
    const lobby = created.lobby!;
    expect(server.serializeLobby(lobby)).toMatchObject(selection);
    readyPlayers(server, lobby.code);
    expect((await server.startGame(lobby.code, 'host-1')).success).toBe(true);

    const session = server.sessionManager.getSession(lobby.code)!;
    expect(session.getMatchSetup()).toMatchObject(selection);
    for (const socket of [hostWs, guestWs]) {
      expect(parseMessages(socket).find(message => message.type === 'game_starting')?.session).toMatchObject(selection);
    }
    const map = session.game.currentMap!;
    const biome = 'biome' in selection ? selection.biome : undefined;
    expect(map.biome).toBe(biome ?? 'cities');
    expect(map.size).toBe(size);
    const urbanCity = 'urbanCity' in selection ? selection.urbanCity : undefined;
    expect(map.urban?.cityId).toBe(urbanCity);
    const browserMap = new MapGenerator(42, size, biome, urbanCity).generate();
    expect(map.roads).toEqual(browserMap.roads);
    expect(map.bridges).toEqual(browserMap.bridges);

    const guestToken = lobby.players.get('guest-1')!.resumeToken;
    server.handleDisconnect('guest-1', 'conn-guest');
    const reconnectedGuest = new MockWebSocket();
    server.registerConnection('conn-rejoin', reconnectedGuest);
    expect(server.handleReconnect(lobby.code, 'conn-rejoin', 'guest-1', guestToken).success).toBe(true);
    expect(parseMessages(reconnectedGuest)[0]).toMatchObject({
      type: 'reconnect_accepted',
      lobby: { code: lobby.code, ...selection },
      session: { lobbyCode: lobby.code, ...selection },
      snapshot: { playerId: 'guest-1' },
    });
  });

  it('binds lobby players to the live socket connection and broadcasts lobby changes to both clients', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();

    const created = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');
    expect(created.success).toBe(true);
    const { code, players, mapSeed } = created.lobby!;
    expect(players.get('host-1')).toMatchObject({ connectionId: 'conn-host', deckId: 'host-deck' });

    const joined = server.joinLobby(code, 'guest-1', 'Guest One', 'conn-guest');
    expect(joined.success).toBe(true);
    expect(joined.lobby?.players.get('guest-1')?.connectionId).toBe('conn-guest');
    for (const socket of [hostWs, guestWs]) {
      expect(parseMessages(socket).find(m => m.type === 'player_joined')?.player.id).toBe('guest-1');
    }
    server.updatePlayerState(code, 'guest-1', { team: 'team2', deckId: 'guest-deck', isReady: true });
    for (const socket of [hostWs, guestWs]) {
      expect(parseMessages(socket).find(m => m.type === 'player_updated')?.playerId).toBe('guest-1');
    }
    server.updatePlayerState(code, 'host-1', { deckId: 'host-deck', isReady: true });
    expect((await server.startGame(code, 'host-1', 'host-deck')).success).toBe(true);

    const session = server.sessionManager.getSession(code)!;
    const setup = { lobbyCode: code, mapSeed, mapSize: 'small' } as const;
    expect(session).toMatchObject(setup);
    const expected = ['host', 'guest'].map((side, i) => ({
      id: `${side}-1`, name: i ? 'Guest One' : 'Host One', team: i ? 'enemy' : 'player',
      deckId: `${side}-deck`, deck: createDeck(`${side}-deck`, side),
    } as const));
    expect(session.getPlayers()).toMatchObject(expected);
    expect(session.getMatchSetup()).toEqual({ ...setup, players: expected });
    expect(session.getDeckLoadouts()).toEqual(expected.map(({ id, deck }) => {
      const units = deck.units.map(({ unitId, quantity }) => ({ unitId, quantity }));
      return { playerId: id, deploymentUnits: units, reinforcementUnits: units };
    }));
    expect(session.game.currentMap).toMatchObject({ seed: mapSeed, size: 'small' });
    expect(session.game.getPhase()).toBe(GamePhase.Setup);
    await Bun.sleep(40);
    expect(session.game.getTick()).toBeGreaterThan(0);

    for (const socket of [hostWs, guestWs]) {
      const messages = parseMessages(socket);
      expect(messages.find(m => m.type === 'game_starting')?.session).toMatchObject(setup);
      expect(messages.some(m => m.type === 'phase_change' && m.phase === 'deployment')).toBe(true);
    }
  });
});

describe('MultiplayerServer reconnect handling', () => {
  it('pauses the authoritative match on disconnect and only resumes the original seat with its private credential', async () => {
    const { server, hostWs } = createServerWithSockets({ reconnectWindowMs: 100 });
    const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');
    const lobbyCode = createResult.lobby?.code;
    expect(lobbyCode).toBeDefined();

    server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
    const hostToken = createResult.lobby!.players.get('host-1')!.resumeToken;
    const guestToken = createResult.lobby!.players.get('guest-1')!.resumeToken;
    server.updatePlayerState(lobbyCode!, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
    server.updatePlayerState(lobbyCode!, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });

    const startResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
    expect(startResult.success).toBe(true);

    const session = server.sessionManager.getSession(lobbyCode!);
    expect(session).toBeDefined();

    const reconnectWs = new MockWebSocket();
    server.registerConnection('conn-rejoin', reconnectWs);
    expect(server.handleReconnect(lobbyCode!, 'conn-rejoin', 'guest-1', guestToken)).toMatchObject({
      success: false,
      retryable: true,
    });

    const pausedTick = session!.game.getTick();
    server.handleDisconnect('guest-1', 'conn-guest');

    const pauseEvent = parseMessages(hostWs).find((message) => message.type === 'game_event' && message.eventType === 'pause_for_reconnect');
    expect(pauseEvent).toMatchObject({
      eventType: 'pause_for_reconnect',
      playerId: 'guest-1',
      reconnectWindow: 1,
    });

    const invalidReconnect = server.handleReconnect('WRONG-CODE', 'conn-rejoin-invalid', 'guest-1');
    expect(invalidReconnect.success).toBe(false);
    expect(invalidReconnect.error).toBe('Lobby not found for reconnect');

    await Bun.sleep(10);
    expect(session!.game.getTick()).toBe(pausedTick);
    expect(server.handleReconnect(lobbyCode!, 'conn-rejoin', 'different-player', guestToken).success).toBe(false);
    expect(server.handleReconnect(lobbyCode!, 'conn-rejoin').success).toBe(false);
    expect(server.handleReconnect(lobbyCode!, 'conn-rejoin', 'guest-1', hostToken).success).toBe(false);
    expect(reconnectWs.sentMessages).toHaveLength(0);

    const reconnectResult = server.handleReconnect(lobbyCode!, 'conn-rejoin', 'guest-1', guestToken);

    expect(reconnectResult.success).toBe(true);
    const reconnectMessages = parseMessages(reconnectWs);
    expect(reconnectMessages[0]).toMatchObject({
      type: 'reconnect_accepted',
      playerId: 'guest-1',
      lobby: { code: lobbyCode, status: 'in_progress' },
      session: { lobbyCode, mapSeed: session!.mapSeed, mapSize: 'small' },
      snapshot: {
        playerId: 'guest-1',
        team: 'enemy',
        lobbyCode,
        tick: pausedTick,
        pausedForReconnect: false,
      },
    });
    expect(reconnectMessages[1]).toMatchObject({ eventType: 'reconnect_resumed' });
    expect(parseMessages(hostWs).some((message) => message.type === 'game_event' && message.eventType === 'reconnect_resumed')).toBe(true);
    expect(parseMessages(hostWs).some((message) => message.type === 'game_event' && message.eventType === 'pause_for_reconnect')).toBe(true);

    const resumedTick = session!.game.getTick();
    server.handleDisconnect('guest-1', 'conn-guest');
    await Bun.sleep(40);
    expect(session!.game.getTick()).toBeGreaterThan(resumedTick);

    server.handleDisconnect('guest-1');
    await Bun.sleep(120);

    const expiredEvent = parseMessages(hostWs).find((message) => message.type === 'game_event' && message.eventType === 'reconnect_window_expired');
    expect(expiredEvent).toMatchObject({
      eventType: 'reconnect_window_expired',
      playerId: 'guest-1',
    });
    expect(session!.isActive).toBe(false);
    expect(session!.getPlayerStateSnapshot('host-1')).toMatchObject({
      publicState: { phase: GamePhase.Victory, victory: 'player' },
      result: { winner: 'player', reason: 'disconnect' },
    });

    const expiredReconnectWs = new MockWebSocket();
    server.registerConnection('conn-rejoin-expired', expiredReconnectWs);
    const expiredReconnectResult = server.handleReconnect(lobbyCode!, 'conn-rejoin-expired');
    expect(expiredReconnectResult.success).toBe(false);
    expect(expiredReconnectResult.error).toBe('Reconnect window has expired');
  });
});

describe('MultiplayerServer match results', () => {
  it('finishes a connected player’s forfeit once and frees the match for another game', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { lobbyCode } = session;
    finishDeployment(session);

    expect(server.handleForfeitMatch(lobbyCode, 'guest-1', 'conn-host').success).toBe(false);
    expect(session.isActive).toBe(true);
    expect(server.handleForfeitMatch(lobbyCode, 'guest-1', 'conn-guest').success).toBe(true);
    expect(server.handleForfeitMatch(lobbyCode, 'guest-1', 'conn-guest').success).toBe(true);
    expect(session.isActive).toBe(false);
    expect(server.lobbies.get(lobbyCode)?.status).toBe('finished');
    expect(server.sessionManager.getSession(lobbyCode)).toBeUndefined();
    expect(server.sessionManager.getLoadInfo().activeGames).toBe(0);

    const result = { reason: 'forfeit', winner: 'player', score: { player: 0, enemy: 0 }, duration: expect.any(Number) };
    for (const socket of [hostWs, guestWs]) {
      const messages = parseMessages(socket);
      const finalSnapshots = messages.filter((message) => message.type === 'state_snapshot' && message.result);
      const events = messages.filter((message) => message.eventType === 'game_ended');
      expect(finalSnapshots).toHaveLength(1);
      expect(finalSnapshots[0]).toMatchObject({ lobbyCode, result });
      expect(events).toHaveLength(1);
      expect(events[0]).toMatchObject({ lobbyCode, ...result });
    }

    server.leaveLobby(lobbyCode, 'guest-1', 'conn-guest');
    server.leaveLobby(lobbyCode, 'host-1', 'conn-host');
    expect(server.lobbies.has(lobbyCode)).toBe(false);

    const rematch = await startStoppedMatch(server);
    expect(rematch.lobbyCode).not.toBe(lobbyCode);
    expect(rematch.isActive).toBe(true);
    server.leaveLobby(rematch.lobbyCode, 'host-1', 'conn-host');
    expect(server.sessionManager.getSession(rematch.lobbyCode)).toBeUndefined();
    const rematchResult = parseMessages(guestWs).find((message) =>
      message.eventType === 'game_ended' && message.lobbyCode === rematch.lobbyCode);
    expect(rematchResult).toMatchObject({ reason: 'forfeit', winner: 'enemy' });
  });

  it('publishes one final score to both clients when live capture reaches the victory target', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets({ victoryPoints: 1 });
    const session = await startStoppedMatch(server, 42);
    const { game } = session;
    const lobby = server.lobbies.get(session.lobbyCode)!;
    finishDeployment(session);

    const zone = game.getCaptureZones()[0]!;
    zone.owner = 'enemy';
    zone.captureProgress = 100;
    game.advanceTicks(250);

    expect(lobby.status).toBe('finished');
    expect(session.isActive).toBe(false);
    const result = {
      winner: 'enemy',
      score: { player: 0, enemy: zone.pointsPerTick },
      duration: expect.any(Number),
      reason: 'score',
    };
    for (const socket of [hostWs, guestWs]) {
      const messages = parseMessages(socket);
      const finalSnapshots = messages.filter((message) => message.type === 'state_snapshot' && message.result);
      expect(finalSnapshots).toHaveLength(1);
      expect(finalSnapshots[0]).toMatchObject({
        lobbyCode: lobby.code,
        publicState: { phase: GamePhase.Victory, victory: 'enemy', score: result.score },
        result,
      });
      const victoryEvents = messages.filter((message) => message.eventType === 'victory');
      expect(victoryEvents).toHaveLength(1);
      expect(victoryEvents[0]).toMatchObject({ lobbyCode: lobby.code, ...result });
    }
  });
});

describe('MultiplayerServer player actions', () => {
  it('broadcasts player_left to connected clients before removing the departing player from the lobby', () => {
    const { server, hostWs, guestWs } = createServerWithSockets();

    const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host');
    const lobbyCode = createResult.lobby?.code;
    expect(lobbyCode).toBeDefined();

    server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
    server.leaveLobby(lobbyCode!, 'guest-1');

    for (const socket of [hostWs, guestWs]) {
      const departures = parseMessages(socket).filter(message => message.type === 'player_left');
      expect(departures).toEqual([{ type: 'player_left', playerId: 'guest-1' }]);
    }
    expect(createResult.lobby?.players.has('guest-1')).toBe(false);
  });

  it.each([
    [{ missing: true }, 'Lobby must have exactly 2 players to start'],
    [{ team: 'team1' }, 'Lobby must have exactly one player on each team'],
    [{ team: 'spectator' }, 'Spectators cannot start a game'],
    [{ isReady: false }, 'All players must be ready to start'],
    [{ deckId: null }, 'All players must select a legal deck before starting'],
    [{ startDeck: 'wrong-deck' }, 'Start game deck selection does not match lobby state'],
    [{ disconnected: true }, 'All players must remain connected to start the game'],
  ] as const)('rejects an invalid lobby %j', async (options, error) => {
    const { server } = createServerWithSockets();
    const { code } = server.createLobby('host-1', 'Host One', 'small', 'conn-host').lobby!;
    server.updatePlayerState(code, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
    if (!('missing' in options)) {
      server.joinLobby(code, 'guest-1', 'Guest One', 'conn-guest');
      if ('disconnected' in options) server.unregisterConnection('conn-guest');
      server.updatePlayerState(code, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2', ...options });
    }
    const deckId = 'startDeck' in options ? options.startDeck : undefined;
    expect(await server.startGame(code, 'host-1', deckId)).toEqual({ success: false, error });
  });

  it('rejects malformed, unauthorized, and invalid game commands at the server boundary', async () => {
    const { server } = createServerWithSockets();
    const { game, lobbyCode } = await startStoppedMatch(server);
    const unit = spawnMatchUnit(game, 'enemy-unit', 'enemy', 0, 0, 'sdf_bastion_mbt');
    const rejected = (playerId: string, command: GameCommand | string, error: string) => {
      const payload = typeof command === 'string' ? command : serializeCommand(command);
      expect(server.handleGameCommand(lobbyCode, playerId, payload)).toEqual({ success: false, error });
    };

    const stop = { type: CommandType.Stop, tick: 2, playerId: 'host-1', unitIds: [unit.id] };
    const denied = 'Command rejected by authoritative server';
    rejected('host-1', stop, denied);
    unit.takeDamage(unit.maxHealth);
    rejected('guest-1', { ...stop, playerId: 'guest-1', tick: 3 }, denied);
    rejected('host-1', 'not-json', 'Invalid command format');
    rejected('host-1', { ...stop, type: 99 as CommandType, tick: 4, unitIds: [] }, 'Command validation failed');
  });

  it('charges the full price at a captured depot and accepts orders as soon as the wave arrives', async () => {
    const { server } = createServerWithSockets();
    const session = await startStoppedMatch(server);
    const { game, lobbyCode } = session;
    const depot = game.getCaptureZones()[0]!;
    depot.objectiveType = 'supply_depot';
    const unitType = 'sdf_scout_walker';
    spawnMatchUnit(game, 'occupant', 'player', depot.x, depot.z, unitType);
    game.restoreDeployment('host-1', getUnitById(unitType)!.cost - 10, { [unitType]: 2 });
    const friendly = game.currentMap!.resupplyPoints.find(point => point.team === 'player')!;
    const order = (point: string) => server.handleGameCommand(lobbyCode, 'host-1',
      serializeCommand(createQueueReinforcementCommand(game.getTick(), 'host-1', point, unitType, 0, 0)),
      'conn-host').success;
    finishDeployment(session);
    expect(order(friendly.id)).toBe(false);
    game.advanceTicks(180);
    expect(order('invalid-entry')).toBe(false);
    expect(order(friendly.id)).toBe(false);
    game.advanceTicks(3420);
    expect(order(friendly.id)).toBe(true);
    game.advanceTicks(1);
    expect(session.getPlayerStateSnapshot('host-1').reinforcement).toEqual({
      credits: 190, remainingByUnitType: { [unitType]: 1 },
    });
  });

  it('shares deck stock between deployment and serialized live reinforcement arrivals at a friendly entry', async () => {
    const host = 'host-1';
    const guest = 'guest-1';
    const unitType = 'sdf_trooper';
    const transportId = 'sdf_armored_transport';
    const deck = { ...createDeck('limited-deck', 'limited'), units: [
      { unitId: unitType, transportId, veterancy: 2, quantity: 3 },
    ] };
    const { server } = createServerWithSockets({ resolveDeck: () => deck });
    const lobby = server.createLobby(host, 'Host One', 'small', 'conn-host', deck.id, 42).lobby!;
    expect(lobby.mapSeed).toBe(42);
    server.joinLobby(lobby.code, guest, 'Guest One', 'conn-guest');
    server.updatePlayerState(lobby.code, host, { isReady: true });
    server.updatePlayerState(lobby.code, guest, { team: 'team2', deckId: deck.id, isReady: true });
    expect((await server.startGame(lobby.code, host)).success).toBe(true);

    const session = server.sessionManager.getSession(lobby.code)!;
    const { game } = session;
    game.stop();
    const map = game.currentMap!;
    const friendly = map.resupplyPoints.find((point) => point.team === 'enemy')!;
    const opposite = map.resupplyPoints.find((point) => point.team === 'player')!;
    const zone = map.deploymentZones.find((item) => item.team === 'enemy')!;
    const order = (pointId: string, type = unitType) => server.handleGameCommand(
      lobby.code,
      guest,
      serializeCommand(createQueueReinforcementCommand(game.getTick(), guest, pointId, type, friendly.x, friendly.z - 30)),
      'conn-guest',
    ).success;

    expect(order(friendly.id)).toBe(false);
    const deploy = (unitType: string) => server.handleGameCommand(lobby.code, guest, serializeCommand({
      type: CommandType.SpawnUnit,
      tick: game.getTick(),
      playerId: guest,
      unitIds: [],
      unitType,
      targetX: (zone.minX + zone.maxX) / 2,
      targetZ: (zone.minZ + zone.maxZ) / 2,
    }), 'conn-guest').success;
    expect(deploy(transportId)).toBe(false);
    expect(deploy(unitType)).toBe(true);
    game.advanceTicks(1);
    const opening = session.getPlayerStateSnapshot(guest);
    expect(opening.deployment?.remainingByCard).toEqual([2]);
    expect(opening.visibleUnits).toMatchObject([{ unitType: transportId, passengerCount: 1, passengerTypes: [unitType] }]);
    expect(game.getAllUnits('enemy').find(u => !u.isMounted)?.veterancy).toBe(0);
    expect(game.getAllUnits('enemy').find(u => u.isMounted)?.veterancy).toBe(2);

    expect(server.handleDeploymentReady(lobby.code, host, 'conn-host')).toBe(true);
    expect(server.handleDeploymentReady(lobby.code, guest, 'conn-guest')).toBe(true);
    game.advanceTicks(1);
    expect(order(opposite.id)).toBe(false);
    expect(order(friendly.id, transportId)).toBe(false);
    expect(order(friendly.id)).toBe(true);
    expect(order(friendly.id)).toBe(true);
    game.advanceTicks(1);

    const cost = getUnitById(unitType)!.cost + getUnitById(transportId)!.cost;
    expect(session.getPlayerStateSnapshot(guest).reinforcement).toEqual({
      credits: GAME_CONSTANTS.STARTING_CREDITS - 3 * cost,
      remainingByUnitType: { [unitType]: 0 }, remainingByCard: [0],
    });
    expect(session.getPlayerStateSnapshot(host).reinforcement?.credits).toBe(GAME_CONSTANTS.STARTING_CREDITS);
    expect(order(friendly.id)).toBe(false);
    game.advanceTicks(179);
    expect(session.getPlayerStateSnapshot(guest).visibleUnits).toHaveLength(1);
    game.advanceTicks(1);
    expect(session.getPlayerStateSnapshot(guest).visibleUnits).toHaveLength(2);
    const first = game.getAllUnits('enemy').filter(u => !u.isMounted)[1]!;
    expect(first.unitType).toBe(transportId);
    expect(game.getPassengerCount(first)).toBe(1);
    expect(first.simPosition.x).toBe(friendly.x);
    expect(first.simPosition.z).toBe(friendly.z);
    expect(first.isFrozen).toBe(false);
    expect(first.spawnProtectionTimer).toBe(2);
    game.advanceTicks(179);
    expect(session.getPlayerStateSnapshot(guest).visibleUnits).toHaveLength(2);
    expect(first.simPosition.z).toBeLessThan(friendly.z);
    expect(first.hasSpawnProtection).toBe(false);
    game.advanceTicks(1);
    expect(session.getPlayerStateSnapshot(guest).visibleUnits).toHaveLength(3);
    expect(session.getPlayerStateSnapshot(host).visibleUnits).toEqual([]);
  });
});

it('validates per-seat local decks for host and guest before deployment without requiring database accounts', async () => {
  const { server, hostWs } = createServerWithSockets({ resolveDeck: undefined });
  const deck: DeckData = {
    id: 'custom_1', name: 'Watch', divisionId: 'sdf_101st_airborne', activationPoints: 1,
    units: [{ unitId: 'sdf_stormtrooper', veterancy: 1, quantity: 6, transportId: 'sdf_transport_truck' }],
    groups: [{ name: 'First', cards: [0] }],
  };
  const forged = { ...deck, units: [{ ...deck.units[0]!, quantity: 99 }] };
  const create = (value: DeckData) => server.createLobby('host-1', 'Host One', 'small', 'conn-host', deck.id, 45, {}, value);
  expect(create(forged).success).toBe(false);
  const lobby = create(deck).lobby!;
  expect(server.serializeLobby(lobby).players[0]).not.toHaveProperty('customDeck');
  const guest = { ...deck, name: 'Second watch', units: [{ ...deck.units[0]!, veterancy: 2, quantity: 4 }] };
  server.joinLobby(lobby.code, 'guest-1', 'Guest One', 'conn-guest');
  server.updatePlayerState(lobby.code, 'host-1', { isReady: true });
  const select = (customDeck: DeckData) => server.updatePlayerState(lobby.code, 'guest-1',
    { deckId: deck.id, customDeck, team: 'team2', isReady: true }, 'conn-guest');
  expect(select(forged)).toBe(false);
  expect(select({ ...guest, id: 'wrong' })).toBe(false);
  expect(select(guest)).toBe(true);
  expect((await server.startGame(lobby.code, 'host-1')).success).toBe(true);
  const session = server.sessionManager.getSession(lobby.code)!;
  session.game.stop();
  expect(session.getMatchSetup().players.map(p => p.deck)).toEqual([deck, guest]);
  expect(parseMessages(hostWs).find(row => row.type === 'player_updated' && row.playerId === 'guest-1').updates)
    .not.toHaveProperty('customDeck');
});
