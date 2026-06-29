import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { MultiplayerBattleSync } from '../../src/game/managers/MultiplayerBattleSync';

function createGameStub() {
  const handlers = new Map<string, (...args: any[]) => void>();
  const multiplayerManager = {
    on: vi.fn((event: string, callback: (...args: any[]) => void) => {
      handlers.set(event, callback);
    }),
    sendGameCommand: vi.fn(),
  };

  return {
    game: {
      multiplayerManager,
      unitManager: {
        getAllUnits: vi.fn(() => []),
      },
      reinforcementManager: {
        processReinforcementCommand: vi.fn(),
      },
    } as unknown as Game,
    handlers,
    multiplayerManager,
  };
}

describe('MultiplayerBattleSync state snapshots', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it('accepts player-specific snapshots without assuming full omniscient state', () => {
    const { game, handlers } = createGameStub();
    const sync = new MultiplayerBattleSync(game);

    sync.enableAuthoritativeSync('player-1');

    const snapshot = {
      type: 'state_snapshot',
      playerId: 'player-1',
      tick: 42,
      visibleUnits: [
        {
          id: 'ally-1',
          unitType: 'infantry',
          team: 'player',
          ownerId: 'player-1',
          x: 10,
          y: 0,
          z: 20,
          health: 80,
          morale: 1,
          rotationY: 0,
        },
      ],
      publicState: {
        phase: 'battle',
        score: { player: 4, enemy: 2 },
        captureZones: [{ id: 'zone-1', owner: 'player' }],
        victory: null,
      },
    };

    handlers.get('state_snapshot')?.(snapshot);

    expect(sync.getServerTick()).toBe(42);
    expect(sync.getLatestStateSnapshot()).toEqual(snapshot);
  });
});
