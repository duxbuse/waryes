import { describe, expect, it } from 'bun:test';
import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { CommandType, serializeCommand } from '@shared/multiplayer/CommandProtocol';
import type { DeckData } from '@shared/data/types';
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
});
