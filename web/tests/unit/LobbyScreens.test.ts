import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mapSizeLabel } from '@shared/data/mapSizes';
import { JoinGameScreen } from '../../src/screens/JoinGameScreen';
import { GameLobbyScreen } from '../../src/screens/GameLobbyScreen';
import type { MultiplayerLobby, MultiplayerMatchSetup } from '../../src/game/managers/MultiplayerManager';
import { createQuickStartDeck } from '../../src/data/starterDecks';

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

function createLobbyScreen() {
  const lobby: MultiplayerLobby = {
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
    mapSize: 'large' as const,
    mapSeed: 7,
    status: 'waiting' as const,
  };

  const callbacks = new Map<string, (match?: MultiplayerMatchSetup) => void | Promise<void>>();
  const multiplayerManager = {
    on: vi.fn((event: string, callback: (match?: MultiplayerMatchSetup) => void | Promise<void>) => callbacks.set(event, callback)),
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

  return { screen: new GameLobbyScreen(game), multiplayerManager, lobby, callbacks, game };
}

describe('lobby screens', () => {
  beforeEach(() => localStorage.clear());

  it('switches from loading to the empty lobby message', async () => {
    const screen = createJoinGameScreen(Promise.resolve([]));

    const element = screen.getElement();
    const lobbyList = element.querySelector('#join-game-lobby-list') as HTMLElement | null;

    expect(lobbyList).not.toBeNull();

    screen.show();

    expect(lobbyList?.textContent?.trim()).toBe('Loading open lobbies...');

    await Promise.resolve();

    expect(lobbyList?.querySelector('#join-game-lobby-empty')).not.toBeNull();
    expect(lobbyList?.textContent).toContain('No open lobbies found.');
    expect(lobbyList?.textContent).toContain('Create a lobby from Skirmish Setup!');

    screen.hide();
  });

  it('renders open lobbies as cards with the expected visible content', async () => {
    const screen = createJoinGameScreen(Promise.resolve([{
      code: 'WXYZ-4321', host: 'Fleet Admiral', mapSize: 'xl',
      playerCount: 3, maxPlayers: 10, status: 'waiting',
    }]));
    screen.show();
    await Promise.resolve();
    const lobbyList = screen.getElement().querySelector('#join-game-lobby-list');

    const lobbyCard = lobbyList?.querySelector('.join-game-lobby-card') as HTMLElement | null;
    expect(lobbyCard).not.toBeNull();
    expect(lobbyCard?.textContent).toContain('WXYZ-4321');
    expect(lobbyCard?.textContent).toContain('Host: Fleet Admiral');
    expect(lobbyCard?.textContent).toContain(mapSizeLabel('xl'));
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
    localStorage.setItem('waryes_friend_test_deck_id', deckId);
    const { screen, multiplayerManager, lobby, callbacks } = createLobbyScreen();
    lobby.players[0]!.deckId = null;
    lobby.players[0]!.isReady = false;
    lobby.players[1]!.deckId = 'default_deck';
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

  it('loads legacy mount stock into the squad and sends only the chosen squad card to the lobby', () => {
    const { screen, multiplayerManager } = createLobbyScreen();
    const squad = { unitId: 'sdf_trooper', quantity: 8, veterancy: 0, transportId: 'sdf_transport_truck' };
    const truck = { unitId: squad.transportId, quantity: 8, veterancy: 0 };
    const old = { ...createQuickStartDeck(), id: 'legacy', units: [truck, squad], groups: [{ name: 'One', cards: [1] }] };
    localStorage.setItem('stellarSiege_decks', JSON.stringify([old]));
    screen.show();
    const select = screen.getElement().querySelector<HTMLSelectElement>('#lobby-deck-select')!;
    select.value = old.id;
    select.dispatchEvent(new Event('change'));
    expect(multiplayerManager.updatePlayerState).toHaveBeenCalledWith({
      deckId: old.id, isReady: false,
      customDeck: { ...old, activationPoints: 1, units: [squad], groups: [{ name: 'One', cards: [0] }] },
    });
    screen.hide();
  });

  it('offers legal custom decks to joining players and sends the full selected list', () => {
    const { screen, multiplayerManager } = createLobbyScreen();
    const deck = { ...createQuickStartDeck(), id: 'local-1', name: 'Watch' };
    localStorage.setItem('stellarSiege_decks', JSON.stringify([deck, { ...deck, id: 'invalid', units: [] }]));
    screen.show();
    const select = screen.getElement().querySelector<HTMLSelectElement>('#lobby-deck-select')!;
    expect(Array.from(select.options, option => option.value)).not.toContain('invalid');
    select.value = deck.id;
    select.dispatchEvent(new Event('change'));
    expect(multiplayerManager.updatePlayerState).toHaveBeenCalledWith({ deckId: deck.id, customDeck: deck, isReady: false });
    screen.hide();
  });

  it('starts the client battle with the Urban city selected by the host', async () => {
    const { callbacks, game, lobby } = createLobbyScreen();
    const deck = createQuickStartDeck();
    const match: MultiplayerMatchSetup = {
      lobbyCode: lobby.code,
      mapSeed: lobby.mapSeed,
      mapSize: 'large',
      urbanCity: 'tokyo',
      players: [{ id: 'player-1', team: 'player', deck }],
    };

    await callbacks.get('game_starting')?.(match);
    expect(game.startMultiplayerBattle).toHaveBeenCalledWith(lobby.mapSeed, 'large', deck, 'player', undefined, match);
  });
});
