import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { MultiplayerBattleSync } from '../../src/game/managers/MultiplayerBattleSync';
import { CommandType } from '@shared/multiplayer/CommandProtocol';

function createGameStub() {
  const handlers = new Map<string, (...args: any[]) => void>();
  const multiplayerManager = {
    on: vi.fn((event: string, callback: (...args: any[]) => void) => {
      handlers.set(event, callback);
    }),
    sendGameCommand: vi.fn(),
  };
  const applyAuthoritativeUnits = vi.fn();
  const applyAuthoritativeMatchState = vi.fn();

  return {
    game: {
      multiplayerManager,
      unitManager: {
        getAllUnits: vi.fn(() => []),
        applyAuthoritativeUnits,
      },
      reinforcementManager: {
        processReinforcementCommand: vi.fn(),
      },
      applyAuthoritativeMatchState,
    } as unknown as Game,
    handlers,
    multiplayerManager,
    applyAuthoritativeUnits,
    applyAuthoritativeMatchState,
  };
}

describe('MultiplayerBattleSync state snapshots', () => {
  it('sends orders to only the current authority and drops them during pause or teardown', () => {
    const { game, multiplayerManager } = createGameStub();
    const sync = new MultiplayerBattleSync(game);
    const local = vi.fn();
    sync.enableLocalAuthority(local);
    const order = () => sync.sendQueueReinforcementCommand('west', 'scout', 1, 2, 'fast');
    order();
    expect(local).toHaveBeenCalledWith(expect.objectContaining({ playerId: 'player', tick: 2, moveType: 'fast' }));
    Object.assign(game, { isPaused: true });
    order();
    sync.disableMultiplayer();
    Object.assign(game, { isPaused: false });
    order();
    expect(local).toHaveBeenCalledOnce();
    expect(multiplayerManager.sendGameCommand).not.toHaveBeenCalled();
    sync.enableAuthoritativeSync('guest');
    order();
    expect(multiplayerManager.sendGameCommand).toHaveBeenCalledOnce();
  });
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it('accepts player-specific snapshots without assuming full omniscient state', () => {
    const { game, handlers, applyAuthoritativeUnits, applyAuthoritativeMatchState } = createGameStub();
    const sync = new MultiplayerBattleSync(game);

    sync.enableAuthoritativeSync('player-1');

    const snapshot = {
      type: 'state_snapshot',
      lobbyCode: 'ABCD-1234',
      playerId: 'player-1',
      team: 'enemy',
      tick: 42,
      visibleUnits: [
        {
          id: 'ally-1',
          unitType: 'infantry',
          team: 'enemy',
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
    expect(applyAuthoritativeUnits).toHaveBeenCalledWith(snapshot.visibleUnits, 'enemy', 'player-1');
    expect(applyAuthoritativeMatchState).toHaveBeenCalledWith(snapshot);

    handlers.get('state_snapshot')?.({ ...snapshot, tick: 41, visibleUnits: [] });
    handlers.get('state_snapshot')?.({ ...snapshot, tick: 43, playerId: 'opponent', visibleUnits: [] });

    expect(sync.getServerTick()).toBe(42);
    expect(applyAuthoritativeUnits).toHaveBeenCalledTimes(1);
  });

  it('sends queued attack-move, fast move, reverse, and the return-fire stance to the server', () => {
    const { game, multiplayerManager } = createGameStub();
    const sync = new MultiplayerBattleSync(game);
    sync.enableAuthoritativeSync('player-1');

    for (const type of [CommandType.AttackMove, CommandType.FastMove, CommandType.Reverse] as const) {
      sync.sendMoveCommand(['unit-1'], 10, 20, true, type);
      expect(JSON.parse(multiplayerManager.sendGameCommand.mock.lastCall![0])).toMatchObject({
        type, playerId: 'player-1', unitIds: ['unit-1'], queue: true, targetX: 10, targetZ: 20,
      });
    }

    sync.sendReturnFireOnlyCommand(['unit-1'], true);
    expect(JSON.parse(multiplayerManager.sendGameCommand.mock.lastCall![0])).toMatchObject({
      type: CommandType.SetReturnFireOnly, playerId: 'player-1', unitIds: ['unit-1'], value: true,
    });
  });
});
