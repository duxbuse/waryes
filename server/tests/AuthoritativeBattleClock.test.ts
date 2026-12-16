import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { createQuickStartDeck } from '@shared/data/starterDecks';
import type { AuthoritativeMatchResult } from '@shared/multiplayer/AuthoritativeState';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { AuthoritativeGame, type AuthoritativeGameMessage } from '../game/AuthoritativeGame';
import { GameSession } from '../game/GameSession';

function createGame(seconds: number, victoryPoints: number) {
  const events: AuthoritativeGameMessage[] = [];
  const map = new MapGenerator(410675, 'small').generate();
  const game = new AuthoritativeGame({
    mapSeed: map.seed,
    mapSize: 'small',
    battleTimeLimitSeconds: seconds,
    victoryPoints,
    broadcast: (event) => events.push(event),
  });
  game.initialize(map);
  return { game, map, results: () => events.filter((event) => event.type === 'game_event') };
}

describe('authoritative battle clock', () => {
  it('counts active battle ticks and finishes a tied match as a draw once', () => {
    const { game, results } = createGame(1, 2000);
    try {
      game.advanceTicks(120);
      expect(game.getPhase()).toBe(GamePhase.Setup);
      expect(game.getPublicMatchState().battleSecondsRemaining).toBeUndefined();
      expect(results()).toEqual([]);

      game.finishDeployment();
      game.advanceTicks(1);
      expect(game.getPublicMatchState().battleSecondsRemaining).toBe(1);
      game.advanceTicks(59);
      expect(results()).toEqual([]);

      game.advanceTicks(1);
      expect(game.getPhase()).toBe(GamePhase.Victory);
      game.advanceTicks(60);
      expect(results()).toEqual([
        { type: 'game_event', eventType: 'time_limit', winner: null, score: { player: 0, enemy: 0 } },
      ]);
    } finally {
      game.dispose();
    }
  });

  it.each([
    [2000, 'time_limit'],
    [2, 'victory'],
  ] as const)('ends a 2–0 battle with %i points to win via %s', (victoryPoints, eventType) => {
    const { game, map, results } = createGame(5, victoryPoints);
    try {
      const { x, z } = map.captureZones[0]!;
      game.spawnUnit({
        id: 'scout',
        name: 'Scout',
        unitType: 'sdf_trooper',
        team: 'player',
        ownerId: 'host',
        position: new Vector3(x, game.getElevationAt(x, z), z),
        maxHealth: 10,
        speed: 4,
        rotationSpeed: 6,
      });
      game.finishDeployment();
      game.advanceTicks(301);
      expect(results()).toEqual([
        { type: 'game_event', eventType, winner: 'player', score: { player: 2, enemy: 0 } },
      ]);
    } finally {
      game.dispose();
    }
  });

  it('sends the same timed draw to both connected players', () => {
    const map = new MapGenerator(410675, 'small').generate();
    const seen: { type: string; eventType?: string; result?: AuthoritativeMatchResult }[][] = [[], []];
    const session = new GameSession({
      lobbyCode: 'DRAW-0001', mapSeed: map.seed, mapSize: 'small', battleTimeLimitSeconds: 1,
      players: (['player', 'enemy'] as const).map((team, index) => ({
        id: team, name: team, team, deck: createQuickStartDeck(), deckId: 'default_deck',
        connected: true, lastSeen: Date.now(),
        ws: { send: (message: string) => seen[index]!.push(JSON.parse(message)) },
      })),
    });
    try {
      session.startGame(map);
      session.game.stop();
      session.markDeploymentReady('player');
      session.markDeploymentReady('enemy');
      session.game.advanceTicks(61);
      expect(session.isActive).toBe(false);

      const result = { winner: null, reason: 'time_limit', score: { player: 0, enemy: 0 } };
      for (const messages of seen) {
        expect(messages.filter((message) => message.eventType === 'game_ended')).toMatchObject([result]);
        expect(messages.filter((message) => message.type === 'state_snapshot').at(-1)?.result).toMatchObject(result);
      }
      expect(seen[0]!.at(-1)).toEqual(seen[1]!.at(-1));
    } finally {
      session.dispose();
    }
  });
});

describe('shared capture and overtime', () => {
  it('grants a contested capture overtime and ends it as soon as the lead is secure', () => {
    const { game, map, results } = createGame(1, 2000);
    try {
      const { x, z } = map.captureZones[0]!;
      game.spawnUnit({
        id: 'runner', name: 'Runner', unitType: 'sdf_trooper', team: 'player', ownerId: 'host',
        position: new Vector3(x, game.getElevationAt(x, z), z), maxHealth: 10, speed: 4, rotationSpeed: 6,
      });
      game.finishDeployment();
      game.advanceTicks(61);
      const state = game.getPublicMatchState();
      expect(state.captureZones[0]?.owner).toBe('neutral');
      expect(state.captureZones[0]?.capturingTeam).toBe('player');
      expect(state.captureZones[0]?.captureProgress).toBeCloseTo(100 / 3);
      expect(state.overtime).toBe(true);
      expect(state.battleSecondsRemaining).toBe(30);
      game.advanceTicks(120);
      expect(game.getPublicMatchState().captureZones[0]?.owner).toBe('player');
      // At 20 s the 10-point gap can close in two ticks. At 24 s only seven points remain.
      game.advanceTicks(21 * 60 - 1);
      expect(results()).toHaveLength(0);
      game.advanceTicks(1);
      expect(results()).toHaveLength(1);
      expect(results()[0]).toMatchObject({ eventType: 'victory', winner: 'player', score: { player: 12, enemy: 0 } });
      expect(game.getBattleSecondsElapsed()).toBe(24);
    } finally {
      game.dispose();
    }
  });
});
