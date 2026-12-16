/**
 * GameLobbyScreen - Multiplayer lobby where players prepare for battle
 */

import { mapSizeLabel } from '@shared/data/mapSizes';
import '../styles/lobby.css';
import { createEl, div, divider, panelCorners } from '../ui/elements';
import type { Game } from '../core/Game';
import { ScreenType } from '../core/ScreenManager';
import type { MultiplayerMatchSetup, MultiplayerPlayer } from '../game/managers/MultiplayerManager';
import { showConfirmDialog, showNotification } from '../core/UINotifications';
import {
  getCachedFriendTestDeckId,
  loadFriendTestSavedDecks,
  lobbyDeckSelection,
  resolveFriendTestDeck,
  setCachedFriendTestDeckId,
} from '../data/friendTestDecks';
import { createQuickStartDeck, getBuiltInFriendTestDeckById, STARTER_DECKS } from '../data/starterDecks';

type LobbyHost = Pick<Game, 'screenManager' | 'multiplayerManager' | 'startMultiplayerBattle'>;

export class GameLobbyScreen {
  private readonly container = createEl('div', { id: 'game-lobby-screen' });
  private readonly code = createEl('span', { id: 'lobby-code-value', className: 'code-value', text: '----' });
  private readonly team = createEl('select', { id: 'lobby-team-select' });
  private readonly deck = createEl('select', { id: 'lobby-deck-select' });
  private readonly savedDecks = createEl('optgroup', { attrs: { label: 'My Decks' } });
  private readonly ready = createEl('button', { id: 'lobby-ready-btn', className: 'lobby-action-btn ready-btn' });
  private readonly start = createEl('button', {
    id: 'lobby-start-btn', className: 'lobby-action-btn start-btn', text: '⚜ START GAME ⚜', style: { display: 'none' },
  });
  private readonly escape = (event: KeyboardEvent) => {
    if (event.key === 'Escape') void this.leaveLobby();
  };

  constructor(private readonly game: LobbyHost) {
    const leave = createEl('button', { className: 'back-btn', id: 'lobby-leave-btn', text: '← Leave' });
    const leaveFooter = createEl('button', {
      className: 'lobby-action-btn leave-btn', id: 'lobby-leave-btn-footer', text: '⚜ LEAVE LOBBY ⚜',
    });
    const copy = createEl('button', { className: 'copy-btn', id: 'lobby-copy-btn', text: 'COPY' });
    const header = div('lobby-header', leave, createEl('h2', { text: 'GAME LOBBY' }),
      div('lobby-game-code', createEl('span', { className: 'code-label', text: 'Game Code:' }), this.code, copy));

    const teams = [
      { id: 'team1', name: 'Team 1 (Defenders)' },
      { id: 'team2', name: 'Team 2 (Attackers)' },
    ];
    const options = div('lobby-options',
      field('Team', this.team, teams),
      field('Deck', this.deck, [createQuickStartDeck(), ...STARTER_DECKS]));
    this.deck.append(this.savedDecks);
    const row = div('teams-row', ...teams.map(({ id, name }) =>
      div('setup-section team-section', ...panelCorners(), createEl('h3', { text: name }),
        createEl('div', { id: 'lobby-' + id + '-slots', className: 'team-slots' }))));

    this.setReady(false);
    this.container.append(div('lobby-container',
      header, divider(['✦', '⚜', '✦']), div('lobby-content', options, row),
      divider(['⚔'], 'footer-divider'), div('lobby-footer', this.ready, this.start, leaveFooter)));

    copy.onclick = () => {
      const code = this.code.textContent;
      if (!code || code === '----') return;
      void navigator.clipboard.writeText(code);
      copy.textContent = 'COPIED!';
      setTimeout(() => { copy.textContent = 'COPY'; }, 2000);
    };
    leave.onclick = leaveFooter.onclick = () => this.leaveLobby();
    this.team.onchange = () => {
      const team = this.team.value;
      if ((team === 'team1' || team === 'team2') && team !== this.getCurrentPlayer()?.team) {
        game.multiplayerManager.updatePlayerState({ team, isReady: false });
      }
    };
    this.deck.onchange = () => {
      const deck = resolveFriendTestDeck(this.deck.value);
      if (deck && deck.id !== this.getCurrentPlayer()?.deckId) {
        setCachedFriendTestDeckId(deck.id);
        game.multiplayerManager.updatePlayerState({ ...lobbyDeckSelection(deck), isReady: false });
      }
    };
    this.ready.onclick = () => {
      const player = this.getCurrentPlayer();
      if (player?.deckId) game.multiplayerManager.updatePlayerState({ isReady: !player.isReady });
    };
    this.start.onclick = () => game.multiplayerManager.startGame(this.getCurrentPlayer()?.deckId);
    this.setupCallbacks();
  }

  private setReady(ready: boolean) {
    this.ready.classList.toggle('is-ready', ready);
    this.ready.textContent = ready ? '⚜ NOT READY ⚜' : '⚜ READY ⚜';
  }

  private setupCallbacks(): void {
    this.game.multiplayerManager.on('player_joined', () => this.refreshPlayerLists());
    this.game.multiplayerManager.on('player_left', () => this.refreshPlayerLists());
    this.game.multiplayerManager.on('player_updated', () => this.refreshPlayerLists());

    this.game.multiplayerManager.on('game_starting', async (match: MultiplayerMatchSetup) => {
      const { mapSeed, mapSize, players } = match;
      this.refreshPlayerLists();
      const player = players.find((entry) => entry.id === this.game.multiplayerManager.getPlayerId());
      if (!player) return;

      showNotification(`Game starting · ${mapSizeLabel(mapSize)} · Seed ${mapSeed}`, 5000);
      try {
        await this.game.startMultiplayerBattle(mapSeed, mapSize, player.deck, player.team, undefined, match);
      } catch (error) {
        console.error('[Multiplayer] Failed to open deployment:', error);
        showNotification('Failed to open multiplayer deployment', 5000);
      }
    });

    this.game.multiplayerManager.on('kicked', () => {
      showNotification('You were kicked from the lobby', 5000);
      this.game.screenManager.switchTo(ScreenType.MainMenu);
    });
  }

  private getCurrentPlayer(): MultiplayerPlayer | undefined {
    const manager = this.game.multiplayerManager;
    return manager.getCurrentLobby()?.players.find((player) => player.id === manager.getPlayerId());
  }

  private refreshPlayerLists(): void {
    const lobby = this.game.multiplayerManager.getCurrentLobby();
    if (!lobby) return;

    this.code.textContent = lobby.code;
    const team1Container = this.container.querySelector('#lobby-team1-slots');
    const team2Container = this.container.querySelector('#lobby-team2-slots');
    if (!team1Container || !team2Container) return;

    const playerId = this.game.multiplayerManager.getPlayerId();
    const isHost = this.game.multiplayerManager.isHost();
    const team1Players = lobby.players.filter((p) => p.team === 'team1');
    const team2Players = lobby.players.filter((p) => p.team === 'team2');

    team1Container.replaceChildren(this.renderTeamSlots(team1Players, playerId, isHost));
    team2Container.replaceChildren(this.renderTeamSlots(team2Players, playerId, isHost));

    const currentPlayer = this.getCurrentPlayer();
    const waiting = lobby.status === 'waiting';
    this.team.disabled = this.deck.disabled = !waiting || !currentPlayer;
    this.team.value = currentPlayer?.team ?? '';
    this.deck.value = currentPlayer?.deckId ?? '';
    this.ready.disabled = !waiting || !currentPlayer?.deckId;
    this.setReady(currentPlayer?.isReady ?? false);
    this.start.style.display = isHost ? 'block' : 'none';
    this.start.disabled = !waiting
      || lobby.players.length !== 2
      || team1Players.length !== 1
      || team2Players.length !== 1
      || !lobby.players.every((player) => player.isReady && player.deckId);
  }

  private syncDeckSelection(): void {
    const currentPlayer = this.getCurrentPlayer();
    if (!currentPlayer) return;

    const saved = loadFriendTestSavedDecks();
    this.savedDecks.replaceChildren(...saved.map(deck => new Option(deck.name, deck.id)));
    this.savedDecks.hidden = saved.length === 0;
    if (currentPlayer.deckId) {
      setCachedFriendTestDeckId(currentPlayer.deckId);
      return;
    }
    const deck = resolveFriendTestDeck(getCachedFriendTestDeckId(), saved) ?? createQuickStartDeck();
    setCachedFriendTestDeckId(deck.id);
    this.game.multiplayerManager.updatePlayerState({ ...lobbyDeckSelection(deck), isReady: false });
  }

  private renderTeamSlots(players: MultiplayerPlayer[], currentPlayerId: string, isHost: boolean): DocumentFragment {
    const fragment = document.createDocumentFragment();
    const maxSlots = 5;

    for (let i = 0; i < maxSlots; i += 1) {
      const player = players[i];
      if (player) {
        fragment.appendChild(createPlayerSlot(player, currentPlayerId, isHost, async (kickId, kickName) => {
          const confirmed = await showConfirmDialog(`Kick ${kickName}?`);
          if (confirmed) {
            this.game.multiplayerManager.kickPlayer(kickId);
          }
        }));
      } else {
        fragment.appendChild(div('lobby-empty-slot', 'OPEN SLOT'));
      }
    }

    return fragment;
  }

  private async leaveLobby(): Promise<void> {
    const confirmed = await showConfirmDialog('Leave lobby?');
    if (confirmed) {
      this.game.multiplayerManager.leaveLobby();
      this.game.screenManager.switchTo(ScreenType.MainMenu);
    }
  }

  show(): void {
    this.container.style.display = 'flex';
    this.syncDeckSelection();
    this.refreshPlayerLists();

    document.addEventListener('keydown', this.escape);
  }

  hide(): void {
    this.container.style.display = 'none';
    document.removeEventListener('keydown', this.escape);
  }

  getElement(): HTMLElement {
    return this.container;
  }
}

function field(title: string, select: HTMLSelectElement, choices: ReadonlyArray<{ id: string; name: string }>) {
  for (const choice of choices) select.append(new Option(choice.name, choice.id));
  const label = createEl('label', { attrs: { for: select.id }, text: title });
  return createEl('div', {}, [label, select]);
}

function createPlayerSlot(
  player: MultiplayerPlayer,
  currentPlayerId: string,
  isHost: boolean,
  onKick: (playerId: string, playerName: string) => void | Promise<void>,
): HTMLDivElement {
  const isYou = player.id === currentPlayerId;
  const name = createEl('span', { className: 'lobby-player-name', text: player.name });
  if (player.isHost) name.append(createEl('span', { className: 'host-badge', text: '(HOST)' }));
  if (isYou) name.append(createEl('span', { className: 'you-badge', text: 'YOU' }));

  const deckLabel = player.deckId ? player.deckName ?? getBuiltInFriendTestDeckById(player.deckId)?.name ?? player.deckId : 'Not selected';
  const info = div('lobby-player-info', name, createEl('span', {
    className: 'lobby-player-deck', text: 'Deck: ' + deckLabel,
  }));
  const status = createEl('span', {
    className: 'lobby-player-status ' + (player.isReady ? 'ready' : 'not-ready'),
    text: player.isReady ? '✓ READY' : 'WAITING',
  });
  const slot = div('lobby-player-slot', info, status);
  slot.classList.toggle('ready', player.isReady);
  slot.classList.toggle('is-you', isYou);
  if (isHost && !isYou) {
    const kick = createEl('button', {
      className: 'lobby-kick-btn', text: 'KICK', dataset: { playerId: player.id, playerName: player.name },
    });
    kick.onclick = () => onKick(player.id, player.name);
    slot.appendChild(kick);
  }
  return slot;
}
