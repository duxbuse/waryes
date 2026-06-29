import { describe, expect, it } from 'bun:test';
import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { CommandType, serializeCommand } from '@shared/multiplayer/CommandProtocol';
import type { CaptureZone, DeckData } from '@shared/data/types';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { getUnitById, loadGameData } from '../game/ServerDataLoader.ts';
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

function createServerWithSockets(options: { reconnectWindowMs?: number } = {}) {
  const server = new MultiplayerServer({
    startCleanupTask: false,
    reconnectWindowMs: options.reconnectWindowMs,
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

describe('MultiplayerServer lobby validation', () => {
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
  it('pauses the authoritative match on disconnect, resumes on reconnect by lobby code, and rejects invalid or expired reconnects', async () => {
    await loadGameData();

    const { server, hostWs } = createServerWithSockets({ reconnectWindowMs: 20 });
    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');
      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      server.updatePlayerState(lobbyCode!, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
      server.updatePlayerState(lobbyCode!, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });

      const startResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
      expect(startResult.success).toBe(true);

      const session = server.sessionManager.getSession(lobbyCode!);
      expect(session).toBeDefined();

      const pausedTick = session!.game.getTick();
      server.handleDisconnect('guest-1');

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

      const reconnectWs = new MockWebSocket();
      server.registerConnection('conn-rejoin', reconnectWs);
      const reconnectResult = server.handleReconnect(lobbyCode!, 'conn-rejoin');

      expect(reconnectResult.success).toBe(true);
      expect(parseMessages(reconnectWs).some((message) => message.type === 'state_snapshot' && message.playerId === 'guest-1')).toBe(true);
      expect(parseMessages(hostWs).some((message) => message.type === 'game_event' && message.eventType === 'reconnect_resumed')).toBe(true);
      expect(parseMessages(hostWs).some((message) => message.type === 'game_event' && message.eventType === 'pause_for_reconnect')).toBe(true);

      const resumedTick = session!.game.getTick();
      await new Promise((resolve) => setTimeout(resolve, 40));
      expect(session!.game.getTick()).toBeGreaterThan(resumedTick);

      server.handleDisconnect('guest-1');
      await new Promise((resolve) => setTimeout(resolve, 40));

      const expiredEvent = parseMessages(hostWs).find((message) => message.type === 'game_event' && message.eventType === 'reconnect_window_expired');
      expect(expiredEvent).toMatchObject({
        eventType: 'reconnect_window_expired',
        playerId: 'guest-1',
      });
      expect(session!.isActive).toBe(false);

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

  it('routes valid game commands through the authoritative session and rejects malformed or unauthorized commands', async () => {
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
      const sessionGame = session!.game;
      let forwardedCommand: unknown = null;
      const originalReceiveCommand = sessionGame.receiveCommand.bind(sessionGame);
      const receiveCommand = (command: Parameters<typeof sessionGame.receiveCommand>[0]): boolean => {
        forwardedCommand = command;
        return originalReceiveCommand(command);
      };
      sessionGame.receiveCommand = receiveCommand;

      const acceptedCommand = serializeCommand({
        type: CommandType.Stop,
        tick: 1,
        playerId: 'host-1',
        unitIds: [],
      });

      const acceptedResult = server.handleGameCommand(lobbyCode!, 'host-1', acceptedCommand);
      expect(acceptedResult.success).toBe(true);
      expect(forwardedCommand).toMatchObject({
        type: CommandType.Stop,
        playerId: 'host-1',
        unitIds: [],
      });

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

  it('queues reinforcement commands through the authoritative session and starts the spawned unit moving', async () => {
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

      session!.game.stop();
      (session!.game as any).transitionToBattle();

      const map = session!.game.currentMap;
      expect(map).toBeDefined();

      const resupplyPoint = map!.resupplyPoints[0] ?? {
        id: 'test-resupply-point',
        x: 12,
        z: 24,
        team: 'player' as const,
        radius: 12,
        capacity: 1,
        isActive: true,
        direction: 0,
      };
      if (!map!.resupplyPoints[0]) {
        map!.resupplyPoints.push(resupplyPoint);
      }

      const unitData = getUnitById('sdf_bastion_mbt');
      expect(unitData).toBeDefined();

      const unitCountBefore = session!.game.getUnitCount();
      const reinforcementCommand = serializeCommand({
        type: CommandType.QueueReinforcement,
        tick: 5,
        playerId: 'host-1',
        unitIds: [resupplyPoint.id],
        unitType: unitData!.id,
        targetX: resupplyPoint.x + 30,
        targetZ: resupplyPoint.z + 15,
        moveType: 'fast',
      });

      const result = server.handleGameCommand(lobbyCode!, 'host-1', reinforcementCommand);
      expect(result.success).toBe(true);

      (session!.game as any).processTick();

      expect(session!.game.getUnitCount()).toBe(unitCountBefore + 1);

      const spawnedUnit = session!.game.getAllUnits('player').find(
        (unit) => unit.ownerId === 'host-1' && unit.unitType === unitData!.id,
      );
      expect(spawnedUnit).toBeDefined();
      expect(spawnedUnit?.simPosition.x).toBeCloseTo(resupplyPoint.x);
      expect(spawnedUnit?.simPosition.z).toBeCloseTo(resupplyPoint.z);
      expect(spawnedUnit?.getCurrentCommand().type).toBe(UnitCommand.FastMove);
    } finally {
      server.dispose();
    }
  });

  it('applies valid move commands to the authoritative simulation', async () => {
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

      session!.game.stop();

      const unitData = getUnitById('sdf_bastion_mbt');
      expect(unitData).toBeDefined();

      const movedUnit = session!.game.spawnUnit({
        id: 'host-move-unit',
        name: unitData!.name,
        unitType: unitData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: unitData!.health,
        speed: unitData!.speed.offRoad,
        rotationSpeed: unitData!.speed.rotation,
        unitData: unitData!,
      });

      (session!.game as any).transitionToBattle();

      const initialX = movedUnit.simPosition.x;
      const moveCommand = serializeCommand({
        type: CommandType.Move,
        tick: 6,
        playerId: 'host-1',
        unitIds: [movedUnit.id],
        targetX: 30,
        targetZ: 0,
      });

      const result = server.handleGameCommand(lobbyCode!, 'host-1', moveCommand);
      expect(result.success).toBe(true);

      (session!.game as any).processTick();

      expect(movedUnit.getCurrentCommand().type).toBe(UnitCommand.Move);
      expect(movedUnit.simPosition.x).toBeGreaterThan(initialX);
    } finally {
      server.dispose();
    }
  });

  it('applies valid attack commands to the authoritative simulation', async () => {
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

      session!.game.stop();

      const unitData = getUnitById('sdf_bastion_mbt');
      expect(unitData).toBeDefined();

      const attacker = session!.game.spawnUnit({
        id: 'host-attack-unit',
        name: unitData!.name,
        unitType: unitData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: unitData!.health,
        speed: unitData!.speed.offRoad,
        rotationSpeed: unitData!.speed.rotation,
        unitData: unitData!,
      });
      const target = session!.game.spawnUnit({
        id: 'guest-attack-target',
        name: unitData!.name,
        unitType: unitData!.id,
        team: 'enemy',
        ownerId: 'guest-1',
        position: new THREE.Vector3(40, 0, 0),
        maxHealth: unitData!.health,
        speed: unitData!.speed.offRoad,
        rotationSpeed: unitData!.speed.rotation,
        unitData: unitData!,
      });

      (session!.game.rng as any).next = (() => {
        const values = [0, 1, 0.5];
        return () => values.shift() ?? 0.5;
      })();

      (session!.game as any).transitionToBattle();

      const attackCommand = serializeCommand({
        type: CommandType.Attack,
        tick: 6,
        playerId: 'host-1',
        unitIds: [attacker.id],
        targetUnitId: target.id,
      });

      const result = server.handleGameCommand(lobbyCode!, 'host-1', attackCommand);
      expect(result.success).toBe(true);

      (session!.game as any).processTick();

      expect(target.health).toBe(0);
      expect(session!.game.getUnitCount()).toBe(1);
    } finally {
      server.dispose();
    }
  });

  it('applies valid unload commands to the authoritative simulation', async () => {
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

      session!.game.stop();

      const transportData = getUnitById('sdf_wheeled_apc_mk1');
      const passengerData = getUnitById('sdf_trooper');
      expect(transportData).toBeDefined();
      expect(passengerData).toBeDefined();

      const transport = session!.game.spawnUnit({
        id: 'host-transport-unit',
        name: transportData!.name,
        unitType: transportData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: transportData!.health,
        speed: transportData!.speed.offRoad,
        rotationSpeed: transportData!.speed.rotation,
        unitData: transportData!,
      });
      const passenger = session!.game.spawnUnit({
        id: 'host-passenger-unit',
        name: passengerData!.name,
        unitType: passengerData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(2, 0, 0),
        maxHealth: passengerData!.health,
        speed: passengerData!.speed.offRoad,
        rotationSpeed: passengerData!.speed.rotation,
        unitData: passengerData!,
      });

      expect(session!.game.tryMount(passenger, transport)).toBe(true);
      expect(passenger.mountedIn).toBe(transport);

      (session!.game.rng as any).next = (() => {
        const values = [0.25, 0.5];
        return () => values.shift() ?? 0.5;
      })();

      const unloadCommand = serializeCommand({
        type: CommandType.Unload,
        tick: 7,
        playerId: 'host-1',
        unitIds: [transport.id],
      });

      const result = server.handleGameCommand(lobbyCode!, 'host-1', unloadCommand);
      expect(result.success).toBe(true);

      (session!.game as any).processTick();

      expect(passenger.mountedIn).toBeNull();
      expect(passenger.simPosition.x).toBeCloseTo(0);
      expect(passenger.simPosition.y).toBeCloseTo(0);
      expect(passenger.simPosition.z).toBeCloseTo(4);
    } finally {
      server.dispose();
    }
  });

  it('broadcasts capture-zone ownership and score from server-side unit presence', async () => {
    await loadGameData();

    const { server, hostWs, guestWs } = createServerWithSockets();

    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');
      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      server.updatePlayerState(lobbyCode!, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
      server.updatePlayerState(lobbyCode!, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });

      const startResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
      expect(startResult.success).toBe(true);

      const session = server.sessionManager.getSession(lobbyCode!);
      expect(session).toBeDefined();

      session!.game.stop();

      const captureZones = session!.game.getCaptureZones();
      const captureZone: CaptureZone = captureZones[0] ?? {
        id: 'test-capture-zone',
        name: 'Test Capture Zone',
        x: 0,
        z: 0,
        width: 40,
        height: 40,
        owner: 'neutral' as const,
        captureProgress: 0,
        pointsPerTick: 5,
      } as CaptureZone;
      if (!captureZones[0]) {
        captureZones.push(captureZone);
      }
      captureZone.pointsPerTick = 5;

      const unitData = getUnitById('sdf_bastion_mbt');
      expect(unitData).toBeDefined();

      session!.game.spawnUnit({
        id: 'host-capture-unit',
        name: unitData!.name,
        unitType: unitData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(captureZone!.x, 0, captureZone!.z),
        maxHealth: unitData!.health,
        speed: unitData!.speed.offRoad,
        rotationSpeed: unitData!.speed.rotation,
        unitData: unitData!,
      });

      (session!.game as any).transitionToBattle();
      (session!.game as any).economyManager.tickTimer = 3.99;

      (session!.game as any).processTick();

      const hostTick = parseMessages(hostWs).filter((message) => message.type === 'tick_update').at(-1);
      const guestTick = parseMessages(guestWs).filter((message) => message.type === 'tick_update').at(-1);

      expect(hostTick?.publicState?.captureZones?.some((zone: any) => zone.id === captureZone!.id && zone.owner === 'player')).toBe(true);
      expect(guestTick?.publicState?.captureZones?.some((zone: any) => zone.id === captureZone!.id && zone.owner === 'player')).toBe(true);
      expect(hostTick?.publicState?.score?.player).toBeGreaterThan(0);
      expect(guestTick?.publicState?.score?.player).toBeGreaterThan(0);
    } finally {
      server.dispose();
    }
  });

  it('broadcasts a deterministic victory once the authoritative score reaches the threshold', async () => {
    await loadGameData();

    const { server, hostWs, guestWs } = createServerWithSockets();

    try {
      const createResult = server.createLobby('host-1', 'Host One', 'small', 'conn-host', 'host-deck');
      const lobbyCode = createResult.lobby?.code;
      expect(lobbyCode).toBeDefined();

      server.joinLobby(lobbyCode!, 'guest-1', 'Guest One', 'conn-guest');
      server.updatePlayerState(lobbyCode!, 'host-1', { deckId: 'host-deck', isReady: true, team: 'team1' });
      server.updatePlayerState(lobbyCode!, 'guest-1', { deckId: 'guest-deck', isReady: true, team: 'team2' });

      const startResult = await server.startGame(lobbyCode!, 'host-1', 'host-deck');
      expect(startResult.success).toBe(true);

      const session = server.sessionManager.getSession(lobbyCode!);
      expect(session).toBeDefined();

      session!.game.stop();
      const victoryZones = session!.game.getCaptureZones();
      const victoryZone: CaptureZone = victoryZones[0] ?? {
        id: 'test-victory-zone',
        name: 'Test Victory Zone',
        x: 0,
        z: 0,
        width: 40,
        height: 40,
        owner: 'player' as const,
        captureProgress: 100,
        pointsPerTick: 5,
      } as CaptureZone;
      if (!victoryZones[0]) {
        victoryZones.push(victoryZone);
      }
      victoryZone.owner = 'player';
      victoryZone.pointsPerTick = 5;
      (session!.game as any).economyManager.score = { player: 1999, enemy: 0 };
      (session!.game as any).economyManager.tickTimer = 3.99;
      (session!.game as any).transitionToBattle();

      (session!.game as any).processTick();

      const hostVictory = parseMessages(hostWs).find((message) => message.type === 'game_event' && message.eventType === 'victory');
      const guestVictory = parseMessages(guestWs).find((message) => message.type === 'game_event' && message.eventType === 'victory');

      expect(hostVictory).toMatchObject({
        eventType: 'victory',
        winner: 'player',
      });
      expect(guestVictory).toMatchObject({
        eventType: 'victory',
        winner: 'player',
      });
      expect(hostVictory?.score?.player).toBeGreaterThanOrEqual(2000);
      expect(guestVictory?.score?.player).toBeGreaterThanOrEqual(2000);
    } finally {
      server.dispose();
    }
  });

  it('sends player-specific reconnect snapshots without leaking the opposing side', async () => {
    await loadGameData();

    const { server, hostWs, guestWs } = createServerWithSockets();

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

      const hostUnitData = getUnitById('sdf_bastion_mbt');
      const guestUnitData = getUnitById('sdf_bastion_mbt');
      expect(hostUnitData).toBeDefined();
      expect(guestUnitData).toBeDefined();

      session!.game.spawnUnit({
        id: 'host-visible-unit',
        name: hostUnitData!.name,
        unitType: hostUnitData!.id,
        team: 'player',
        ownerId: 'host-1',
        position: new THREE.Vector3(0, 0, 0),
        maxHealth: hostUnitData!.health,
        speed: hostUnitData!.speed.offRoad,
        rotationSpeed: hostUnitData!.speed.rotation,
        unitData: hostUnitData!,
      });
      session!.game.spawnUnit({
        id: 'guest-hidden-unit',
        name: guestUnitData!.name,
        unitType: guestUnitData!.id,
        team: 'enemy',
        ownerId: 'guest-1',
        position: new THREE.Vector3(100, 0, 100),
        maxHealth: guestUnitData!.health,
        speed: guestUnitData!.speed.offRoad,
        rotationSpeed: guestUnitData!.speed.rotation,
        unitData: guestUnitData!,
      });

      expect(session!.getPlayerStateSnapshot('host-1')).toMatchObject({
        type: 'state_snapshot',
        playerId: 'host-1',
        publicState: {
          phase: GamePhase.Setup,
        },
      });
      expect(session!.getPlayerStateSnapshot('guest-1')).toMatchObject({
        type: 'state_snapshot',
        playerId: 'guest-1',
        publicState: {
          phase: GamePhase.Setup,
        },
      });

      session!.handleReconnect('host-1', hostWs);
      session!.handleReconnect('guest-1', guestWs);

      const hostSnapshot = parseMessages(hostWs).find((message) => message.type === 'state_snapshot');
      const guestSnapshot = parseMessages(guestWs).find((message) => message.type === 'state_snapshot');

      expect(hostSnapshot).toMatchObject({
        type: 'state_snapshot',
        playerId: 'host-1',
        publicState: {
          phase: GamePhase.Setup,
          score: session!.game.getScore(),
        },
      });
      expect(guestSnapshot).toMatchObject({
        type: 'state_snapshot',
        playerId: 'guest-1',
        publicState: {
          phase: GamePhase.Setup,
          score: session!.game.getScore(),
        },
      });
      expect(hostSnapshot?.visibleUnits?.some((unit: any) => unit.id === 'guest-hidden-unit')).toBe(false);
      expect(guestSnapshot?.visibleUnits?.some((unit: any) => unit.id === 'host-visible-unit')).toBe(false);
      expect(hostSnapshot?.publicState?.captureZones).toEqual(expect.any(Array));
      expect(guestSnapshot?.publicState?.captureZones).toEqual(expect.any(Array));
      expect(hostSnapshot?.units).toBeUndefined();
      expect(guestSnapshot?.units).toBeUndefined();
    } finally {
      server.dispose();
    }
  });
});
