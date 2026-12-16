import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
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
    vi.stubGlobal('sessionStorage', createLocalStorage());
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('generates distinct guest IDs even when startup time and the game RNG are the same', () => {
    const firstStorage = createLocalStorage();
    const secondStorage = createLocalStorage();
    vi.spyOn(Date, 'now').mockReturnValue(1700000000000);
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });

    vi.stubGlobal('localStorage', firstStorage);
    const firstRng = vi.fn(() => 0.4321);
    const firstManager = new MultiplayerManager(firstRng);

    vi.stubGlobal('localStorage', secondStorage);
    const secondRng = vi.fn(() => 0.4321);
    const secondManager = new MultiplayerManager(secondRng);

    expect(randomSpy).not.toHaveBeenCalled();
    expect(firstRng).toHaveBeenCalledTimes(1);
    expect(secondRng).toHaveBeenCalledTimes(1);
    expect(firstManager.getPlayerId()).not.toBe(secondManager.getPlayerId());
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

    const manager = new MultiplayerManager(rng);

    expect(manager.getPlayerId()).toBe('player_existing_123');
    expect(manager.getPlayerName()).toBe('Player Existing');
    expect(rng).not.toHaveBeenCalled();
    expect(localStorageMock.setItem).not.toHaveBeenCalled();
  });

  it.each([{}, { urbanCity: 'tokyo' as const }, { biome: 'cities' as const }, { biome: 'plains' as const }])('includes the selected deck, size, seed and optional biome or city %o when creating a lobby', async selection => {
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

    const manager = new MultiplayerManager(rng);
    await manager.connect();
    const creation = manager.createLobby('xxl', 'deck-2', 42, selection);
    await Promise.resolve();

    const ws = (manager as any).ws as {
      sentMessages: string[];
      onmessage: (event: { data: string }) => void;
    };
    const message = JSON.parse(ws.sentMessages.at(-1) as string);

    expect(message.type).toBe('create_lobby');
    expect(message.mapSize).toBe('xxl');
    expect(message.deckId).toBe('deck-2');
    expect(message.mapSeed).toBe(42);
    expect(message.urbanCity).toBe('urbanCity' in selection ? selection.urbanCity : undefined);
    expect(message.biome).toBe('biome' in selection ? selection.biome : undefined);
    expect(message.playerId).toBe('player_existing_123');

    const lobby = { code: 'ABCD-1234', players: [] };
    const resumeToken = 'host-seat-test-credential';
    ws.onmessage({ data: JSON.stringify({ type: 'lobby_created', lobby, resumeToken }) });
    await expect(creation).resolves.toEqual(lobby);
    expect(sessionStorage.getItem('multiplayerActiveMatch')).toBeNull();
    ws.onmessage({ data: JSON.stringify({ type: 'game_starting', session: { lobbyCode: lobby.code } }) });
    expect(JSON.parse(sessionStorage.getItem('multiplayerActiveMatch')!)).toEqual({
      code: lobby.code, playerId: 'player_existing_123', resumeToken,
    });
  });

  it('reconnects a saved match with the same player identity and clears it when the match ends', async () => {
    const localStorageMock = createLocalStorage({
      playerId: 'player_existing_123',
      playerName: 'Player Existing',
    });
    const seat = { code: 'ABCD-1234', playerId: 'player_existing_123', resumeToken: 'private-seat-test-credential' };
    const matchStorage = createLocalStorage({ multiplayerActiveMatch: JSON.stringify(seat) });
    const rng = vi.fn(() => 0.25);

    vi.stubGlobal('localStorage', localStorageMock);
    vi.stubGlobal('sessionStorage', matchStorage);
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

    const manager = new MultiplayerManager(rng);
    await manager.connect();

    const reconnect = manager.reconnectSavedMatch();
    await Promise.resolve();

    const ws = (manager as any).ws as {
      sentMessages: string[];
      onmessage: (event: { data: string }) => void;
    };
    expect(JSON.parse(ws.sentMessages.at(-1)!)).toEqual({
      type: 'reconnect',
      playerId: 'player_existing_123',
      code: 'ABCD-1234',
      resumeToken: seat.resumeToken,
    });

    const lobby = { code: 'ABCD-1234', status: 'in_progress', players: [] };
    const acknowledgment = { type: 'reconnect_accepted', playerId: 'player_existing_123', lobby };
    ws.onmessage({ data: JSON.stringify(acknowledgment) });
    await expect(reconnect).resolves.toEqual(acknowledgment);
    expect(manager.getCurrentLobby()).toEqual(lobby);

    ws.onmessage({ data: JSON.stringify({
      type: 'game_event',
      eventType: 'victory',
      lobbyCode: 'ABCD-1234',
    }) });
    expect(manager.getCurrentLobby()?.status).toBe('finished');
    expect(matchStorage.getItem('multiplayerActiveMatch')).toBeNull();
    await expect(new MultiplayerManager(rng).reconnectSavedMatch()).resolves.toBeNull();
  });
});
