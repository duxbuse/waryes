import { describe, expect, it } from 'bun:test';
import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { CommandType, createAttackCommand, createMoveCommand, createQueueReinforcementCommand, serializeCommand } from '@shared/multiplayer/CommandProtocol';
import type { GameCommand } from '@shared/multiplayer/CommandProtocol';
import { GAME_CONSTANTS } from '@shared/data/types';
import type { DeckData } from '@shared/data/types';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { getUnitById, loadGameData } from '../game/ServerDataLoader.ts';
import type { AuthoritativeGame } from '../game/AuthoritativeGame.ts';
import { MultiplayerServer } from '../server.ts';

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

function createServerWithSockets(options: { reconnectWindowMs?: number; victoryPoints?: number } = {}) {
  const server = new MultiplayerServer({
    ...options,
    startCleanupTask: false,
    resolveDeck: async (_playerId, deckId) => {
      if (deckId === 'host-deck') return createDeck('host-deck', 'host');
      if (deckId === 'guest-deck') return createDeck('guest-deck', 'guest');
      return null;
    },
  });
  const hostWs = new MockWebSocket();
  const guestWs = new MockWebSocket();

  server.registerConnection('conn-host', hostWs);
  server.registerConnection('conn-guest', guestWs);

  return { server, hostWs, guestWs };
}

async function startStoppedMatch(server: MultiplayerServer) {
  const lobby = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck', 410675).lobby!;
  server.joinLobby(lobby.code, 'guest-1', 'Guest One', 'conn-guest');
  server.updatePlayerState(lobby.code, 'host-1', { isReady: true });
  server.updatePlayerState(lobby.code, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });
  expect((await server.startGame(lobby.code, 'host-1')).success).toBe(true);
  const session = server.sessionManager.getSession(lobby.code)!;
  session.game.stop();
  return session;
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
    await loadGameData();
    const { server } = createServerWithSockets();
    try {
      const session = await startStoppedMatch(server);
      const { game, lobbyCode } = session;
      const attacker = spawnMatchUnit(game, 'attacker', 'player', -115, -115);
      const target = spawnMatchUnit(game, 'target', 'enemy', -105, -115);
      const hidden = spawnMatchUnit(game, 'hidden', 'enemy', 120, 120);
      const sendAttack = (unitIds: string[], targetId: string, queue = false) => server.handleGameCommand(
        lobbyCode, 'host-1', serializeCommand(createAttackCommand(game.getTick(), 'host-1', unitIds, targetId, queue)), 'conn-host',
      ).success;

      expect(sendAttack([attacker.id], target.id)).toBe(false);
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(1);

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
    } finally {
      server.dispose();
    }
  });

  it('sends a destruction notice and immediate state to each player with vision of the destroyed unit', async () => {
    await loadGameData();
    const { server, hostWs, guestWs } = createServerWithSockets();
    try {
      const session = await startStoppedMatch(server);
      const { game, lobbyCode } = session;
      spawnMatchUnit(game, 'observer', 'player', -115, -115);
      const target = spawnMatchUnit(game, 'target', 'enemy', -105, -115);
      const hidden = spawnMatchUnit(game, 'hidden', 'enemy', 120, 120);
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(6);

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
    } finally {
      server.dispose();
    }
  });
});

describe('MultiplayerServer transports', () => {
  it('boards owned infantry, hides it while carried, and restores its original ID at the server unload position', async () => {
    await loadGameData();
    const { server, hostWs, guestWs } = createServerWithSockets();
    try {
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
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(6);

      expect(send('host', CommandType.Mount, [passenger.id], { targetUnitId: observer.id })).toBe(false);
      expect(send('host', CommandType.Mount, [carrier.id], { targetUnitId: passenger.id })).toBe(false);
      expect(send('host', CommandType.Unload, [carrier.id])).toBe(false);
      expect(send('host', CommandType.Mount, [passenger.id], mount)).toBe(true);
      game.advanceTicks(1);
      expect(passenger.getCurrentCommand().type).toBe(UnitCommand.Mount);
      expect(passenger.isMounted).toBe(false);
      game.advanceTicks(59);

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
      game.advanceTicks(60);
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
    } finally {
      server.dispose();
    }
  });

  it('frees space when a passenger dies and unloads stranded infantry when the carrier dies', async () => {
    await loadGameData();
    const { server, hostWs, guestWs } = createServerWithSockets();
    try {
      const session = await startStoppedMatch(server);
      const { game } = session;
      const carrier = spawnMatchUnit(game, 'carrier', 'player', -148, -148, 'sdf_armored_transport', 1);
      const first = spawnMatchUnit(game, 'first', 'player', -146, -148, 'sdf_trooper');
      const waiting = spawnMatchUnit(game, 'waiting', 'player', -148, -146, 'sdf_trooper');
      spawnMatchUnit(game, 'observer', 'enemy', -120, -120);
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(1);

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
    } finally {
      server.dispose();
    }
  });
});

describe('MultiplayerServer lobby validation', () => {
  it('keeps each lobby seat on its recorded connection and rejects duplicate IDs', async () => {
    const { server, guestWs } = createServerWithSockets();
    try {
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
    } finally {
      server.dispose();
    }
  });

  it('binds lobby players to the live socket connection and broadcasts lobby changes to both clients', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();

    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');

      expect(createResult.success).toBe(true);
      expect(createResult.lobby?.players.get('host-1')?.connectionId).toBe('conn-host');
      expect(createResult.lobby?.players.get('host-1')?.deckId).toBe('host-deck');

      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      const joinResult = server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      expect(joinResult.success).toBe(true);
      expect(joinResult.lobby?.players.get('guest-1')?.connectionId).toBe('conn-guest');

      expect(parseMessages(hostWs).some((message) => message.type === 'player_joined' && message.player.id === 'guest-1')).toBe(true);
      expect(parseMessages(guestWs).some((message) => message.type === 'player_joined' && message.player.id === 'guest-1')).toBe(true);

      server.updatePlayerState(lobbyCode!, 'guest-1', {
        team: 'team2',
        deckId: 'guest-deck',
        isReady: true,
      });

      expect(parseMessages(hostWs).some((message) => message.type === 'player_updated' && message.playerId === 'guest-1')).toBe(true);
      expect(parseMessages(guestWs).some((message) => message.type === 'player_updated' && message.playerId === 'guest-1')).toBe(true);

      server.updatePlayerState(lobbyCode!, 'host-1', {
        deckId: 'host-deck',
        isReady: true,
      });

      const readyResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
      expect(readyResult.success).toBe(true);

      const session = server.sessionManager.getSession(lobbyCode!);
      expect(session).toBeDefined();
      expect(session?.mapSeed).toBe(createResult.lobby?.mapSeed);
      expect(session?.mapSize).toBe('small');
      expect(session?.getPlayers().map((player) => player.deckId)).toEqual(['host-deck', 'guest-deck']);
      expect(session?.getPlayers().map((player) => player.deck.units.map((unit) => unit.unitId))).toEqual([
        ['host-infantry', 'host-armor'],
        ['guest-infantry', 'guest-armor'],
      ]);
      expect(session?.getMatchSetup()).toEqual({
        lobbyCode: lobbyCode!,
        mapSeed: createResult.lobby!.mapSeed,
        mapSize: 'small',
        players: [
          {
            id: 'host-1',
            name: 'Host One',
            team: 'player',
            deckId: 'host-deck',
            deck: createDeck('host-deck', 'host'),
          },
          {
            id: 'guest-1',
            name: 'Guest One',
            team: 'enemy',
            deckId: 'guest-deck',
            deck: createDeck('guest-deck', 'guest'),
          },
        ],
      });
      expect(session?.getDeckLoadouts()).toEqual([
        {
          playerId: 'host-1',
          deploymentUnits: [
            { unitId: 'host-infantry', quantity: 1 },
            { unitId: 'host-armor', quantity: 1 },
          ],
          reinforcementUnits: [
            { unitId: 'host-infantry', quantity: 1 },
            { unitId: 'host-armor', quantity: 1 },
          ],
        },
        {
          playerId: 'guest-1',
          deploymentUnits: [
            { unitId: 'guest-infantry', quantity: 1 },
            { unitId: 'guest-armor', quantity: 1 },
          ],
          reinforcementUnits: [
            { unitId: 'guest-infantry', quantity: 1 },
            { unitId: 'guest-armor', quantity: 1 },
          ],
        },
      ]);
      expect(session?.game.currentMap).not.toBeNull();
      expect(session?.game.currentMap?.seed).toBe(createResult.lobby?.mapSeed);
      expect(session?.game.currentMap?.size).toBe('small');
      expect(session?.game.getPhase()).toBe(GamePhase.Setup);

      await new Promise((resolve) => setTimeout(resolve, 40));
      expect(session?.game.getTick()).toBeGreaterThan(0);

      expect(parseMessages(hostWs).some((message) => message.type === 'game_starting')).toBe(true);
      expect(parseMessages(guestWs).some((message) => message.type === 'game_starting')).toBe(true);
      expect(parseMessages(hostWs).find((message) => message.type === 'game_starting')?.session).toMatchObject({
        lobbyCode: lobbyCode!,
        mapSeed: createResult.lobby!.mapSeed,
        mapSize: 'small',
      });
      expect(parseMessages(hostWs).some((message) => message.type === 'phase_change' && message.phase === 'deployment')).toBe(true);
      expect(parseMessages(guestWs).some((message) => message.type === 'phase_change' && message.phase === 'deployment')).toBe(true);
    } finally {
      server.dispose();
  }
});

describe('MultiplayerServer reconnect handling', () => {
  it('pauses the authoritative match on disconnect and only resumes the original seat with its private credential', async () => {
    await loadGameData();

    const { server, hostWs } = createServerWithSockets({ reconnectWindowMs: 100 });
    try {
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

      await new Promise((resolve) => setTimeout(resolve, 10));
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
      await new Promise((resolve) => setTimeout(resolve, 40));
      expect(session!.game.getTick()).toBeGreaterThan(resumedTick);

      server.handleDisconnect('guest-1');
      await new Promise((resolve) => setTimeout(resolve, 120));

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
    } finally {
      server.dispose();
    }
  });
});

describe('MultiplayerServer match results', () => {
  it('finishes a connected player’s forfeit once and frees the match for another game', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets();
    try {
      const session = await startStoppedMatch(server);
      const { game, lobbyCode } = session;
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(1);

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
    } finally {
      server.dispose();
    }
  });

  it('publishes one final score to both clients when live capture reaches the victory target', async () => {
    const { server, hostWs, guestWs } = createServerWithSockets({ victoryPoints: 1 });
    try {
      const lobby = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck', 42).lobby!;
      server.joinLobby(lobby.code, 'guest-1', 'Guest One', 'conn-guest');
      server.updatePlayerState(lobby.code, 'host-1', { isReady: true });
      server.updatePlayerState(lobby.code, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });
      expect((await server.startGame(lobby.code, 'host-1')).success).toBe(true);

      const session = server.sessionManager.getSession(lobby.code)!;
      const { game } = session;
      game.stop();
      session.markDeploymentReady('host-1');
      session.markDeploymentReady('guest-1');
      game.advanceTicks(1);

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
    } finally {
      server.dispose();
    }
  });
});

  it('broadcasts player_left to connected clients before removing the departing player from the lobby', () => {
    const { server, hostWs, guestWs } = createServerWithSockets();

    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host');
      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      server.leaveLobby(lobbyCode!, 'guest-1');

      expect(parseMessages(hostWs).some((message) => message.type === 'player_left' && message.playerId === 'guest-1')).toBe(true);
      expect(parseMessages(guestWs).some((message) => message.type === 'player_left' && message.playerId === 'guest-1')).toBe(true);
      expect(createResult.lobby?.players.has('guest-1')).toBe(false);
    } finally {
      server.dispose();
    }
  });

  it('rejects invalid start-game setups and only allows two connected ready players with legal decks on opposing teams', async () => {
    const cases: Array<{
      name: string;
      prepare: (server: MultiplayerServer, lobbyCode: string) => void;
      expectedError: string;
      startDeckId?: string | null;
    }> = [
      {
        name: 'missing opponent',
        prepare: (server, lobbyCode) => {
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true });
        },
        expectedError: 'Lobby must have exactly 2 players to start',
      },
      {
        name: 'same-team players',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team1' });
        },
        expectedError: 'Lobby must have exactly one player on each team',
      },
      {
        name: 'spectator player',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'spectator' });
        },
        expectedError: 'Spectators cannot start a game',
      },
      {
        name: 'unready player',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: 'guest-deck', isReady: false, team: 'team2' });
        },
        expectedError: 'All players must be ready to start',
      },
      {
        name: 'missing deck selection',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: null, isReady: true, team: 'team2' });
        },
        expectedError: 'All players must select a legal deck before starting',
      },
      {
        name: 'mismatched deck payload',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });
        },
        expectedError: 'Start game deck selection does not match lobby state',
        startDeckId: 'wrong-deck',
      },
      {
        name: 'disconnected player',
        prepare: (server, lobbyCode) => {
          server.joinLobby(lobbyCode, 'guest-1', 'Guest One', 'conn-guest');
          server.unregisterConnection('conn-guest');
          server.updatePlayerState(lobbyCode, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
          server.updatePlayerState(lobbyCode, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });
        },
        expectedError: 'All players must remain connected to start the game',
      },
    ];

    for (const testCase of cases) {
      const { server } = createServerWithSockets();

      try {
        const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host');
        const lobbyCode = createResult.lobby?.code;

        expect(lobbyCode).toBeDefined();

        testCase.prepare(server, lobbyCode!);

        const result = await server.startGame(lobbyCode!, 'host-1', testCase.startDeckId);
        expect(result.success).toBe(false);
        expect(result.error).toBe(testCase.expectedError);
      } finally {
        server.dispose();
      }
    }
  });

  it('rejects malformed, unauthorized, and invalid game commands at the server boundary', async () => {
    await loadGameData();

    const { server } = createServerWithSockets();

    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host');
      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      server.updatePlayerState(lobbyCode!, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
      server.updatePlayerState(lobbyCode!, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });

      const startResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
      expect(startResult.success).toBe(true);

      const session = server.sessionManager.getSession(lobbyCode!);
      expect(session).toBeDefined();

      const unitData = getUnitById('sdf_bastion_mbt');
      expect(unitData).toBeDefined();
      const enemyUnit = session!.game.spawnUnit({
        id: 'enemy-unit',
        name: unitData!.name,
        unitType: unitData!.id,
        team: 'enemy',
        ownerId: 'guest-1',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: unitData!.health,
        speed: unitData!.speed.offRoad,
        rotationSpeed: unitData!.speed.rotation,
        unitData: unitData!,
      });

      const wrongOwnerCommand = serializeCommand({
        type: CommandType.Stop,
        tick: 2,
        playerId: 'host-1',
        unitIds: [enemyUnit.id],
      });

      const wrongOwnerResult = server.handleGameCommand(lobbyCode!, 'host-1', wrongOwnerCommand);
      expect(wrongOwnerResult.success).toBe(false);
      expect(wrongOwnerResult.error).toBe('Command rejected by authoritative server');

      enemyUnit.takeDamage(enemyUnit.maxHealth);

      const deadUnitCommand = serializeCommand({
        type: CommandType.Stop,
        tick: 3,
        playerId: 'guest-1',
        unitIds: [enemyUnit.id],
      });

      const deadUnitResult = server.handleGameCommand(lobbyCode!, 'guest-1', deadUnitCommand);
      expect(deadUnitResult.success).toBe(false);
      expect(deadUnitResult.error).toBe('Command rejected by authoritative server');

      const malformedResult = server.handleGameCommand(lobbyCode!, 'host-1', 'not-json');
      expect(malformedResult.success).toBe(false);
      expect(malformedResult.error).toBe('Invalid command format');

      const invalidTypeCommand = serializeCommand({
        type: 99 as CommandType,
        tick: 4,
        playerId: 'host-1',
        unitIds: [],
      });

      const invalidTypeResult = server.handleGameCommand(lobbyCode!, 'host-1', invalidTypeCommand);
      expect(invalidTypeResult.success).toBe(false);
      expect(invalidTypeResult.error).toBe('Command validation failed');
    } finally {
      server.dispose();
    }
  });

  it('shares deck stock between deployment and serialized live reinforcement arrivals at a friendly entry', async () => {
    await loadGameData();

    const host = 'host-1';
    const guest = 'guest-1';
    const unitType = 'sdf_armored_transport';
    const deck = { ...createDeck('limited-deck', 'limited'), units: [{ unitId: unitType, veterancy: 0, quantity: 3 }] };
    const server = new MultiplayerServer({ startCleanupTask: false, resolveDeck: () => deck });
    server.registerConnection('conn-host', new MockWebSocket());
    server.registerConnection('conn-guest', new MockWebSocket());

    try {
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
      expect(server.handleGameCommand(lobby.code, guest, serializeCommand({
        type: CommandType.SpawnUnit,
        tick: game.getTick(),
        playerId: guest,
        unitIds: [],
        unitType,
        targetX: (zone.minX + zone.maxX) / 2,
        targetZ: (zone.minZ + zone.maxZ) / 2,
      }), 'conn-guest').success).toBe(true);
      game.advanceTicks(1);
      expect(session.getPlayerStateSnapshot(guest).deployment?.remainingByUnitType[unitType]).toBe(2);

      expect(server.handleDeploymentReady(lobby.code, host, 'conn-host')).toBe(true);
      expect(server.handleDeploymentReady(lobby.code, guest, 'conn-guest')).toBe(true);
      game.advanceTicks(1);
      expect(order(opposite.id)).toBe(false);
      expect(order(friendly.id, 'sdf_trooper')).toBe(false);
      expect(order(friendly.id)).toBe(true);
      expect(order(friendly.id)).toBe(true);
      game.advanceTicks(1);

      const cost = getUnitById(unitType)!.cost;
      expect(session.getPlayerStateSnapshot(guest).reinforcement).toEqual({
        credits: GAME_CONSTANTS.STARTING_CREDITS - 3 * cost,
        remainingByUnitType: { [unitType]: 0 },
      });
      expect(session.getPlayerStateSnapshot(host).reinforcement?.credits).toBe(GAME_CONSTANTS.STARTING_CREDITS);
      expect(order(friendly.id)).toBe(false);
      game.advanceTicks(179);
      expect(game.getAllUnits('enemy')).toHaveLength(1);
      game.advanceTicks(1);
      expect(game.getAllUnits('enemy')).toHaveLength(2);
      const first = game.getAllUnits('enemy')[1]!;
      expect(first.simPosition.x).toBe(friendly.x);
      expect(first.simPosition.z).toBe(friendly.z);
      expect(first.isFrozen).toBe(false);
      game.advanceTicks(179);
      expect(game.getAllUnits('enemy')).toHaveLength(2);
      expect(first.simPosition.z).toBeLessThan(friendly.z);
      game.advanceTicks(1);
      expect(game.getAllUnits('enemy')).toHaveLength(3);
      expect(session.getPlayerStateSnapshot(host).visibleUnits).toEqual([]);
    } finally {
      server.dispose();
    }
  });
});
