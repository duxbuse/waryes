import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { JoinGameScreen } from '../../src/screens/JoinGameScreen';
import { GameLobbyScreen } from '../../src/screens/GameLobbyScreen';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));

const SOURCE_FILES = [
  '../../src/screens/JoinGameScreen.ts',
  '../../src/screens/GameLobbyScreen.ts',
] as const;

function createDeferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });

  return { promise, resolve, reject };
}

function createJoinGameScreen(openLobbiesPromise: Promise<unknown[]>) {
  const multiplayerManager = {
    getOpenLobbies: vi.fn().mockReturnValue(openLobbiesPromise),
    joinLobby: vi.fn(),
  };

  const game = {
    multiplayerManager,
    screenManager: {
      switchTo: vi.fn(),
    },
  } as any;

  return new JoinGameScreen(game);
}

function createLobbyScreen(lobbyOverrides: Partial<{
  code: string;
  hostId: string;
  players: Array<{
    id: string;
    name: string;
    team: 'team1' | 'team2' | 'spectator';
    deckId: string | null;
    isReady: boolean;
    isHost: boolean;
  }>;
  maxPlayers: number;
  mapSize: 'small' | 'medium' | 'large';
  mapSeed: number;
  status: 'waiting' | 'in_progress' | 'finished';
}> = {}) {
  const lobby = {
    code: 'ABCD-1234',
    hostId: 'player-1',
    players: [
      {
        id: 'player-1',
        name: 'Commander',
        team: 'team1' as const,
        deckId: 'default_deck',
        isReady: true,
        isHost: true,
      },
      {
        id: 'player-2',
        name: 'Admiral',
        team: 'team2' as const,
        deckId: 'starter_sdf_7th_mechanized',
        isReady: false,
        isHost: false,
      },
    ],
    maxPlayers: 10,
    mapSize: 'medium' as const,
    mapSeed: 7,
    status: 'waiting' as const,
    ...lobbyOverrides,
  };

  const callbacks = new Map<string, () => void>();
  const multiplayerManager = {
    on: vi.fn((event: string, callback: () => void) => callbacks.set(event, callback)),
    getCurrentLobby: vi.fn().mockReturnValue(lobby),
    getPlayerId: vi.fn().mockReturnValue('player-1'),
    isHost: vi.fn().mockReturnValue(true),
    updatePlayerState: vi.fn(),
    startGame: vi.fn(),
    kickPlayer: vi.fn(),
    leaveLobby: vi.fn(),
  };

  const game = {
    multiplayerManager,
    screenManager: {
      switchTo: vi.fn(),
    },
    startMultiplayerBattle: vi.fn(),
  } as any;

  return { screen: new GameLobbyScreen(game), multiplayerManager, lobby, callbacks };
}

describe('lobby screens', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    vi.stubGlobal('localStorage', {
      getItem: vi.fn(() => null),
      setItem: vi.fn(),
      removeItem: vi.fn(),
      clear: vi.fn(),
    });
  });

  it('renders loading, empty, and populated lobby states through DOM nodes', async () => {
    const deferred = createDeferred<unknown[]>();
    const screen = createJoinGameScreen(deferred.promise);

    const element = screen.getElement();
    const lobbyList = element.querySelector('#join-game-lobby-list') as HTMLElement | null;

    expect(lobbyList).not.toBeNull();

    screen.show();

    expect(lobbyList?.textContent?.trim()).toBe('Loading open lobbies...');

    deferred.resolve([]);
    await deferred.promise;
    await Promise.resolve();

    expect(lobbyList?.querySelector('#join-game-lobby-empty')).not.toBeNull();
    expect(lobbyList?.textContent).toContain('No open lobbies found.');
    expect(lobbyList?.textContent).toContain('Create a lobby from Skirmish Setup!');

    screen.hide();
  });

  it('renders open lobbies as cards with the expected visible content', async () => {
    const deferred = createDeferred<unknown[]>();
    const screen = createJoinGameScreen(deferred.promise);
    const lobbyList = screen.getElement().querySelector('#join-game-lobby-list') as HTMLElement | null;

    screen.show();

    deferred.resolve([
      {
        code: 'WXYZ-4321',
        host: 'Fleet Admiral',
        mapSize: 'large',
        playerCount: 3,
        maxPlayers: 10,
        status: 'waiting',
      },
    ]);
    await deferred.promise;
    await Promise.resolve();

    const lobbyCard = lobbyList?.querySelector('.join-game-lobby-card') as HTMLElement | null;
    expect(lobbyCard).not.toBeNull();
    expect(lobbyCard?.textContent).toContain('WXYZ-4321');
    expect(lobbyCard?.textContent).toContain('Host: Fleet Admiral');
    expect(lobbyCard?.textContent).toContain('3/10 players');
    expect(lobbyCard?.querySelector('button')?.textContent).toBe('JOIN');

    screen.hide();
  });

  it('renders team slots and updates readiness from confirmed lobby state', () => {
    const { screen, multiplayerManager, lobby, callbacks } = createLobbyScreen();

    screen.show();

    const element = screen.getElement();
    const team1Slots = element.querySelector('#lobby-team1-slots') as HTMLElement | null;
    const team2Slots = element.querySelector('#lobby-team2-slots') as HTMLElement | null;
    const readyBtn = element.querySelector('#lobby-ready-btn') as HTMLButtonElement | null;

    expect(team1Slots?.children).toHaveLength(5);
    expect(team2Slots?.children).toHaveLength(5);
    expect(team1Slots?.children[0]?.querySelector('.lobby-player-name')?.textContent).toContain('Commander');
    expect(team1Slots?.children[0]?.querySelector('.host-badge')?.textContent).toBe('(HOST)');
    expect(team1Slots?.children[0]?.querySelector('.you-badge')?.textContent).toBe('YOU');
    expect(team2Slots?.children[0]?.querySelector('.lobby-player-status')?.textContent).toBe('WAITING');
    expect(readyBtn?.textContent).toBe('⚜ NOT READY ⚜');

    readyBtn?.click();
    expect(multiplayerManager.updatePlayerState).toHaveBeenCalledWith({ isReady: false });
    expect(readyBtn?.textContent).toBe('⚜ NOT READY ⚜');

    lobby.players[0]!.isReady = false;
    callbacks.get('player_updated')?.();
    expect(readyBtn?.textContent).toBe('⚜ READY ⚜');

    screen.hide();
  });

  it('restores the cached starter deck and syncs it to the lobby state', () => {
    const deckId = 'starter_sdf_212th_heavy_armor';
    const storage = new Map<string, string>([
      ['waryes_friend_test_deck_id', deckId],
    ]);

    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => {
        storage.set(key, value);
      },
      removeItem: (key: string) => {
        storage.delete(key);
      },
      clear: () => {
        storage.clear();
      },
    });

    const { screen, multiplayerManager, lobby, callbacks } = createLobbyScreen({
      players: [
        {
          id: 'player-1',
          name: 'Commander',
          team: 'team1',
          deckId: null,
          isReady: false,
          isHost: true,
        },
        {
          id: 'player-2',
          name: 'Admiral',
          team: 'team2',
          deckId: 'default_deck',
          isReady: false,
          isHost: false,
        },
      ],
    });

    screen.show();

    expect(multiplayerManager.updatePlayerState).toHaveBeenCalledWith({ deckId, isReady: false });
    expect(lobby.players[0]!.deckId).toBeNull();

    lobby.players[0]!.deckId = deckId;
    callbacks.get('player_updated')?.();
    const element = screen.getElement();
    expect(element.querySelector('#lobby-team1-slots .lobby-player-slot')?.textContent).toContain('212th Heavy Armor Starter');
    expect(element.querySelector<HTMLSelectElement>('#lobby-deck-select')?.value).toBe(deckId);

    screen.hide();
  });

  it('does not use raw HTML assignment in the lobby screens', () => {
    for (const relativePath of SOURCE_FILES) {
      const sourcePath = resolve(TEST_DIR, relativePath);
      const source = readFileSync(sourcePath, 'utf8');

      expect(source).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
    }
  });
});
