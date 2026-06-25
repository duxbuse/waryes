import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { MultiplayerManager } from '../../src/game/managers/MultiplayerManager';

function createLocalStorage(initialValues: Record<string, string> = {}) {
  const values = new Map(Object.entries(initialValues));

  return {
    getItem: vi.fn((key: string) => values.get(key) ?? null),
    setItem: vi.fn((key: string, value: string) => {
      values.set(key, value);
    }),
    removeItem: vi.fn((key: string) => {
      values.delete(key);
    }),
    clear: vi.fn(() => {
      values.clear();
    }),
  };
}

describe('MultiplayerManager identity defaults', () => {
  beforeEach(() => {
    vi.stubGlobal('WebSocket', class WebSocketStub {});
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('generates repeatable fallback player identity values from a fixed random source', () => {
    const rngValues = [0.123456789, 0.4321];
    const createRng = () => {
      let index = 0;
      return vi.fn(() => {
        const value = rngValues[index % rngValues.length]!;
        index++;
        return value;
      });
    };

    const firstStorage = createLocalStorage();
    const secondStorage = createLocalStorage();
    const dateNowSpy = vi.spyOn(Date, 'now').mockReturnValue(1700000000000);
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });

    vi.stubGlobal('localStorage', firstStorage);
    const firstRng = createRng();
    const firstManager = new MultiplayerManager({} as Game, firstRng);

    vi.stubGlobal('localStorage', secondStorage);
    const secondRng = createRng();
    const secondManager = new MultiplayerManager({} as Game, secondRng);

    expect(dateNowSpy).toHaveBeenCalledTimes(2);
    expect(randomSpy).not.toHaveBeenCalled();
    expect(firstRng).toHaveBeenCalledTimes(2);
    expect(secondRng).toHaveBeenCalledTimes(2);
    expect(firstManager.getPlayerId()).toBe(secondManager.getPlayerId());
    expect(firstManager.getPlayerName()).toBe(secondManager.getPlayerName());
    expect(firstStorage.setItem).toHaveBeenCalledWith('playerId', firstManager.getPlayerId());
    expect(firstStorage.setItem).toHaveBeenCalledWith('playerName', firstManager.getPlayerName());
  });

  it('uses stored player identity values without touching the random source', () => {
    const localStorageMock = createLocalStorage({
      playerId: 'player_existing_123',
      playerName: 'Player Existing',
    });
    const rng = vi.fn(() => {
      throw new Error('random source should not be used for stored identity values');
    });

    vi.stubGlobal('localStorage', localStorageMock);
    vi.stubGlobal('WebSocket', class WebSocketStub {});

    const manager = new MultiplayerManager({} as Game, rng);

    expect(manager.getPlayerId()).toBe('player_existing_123');
    expect(manager.getPlayerName()).toBe('Player Existing');
    expect(rng).not.toHaveBeenCalled();
    expect(localStorageMock.setItem).not.toHaveBeenCalled();
  });
});
