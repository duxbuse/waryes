/**
 * GameLobbyScreen - Multiplayer lobby where players prepare for battle
 */

import type { Game } from '../core/Game';
import { ScreenType } from '../core/ScreenManager';
import type { MultiplayerPlayer } from '../game/managers/MultiplayerManager';
import { showConfirmDialog, showNotification } from '../core/UINotifications';
import {
  FRIEND_TEST_DEFAULT_DECK_ID,
  getCachedFriendTestDeckId,
  resolveFriendTestDeck,
  setCachedFriendTestDeckId,
} from '../data/friendTestDecks';

export class GameLobbyScreen {
  private readonly game: Game;
  private readonly container: HTMLElement;
  private escHandler: ((e: KeyboardEvent) => void) | null = null;

  constructor(game: Game) {
    this.game = game;
    this.container = document.createElement('div');
    this.container.id = 'game-lobby-screen';
    this.buildScreen();
    this.injectStyles();
    this.setupCallbacks();
  }

  private buildScreen(): void {
    const lobbyContainer = document.createElement('div');
    lobbyContainer.className = 'lobby-container';

    lobbyContainer.append(
      createLobbyHeader(),
      createDivider('gothic-divider', ['\u2726', '\u269c', '\u2726'], 'align-self: center;'),
      createLobbyContent(),
      createFooterDivider(),
      createLobbyFooter(),
    );

    this.container.replaceChildren(lobbyContainer);
  }

  private injectStyles(): void {
    if (document.getElementById('game-lobby-styles')) return;

    const style = document.createElement('style');
    style.id = 'game-lobby-styles';
    style.textContent = `
      #game-lobby-screen {
        position: absolute;
        inset: 0;
        background: transparent;
        z-index: 100;
        display: flex;
        justify-content: center;
        align-items: center;
      }

      #game-lobby-screen.hidden {
        display: none;
      }

      .lobby-container {
        width: 90%;
        max-width: 900px;
        max-height: 90vh;
        display: flex;
        flex-direction: column;
        background: linear-gradient(175deg, var(--steel-mid), var(--steel-dark));
        border: 1px solid var(--steel-highlight);
        padding: 20px;
        box-sizing: border-box;
        position: relative;
        overflow: hidden;
      }

      .lobby-container::before {
        content: '';
        position: absolute;
        inset: -3px;
        border: 1px solid var(--gold-dim);
        opacity: 0.15;
        pointer-events: none;
      }

      .lobby-header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 12px;
        padding-bottom: 12px;
        border-bottom: 2px solid var(--gold-dim);
        position: relative;
      }

      .lobby-header h2 {
        color: var(--amber);
        font-family: var(--font-heading);
        letter-spacing: 4px;
        margin: 0;
        font-size: 18px;
      }

      .lobby-game-code {
        display: flex;
        align-items: center;
        gap: 10px;
      }

      .lobby-game-code .code-label {
        font-family: var(--font-mono);
        font-size: 11px;
        color: var(--steel-bright);
        letter-spacing: 1px;
        text-transform: uppercase;
      }

      .lobby-game-code .code-value {
        font-family: var(--font-mono);
        font-size: 20px;
        font-weight: bold;
        color: var(--amber);
        letter-spacing: 3px;
      }

      .lobby-game-code .copy-btn {
        padding: 4px 12px;
        font-family: var(--font-mono);
        font-size: 10px;
        font-weight: bold;
        letter-spacing: 1px;
        background: linear-gradient(180deg, var(--steel-light), var(--steel-mid));
        border: 1px solid var(--steel-highlight);
        color: var(--gold);
        cursor: pointer;
      }

      .lobby-content {
        flex: 1 1 auto;
        display: flex;
        flex-direction: column;
        gap: 15px;
        overflow-y: auto;
        min-height: 0;
        max-height: calc(90vh - 220px);
      }

      .teams-row {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        gap: 15px;
      }

      .setup-section.team-section {
        position: relative;
        padding: 16px;
        border: 1px solid var(--steel-highlight);
        background: rgba(0, 0, 0, 0.15);
      }

      .setup-section.team-section h3 {
        margin: 0 0 12px;
        font-family: var(--font-heading);
        color: var(--amber);
      }

      .team-slots {
        display: flex;
        flex-direction: column;
        gap: 8px;
      }

      .lobby-player-slot {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 8px 12px;
        background: rgba(0, 0, 0, 0.3);
        border: 1px solid var(--steel-light);
        font-size: 13px;
        min-height: 46px;
      }

      .lobby-player-info {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
      }

      .lobby-player-slot.ready {
        border-color: var(--cyan);
        background: rgba(0, 255, 204, 0.06);
      }

      .lobby-player-slot.is-you {
        background: rgba(0, 170, 255, 0.12);
        border-color: rgba(0, 170, 255, 0.4);
      }

      .lobby-player-name {
        font-family: var(--font-heading);
        font-size: 13px;
        font-weight: bold;
        color: #e0e0e0;
        min-width: 0;
      }

      .lobby-player-name .host-badge,
      .lobby-player-name .you-badge {
        font-family: var(--font-mono);
        font-size: 9px;
        letter-spacing: 1px;
        margin-left: 6px;
      }

      .lobby-player-name .host-badge {
        color: var(--amber);
        opacity: 0.8;
      }

      .lobby-player-name .you-badge {
        background: var(--blue-primary);
        color: #000;
        padding: 1px 5px;
      }

      .lobby-player-status {
        font-family: var(--font-mono);
        font-size: 11px;
        letter-spacing: 1px;
      }

      .lobby-player-status.ready {
        color: var(--cyan);
      }

      .lobby-player-status.not-ready {
        color: var(--steel-bright);
        opacity: 0.6;
      }

      .lobby-player-deck {
        font-family: var(--font-mono);
        font-size: 10px;
        letter-spacing: 1px;
        color: var(--steel-bright);
        opacity: 0.8;
        text-transform: uppercase;
      }

      .lobby-kick-btn {
        padding: 3px 8px;
        font-family: var(--font-mono);
        font-size: 10px;
        background: rgba(255, 34, 0, 0.2);
        border: 1px solid rgba(255, 34, 0, 0.4);
        color: var(--red-glow);
        cursor: pointer;
      }

      .lobby-empty-slot {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 8px 12px;
        min-height: 46px;
        border: 1px dashed var(--steel-light);
        opacity: 0.3;
        font-family: var(--font-mono);
        font-size: 11px;
        color: var(--steel-bright);
        letter-spacing: 2px;
      }

      .lobby-footer {
        display: flex;
        gap: 15px;
        justify-content: center;
        flex-shrink: 0;
        padding-bottom: 10px;
      }

      .lobby-action-btn {
        padding: 14px 40px;
        font-family: var(--font-heading);
        font-size: 13px;
        font-weight: 700;
        letter-spacing: 3px;
        text-transform: uppercase;
        cursor: pointer;
        transition: all 0.2s;
        clip-path: polygon(12px 0, calc(100% - 12px) 0, 100% 50%, calc(100% - 12px) 100%, 12px 100%, 0 50%);
      }

      .lobby-action-btn.ready-btn {
        background: linear-gradient(180deg, rgba(0, 255, 204, 0.3), rgba(0, 200, 160, 0.2));
        border: 1px solid var(--cyan);
        color: var(--cyan);
      }

      .lobby-action-btn.ready-btn.is-ready {
        background: linear-gradient(180deg, rgba(255, 34, 0, 0.3), rgba(200, 20, 0, 0.2));
        border-color: var(--red-glow);
        color: var(--red-glow);
      }

      .lobby-action-btn.start-btn {
        background: linear-gradient(180deg, rgba(255, 136, 0, 0.3), rgba(255, 136, 0, 0.15));
        border: 1px solid var(--amber);
        color: var(--amber-light);
      }

      .lobby-action-btn.leave-btn {
        background: linear-gradient(180deg, var(--steel-light), var(--steel-mid));
        border: 1px solid var(--steel-highlight);
        color: var(--steel-bright);
      }
    `;
    document.head.appendChild(style);
  }

  private bindEvents(): void {
    const copyBtn = this.container.querySelector('#lobby-copy-btn') as HTMLButtonElement | null;
    if (copyBtn) {
      copyBtn.onclick = () => {
        const code = this.container.querySelector('#lobby-code-value')?.textContent;
        if (code && code !== '----') {
          navigator.clipboard.writeText(code);
          copyBtn.textContent = 'COPIED!';
          setTimeout(() => {
            copyBtn.textContent = 'COPY';
          }, 2000);
        }
      };
    }

    const leaveHeaderBtn = this.container.querySelector('#lobby-leave-btn') as HTMLButtonElement | null;
    if (leaveHeaderBtn) {
      leaveHeaderBtn.onclick = () => this.leaveLobby();
    }

    const leaveFooterBtn = this.container.querySelector('#lobby-leave-btn-footer') as HTMLButtonElement | null;
    if (leaveFooterBtn) {
      leaveFooterBtn.onclick = () => this.leaveLobby();
    }

    const readyBtn = this.container.querySelector('#lobby-ready-btn') as HTMLButtonElement | null;
    if (readyBtn) {
      readyBtn.onclick = () => this.toggleReady();
    }

    const startBtn = this.container.querySelector('#lobby-start-btn') as HTMLButtonElement | null;
    if (startBtn) {
      startBtn.onclick = () => this.startGame();
    }
  }

  private setupCallbacks(): void {
    this.game.multiplayerManager.on('player_joined', () => this.refreshPlayerLists());
    this.game.multiplayerManager.on('player_left', () => this.refreshPlayerLists());
    this.game.multiplayerManager.on('player_updated', (playerId: string, updates: Partial<MultiplayerPlayer>) => {
      const lobby = this.game.multiplayerManager.getCurrentLobby();
      const player = lobby?.players.find((entry) => entry.id === playerId);
      if (player) {
        Object.assign(player, updates);
      }
      this.refreshPlayerLists();
    });

    this.game.multiplayerManager.on('game_starting', async (mapSeed: number, mapSize: string) => {
      showNotification(`Game starting! Map: ${mapSize}, Seed: ${mapSeed}`, 5000);

      const lobby = this.game.multiplayerManager.getCurrentLobby();
      const playerId = this.game.multiplayerManager.getPlayerId();
      const player = lobby?.players.find((p) => p.id === playerId);
      const deckId = player?.deckId ?? null;
      const playerTeam = player?.team === 'team2' ? 'team2' : 'team1';

      await this.game.startMultiplayerBattle(
        mapSeed,
        mapSize as 'small' | 'medium' | 'large',
        deckId,
        playerTeam,
      );
    });

    this.game.multiplayerManager.on('kicked', () => {
      showNotification('You were kicked from the lobby', 5000);
      this.game.screenManager.switchTo(ScreenType.MainMenu);
    });
  }

  private refreshPlayerLists(): void {
    const lobby = this.game.multiplayerManager.getCurrentLobby();
    if (!lobby) return;

    const codeEl = this.container.querySelector('#lobby-code-value');
    if (codeEl) {
      codeEl.textContent = lobby.code;
    }

    const team1Container = this.container.querySelector('#lobby-team1-slots');
    const team2Container = this.container.querySelector('#lobby-team2-slots');
    if (!team1Container || !team2Container) return;

    const playerId = this.game.multiplayerManager.getPlayerId();
    const isHost = this.game.multiplayerManager.isHost();
    const team1Players = lobby.players.filter((p) => p.team === 'team1');
    const team2Players = lobby.players.filter((p) => p.team === 'team2');

    team1Container.replaceChildren(this.renderTeamSlots(team1Players, playerId, isHost));
    team2Container.replaceChildren(this.renderTeamSlots(team2Players, playerId, isHost));

    const startBtn = this.container.querySelector('#lobby-start-btn') as HTMLElement | null;
    if (startBtn) {
      startBtn.style.display = isHost ? 'block' : 'none';
    }
  }

  private syncDeckSelection(): void {
    const lobby = this.game.multiplayerManager.getCurrentLobby();
    if (!lobby) return;

    const playerId = this.game.multiplayerManager.getPlayerId();
    const currentPlayer = lobby.players.find((player) => player.id === playerId);
    if (!currentPlayer) return;

    const cachedDeckId = getCachedFriendTestDeckId();
    const targetDeckId = resolveFriendTestDeck(cachedDeckId)?.id
      ?? resolveFriendTestDeck(currentPlayer.deckId)?.id
      ?? (currentPlayer.deckId ?? FRIEND_TEST_DEFAULT_DECK_ID);

    if (currentPlayer.deckId !== targetDeckId) {
      currentPlayer.deckId = targetDeckId;
      currentPlayer.isReady = false;
      setCachedFriendTestDeckId(targetDeckId);
      this.game.multiplayerManager.updatePlayerState({ deckId: targetDeckId, isReady: false });
    } else if (cachedDeckId !== targetDeckId) {
      setCachedFriendTestDeckId(targetDeckId);
    }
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
        fragment.appendChild(createEmptySlot());
      }
    }

    return fragment;
  }

  private toggleReady(): void {
    const readyBtn = this.container.querySelector('#lobby-ready-btn') as HTMLButtonElement | null;
    if (!readyBtn) return;

    const isCurrentlyReady = readyBtn.classList.contains('is-ready');
    const nextReadyState = !isCurrentlyReady;

    this.game.multiplayerManager.updatePlayerState({
      isReady: nextReadyState,
    });

    setReadyButtonState(readyBtn, nextReadyState);
  }

  private startGame(): void {
    const lobby = this.game.multiplayerManager.getCurrentLobby();
    const playerId = this.game.multiplayerManager.getPlayerId();
    const deckId = lobby?.players.find((player) => player.id === playerId)?.deckId
      ?? getCachedFriendTestDeckId()
      ?? null;

    this.game.multiplayerManager.startGame(deckId);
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
    this.bindEvents();
    this.syncDeckSelection();
    this.refreshPlayerLists();

    const readyBtn = this.container.querySelector('#lobby-ready-btn') as HTMLButtonElement | null;
    if (readyBtn) {
      setReadyButtonState(readyBtn, false);
    }

    this.escHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        this.leaveLobby();
      }
    };
    document.addEventListener('keydown', this.escHandler);
  }

  hide(): void {
    this.container.style.display = 'none';

    if (this.escHandler) {
      document.removeEventListener('keydown', this.escHandler);
      this.escHandler = null;
    }
  }

  getElement(): HTMLElement {
    return this.container;
  }
}

function createLobbyHeader(): HTMLDivElement {
  const header = document.createElement('div');
  header.className = 'lobby-header';

  const leaveBtn = document.createElement('button');
  leaveBtn.className = 'back-btn';
  leaveBtn.id = 'lobby-leave-btn';
  leaveBtn.textContent = '\u2190 Leave';

  const title = document.createElement('h2');
  title.textContent = 'GAME LOBBY';

  const gameCode = document.createElement('div');
  gameCode.className = 'lobby-game-code';

  const codeLabel = document.createElement('span');
  codeLabel.className = 'code-label';
  codeLabel.textContent = 'Game Code:';

  const codeValue = document.createElement('span');
  codeValue.className = 'code-value';
  codeValue.id = 'lobby-code-value';
  codeValue.textContent = '----';

  const copyBtn = document.createElement('button');
  copyBtn.className = 'copy-btn';
  copyBtn.id = 'lobby-copy-btn';
  copyBtn.textContent = 'COPY';

  gameCode.append(codeLabel, codeValue, copyBtn);
  header.append(leaveBtn, title, gameCode);
  return header;
}

function createDivider(className: string, symbols: string[], style: string): HTMLDivElement {
  const divider = document.createElement('div');
  divider.className = className;
  divider.style.cssText = style;

  const leftLine = document.createElement('div');
  leftLine.className = 'line';
  divider.appendChild(leftLine);

  for (const symbol of symbols) {
    const sym = document.createElement('span');
    sym.className = 'sym';
    sym.textContent = symbol;
    divider.appendChild(sym);
  }

  const rightLine = document.createElement('div');
  rightLine.className = 'line';
  divider.appendChild(rightLine);
  return divider;
}

function createLobbyContent(): HTMLDivElement {
  const content = document.createElement('div');
  content.className = 'lobby-content';

  const teamsRow = document.createElement('div');
  teamsRow.className = 'teams-row';
  teamsRow.append(
    createTeamSection('Team 1 (Defenders)', 'lobby-team1-slots'),
    createTeamSection('Team 2 (Attackers)', 'lobby-team2-slots'),
  );

  content.appendChild(teamsRow);
  return content;
}

function createTeamSection(title: string, slotsId: string): HTMLDivElement {
  const section = document.createElement('div');
  section.className = 'setup-section team-section';

  section.append(
    createCornerFlourish('tl'),
    createCornerFlourish('tr'),
    createCornerFlourish('bl'),
    createCornerFlourish('br'),
  );

  const heading = document.createElement('h3');
  heading.textContent = title;

  const slots = document.createElement('div');
  slots.id = slotsId;
  slots.className = 'team-slots';

  section.append(heading, slots);
  return section;
}

function createFooterDivider(): HTMLDivElement {
  return createDivider('footer-divider', ['\u2694'], 'max-width: none; width: 80%; margin: 0 auto;');
}

function createLobbyFooter(): HTMLDivElement {
  const footer = document.createElement('div');
  footer.className = 'lobby-footer';

  const readyBtn = document.createElement('button');
  readyBtn.id = 'lobby-ready-btn';
  readyBtn.className = 'lobby-action-btn ready-btn';
  setReadyButtonState(readyBtn, false);

  const startBtn = document.createElement('button');
  startBtn.id = 'lobby-start-btn';
  startBtn.className = 'lobby-action-btn start-btn';
  startBtn.style.display = 'none';
  startBtn.textContent = '\u269c START GAME \u269c';

  const leaveBtn = document.createElement('button');
  leaveBtn.id = 'lobby-leave-btn-footer';
  leaveBtn.className = 'lobby-action-btn leave-btn';
  leaveBtn.textContent = '\u269c LEAVE LOBBY \u269c';

  footer.append(readyBtn, startBtn, leaveBtn);
  return footer;
}

function createCornerFlourish(position: 'tl' | 'tr' | 'bl' | 'br'): HTMLDivElement {
  const flourish = document.createElement('div');
  flourish.className = `corner-flourish ${position}`;

  const diamond = document.createElement('div');
  diamond.className = 'diamond';

  flourish.appendChild(diamond);
  return flourish;
}

function createPlayerSlot(
  player: MultiplayerPlayer,
  currentPlayerId: string,
  isHost: boolean,
  onKick: (playerId: string, playerName: string) => void | Promise<void>,
): HTMLDivElement {
  const isYou = player.id === currentPlayerId;
  const slot = document.createElement('div');
  slot.className = `lobby-player-slot${player.isReady ? ' ready' : ''}${isYou ? ' is-you' : ''}`;

  const info = document.createElement('div');
  info.className = 'lobby-player-info';

  const name = document.createElement('span');
  name.className = 'lobby-player-name';
  name.appendChild(document.createTextNode(player.name));

  if (player.isHost) {
    const hostBadge = document.createElement('span');
    hostBadge.className = 'host-badge';
    hostBadge.textContent = '(HOST)';
    name.appendChild(hostBadge);
  }

  if (isYou) {
    const youBadge = document.createElement('span');
    youBadge.className = 'you-badge';
    youBadge.textContent = 'YOU';
    name.appendChild(youBadge);
  }

  const deck = document.createElement('span');
  deck.className = 'lobby-player-deck';
  const deckLabel = resolveFriendTestDeck(player.deckId)?.name;
  deck.textContent = player.deckId
    ? `Deck: ${deckLabel ?? player.deckId}`
    : 'Deck: Not selected';

  info.append(name, deck);

  const status = document.createElement('span');
  status.className = `lobby-player-status ${player.isReady ? 'ready' : 'not-ready'}`;
  status.textContent = player.isReady ? '\u2713 READY' : 'WAITING';

  slot.append(info, status);

  if (isHost && !isYou) {
    const kickBtn = document.createElement('button');
    kickBtn.className = 'lobby-kick-btn';
    kickBtn.textContent = 'KICK';
    kickBtn.dataset.playerId = player.id;
    kickBtn.dataset.playerName = player.name;
    kickBtn.addEventListener('click', async (e) => {
      const target = e.currentTarget as HTMLElement;
      const kickId = target.dataset.playerId;
      const kickName = target.dataset.playerName ?? 'this player';
      if (kickId) {
        await onKick(kickId, kickName);
      }
    });
    slot.appendChild(kickBtn);
  }

  return slot;
}

function createEmptySlot(): HTMLDivElement {
  const slot = document.createElement('div');
  slot.className = 'lobby-empty-slot';
  slot.textContent = 'OPEN SLOT';
  return slot;
}

function setReadyButtonState(button: HTMLButtonElement, isReady: boolean): void {
  if (isReady) {
    button.classList.add('is-ready');
    button.textContent = '\u269c NOT READY \u269c';
  } else {
    button.classList.remove('is-ready');
    button.textContent = '\u269c READY \u269c';
  }
}
