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

  it('includes the selected deck id when creating a lobby', async () => {
    const localStorageMock = createLocalStorage({
      playerId: 'player_existing_123',
      playerName: 'Player Existing',
    });
    const rng = vi.fn(() => 0.25);

    vi.stubGlobal('localStorage', localStorageMock);
    vi.stubGlobal('WebSocket', class WebSocketStub {
      static readonly OPEN = 1;
      readonly readyState = WebSocketStub.OPEN;
      readonly sentMessages: string[] = [];
      onopen: (() => void) | null = null;
      onmessage: ((event: { data: string }) => void) | null = null;
      onerror: ((event: unknown) => void) | null = null;
      onclose: (() => void) | null = null;

      constructor(_url: string) {
        queueMicrotask(() => {
          this.onopen?.();
        });
      }

      send(message: string): void {
        this.sentMessages.push(message);
      }

      close(): void {
        this.onclose?.();
      }
    });

    const manager = new MultiplayerManager({} as Game, rng);
    await manager.connect();
    await manager.createLobby('small', 'deck-2');

    const ws = (manager as any).ws as { sentMessages: string[] };
    const message = JSON.parse(ws.sentMessages.at(-1) as string);

    expect(message.type).toBe('create_lobby');
    expect(message.deckId).toBe('deck-2');
    expect(message.playerId).toBe('player_existing_123');
  });

  it('uses the persisted lobby code when notifying the server about a reconnect after a reload', async () => {
    const localStorageMock = createLocalStorage({
      playerId: 'player_existing_123',
      playerName: 'Player Existing',
      multiplayerLobbyCode: 'ABCD-1234',
    });
    const rng = vi.fn(() => 0.25);

    vi.stubGlobal('localStorage', localStorageMock);
    vi.stubGlobal('WebSocket', class WebSocketStub {
      static readonly OPEN = 1;
      readonly readyState = WebSocketStub.OPEN;
      readonly sentMessages: string[] = [];
      onopen: (() => void) | null = null;
      onmessage: ((event: { data: string }) => void) | null = null;
      onerror: ((event: unknown) => void) | null = null;
      onclose: (() => void) | null = null;

      constructor(_url: string) {
        queueMicrotask(() => {
          this.onopen?.();
        });
      }

      send(message: string): void {
        this.sentMessages.push(message);
      }

      close(): void {
        this.onclose?.();
      }
    });

    const manager = new MultiplayerManager({} as Game, rng);
    await manager.connect();

    (manager as any).currentLobby = null;
    (manager as any).connect = vi.fn().mockResolvedValue(undefined);
    const send = vi.fn();
    (manager as any).send = send;

    vi.spyOn(globalThis, 'setTimeout').mockImplementation(((handler: TimerHandler) => {
      if (typeof handler === 'function') {
        handler();
      }
      return 1 as unknown as number;
    }) as typeof setTimeout);

    (manager as any).attemptReconnect();
    await Promise.resolve();

    expect(send).toHaveBeenCalledWith({
      type: 'reconnect',
      playerId: 'player_existing_123',
      code: 'ABCD-1234',
    });
  });
});
